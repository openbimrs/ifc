//! What a resource has to work.

use std::collections::BTreeSet;

use ifc_model::{EntityId, Model, Value};
use ifc_properties::{exact_unit, ExactResolution, ExactValue, PropertyIndex};
use ifc_schedule::time::Duration;
use ifc_schema::Schema;

use super::quantity::Sum;
use super::{require_release, CostingError, ItemQuantity};

/// The property set a productivity is read from.
///
/// IFC defines no place for it. This is the convention of `IfcOpenShell` and
/// Bonsai: `BaseQuantityConsumed`, a duration; `BaseQuantityProducedName`, a
/// quantity of the products, or `Count`; and `BaseQuantityProducedValue`, how
/// much of it that duration produces, in the project's unit.
pub const PRODUCTIVITY_SET: &str = "EPset_Productivity";

/// The work a resource has, computed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ResourceWork {
    /// The `IfcConstructionResource`.
    pub resource: EntityId,
    /// What it has to produce, summed over the products of its tasks.
    pub quantity: ItemQuantity,
    /// The work this takes, seconds: `IfcResourceTime.ScheduleWork`.
    pub work: f64,
    /// How many work at once: its `ScheduleUsage`, 1 when not stated.
    pub usage: f64,
    /// How long that takes, seconds: the work over the usage.
    pub duration: f64,
    /// The `ScheduleWork` the model states, seconds.
    pub stated_work: Option<f64>,
}

/// Compute the work of `resource` from its productivity and the products of
/// the tasks it is assigned to.
///
/// The productivity is that of the resource, of its type, or of the resource it
/// is nested in, whichever states one first ([`PRODUCTIVITY_SET`]).
///
/// # Errors
///
/// [`CostingError::Undefined`] for a resource without a productivity or without
/// anything to produce, and every other [`CostingError`]. Products that lack
/// the quantity are listed in [`ItemQuantity::without`].
pub fn work_of(model: &Model, resource: EntityId) -> Result<ResourceWork, CostingError> {
    require_release(model)?;
    let schema = model
        .header()
        .schema_token()
        .and_then(ifc_schema::SchemaVersion::from_header_token)
        .and_then(|version| ifc_schema::for_version(version).ok());
    let is_resource = |schema: &Schema| {
        model
            .get(resource)
            .is_some_and(|entity| schema.is_a(&entity.type_name, "IfcConstructionResource"))
    };
    let schema = schema
        .filter(|schema| is_resource(schema))
        .ok_or(CostingError::WrongEntity {
            entity: resource,
            expected: "IfcConstructionResource",
        })?;
    let index = PropertyIndex::build(model);
    let undefined = |reason| CostingError::Undefined {
        entity: resource,
        reason,
    };

    let mut at = resource;
    let mut seen = BTreeSet::new();
    let rate = loop {
        if !seen.insert(at) {
            return Err(CostingError::TooDeep { entity: at });
        }
        if let Some(rate) = productivity(&index, at)? {
            break rate;
        }
        at = related(
            model,
            schema,
            "IfcRelNests",
            "RelatedObjects",
            at,
            "RelatingObject",
        )
        .into_iter()
        .next()
        .ok_or_else(|| undefined("the resource states no productivity"))?;
    };

    let mut products = Vec::new();
    let tasks = related(
        model,
        schema,
        "IfcRelAssignsToProcess",
        "RelatedObjects",
        resource,
        "RelatingProcess",
    );
    for task in tasks {
        let class = "IfcRelAssignsToProduct";
        for product in related(
            model,
            schema,
            class,
            "RelatedObjects",
            task,
            "RelatingProduct",
        ) {
            if !products.contains(&product) {
                products.push(product);
            }
        }
    }
    let mut sum = Sum::new(model, resource);
    let mut without = Vec::new();
    for product in products {
        if rate.name.eq_ignore_ascii_case("Count") {
            sum.add_piece(product)?;
        } else if !sum.add_of(&index, product, &rate.name)? {
            without.push(product);
        }
    }
    let quantity = sum
        .finish(without)?
        .ok_or_else(|| undefined("no product of its tasks states the quantity it produces"))?;
    // The productivity is in the project's unit, whatever the quantities state.
    let project =
        exact_unit(model, &quantity.measure, None).map_err(|error| CostingError::Unit {
            entity: resource,
            error,
        })?;
    let work = quantity.si / project.scale / rate.produced * rate.seconds;
    let time = reference(model, schema, resource, "Usage");
    let stated = |name| time.and_then(|time| attribute(model, schema, time, name));
    let usage = stated("ScheduleUsage")
        .and_then(|value| value.unwrap_typed().as_f64())
        .unwrap_or(1.0);
    if !(usage.is_finite() && usage > 0.0) {
        return Err(undefined("a usage is a positive number"));
    }
    let stated_work = stated("ScheduleWork")
        .and_then(|value| value.unwrap_typed().as_text())
        .and_then(|text| text.parse::<Duration>().ok()?.as_seconds());
    Ok(ResourceWork {
        resource,
        quantity,
        work,
        usage,
        duration: work / usage,
        stated_work,
    })
}

struct Rate {
    name: String,
    produced: f64,
    seconds: f64,
}

/// The productivity stated for `object` or its type.
fn productivity(index: &PropertyIndex<'_>, object: EntityId) -> Result<Option<Rate>, CostingError> {
    let read = |name| {
        index
            .exact_property(object, Some(PRODUCTIVITY_SET), name)
            .map(|found| match found {
                ExactResolution::Present(found) => Some(found.value),
                _ => None,
            })
            .map_err(|error| CostingError::Property {
                entity: object,
                error,
            })
    };
    let undefined = |reason| CostingError::Undefined {
        entity: object,
        reason,
    };
    let consumed = read("BaseQuantityConsumed")?;
    let (name, produced) = (
        read("BaseQuantityProducedName")?,
        read("BaseQuantityProducedValue")?,
    );
    if consumed.is_none() && name.is_none() && produced.is_none() {
        return Ok(None);
    }
    let Some(ExactValue::Text(duration)) = consumed else {
        return Err(undefined("the productivity states no duration"));
    };
    let seconds = duration
        .parse::<Duration>()
        .ok()
        .and_then(Duration::as_seconds)
        .filter(|seconds| *seconds > 0.0)
        .ok_or_else(|| undefined("the productivity's duration has no fixed length"))?;
    let Some(ExactValue::Text(name)) = name else {
        return Err(undefined("the productivity names no quantity"));
    };
    #[allow(clippy::cast_precision_loss)]
    let produced = match produced {
        Some(ExactValue::Real(value)) if value > 0.0 => value,
        Some(ExactValue::Integer(value)) if value > 0 => value as f64,
        _ => return Err(undefined("the productivity produces no positive amount")),
    };
    Ok(Some(Rate {
        name: name.to_string(),
        produced,
        seconds,
    }))
}

/// The `other` end of every relationship of `class` with `id` at `end`.
fn related(
    model: &Model,
    schema: &Schema,
    class: &str,
    end: &str,
    id: EntityId,
    other: &str,
) -> Vec<EntityId> {
    let mut found = Vec::new();
    for (relation, _) in model.of_type(&class.to_ascii_uppercase()) {
        let mut names = false;
        if let Some(value) = attribute(model, schema, relation, end) {
            value.for_each_ref(&mut |related| names |= related == id);
        }
        if names {
            found.extend(reference(model, schema, relation, other));
        }
    }
    found
}

fn attribute<'m>(model: &'m Model, schema: &Schema, id: EntityId, name: &str) -> Option<&'m Value> {
    let entity = model.get(id)?;
    let slot = schema
        .attribute_names(&entity.type_name)
        .iter()
        .position(|attribute| attribute.eq_ignore_ascii_case(name))?;
    entity.attributes.get(slot)
}

fn reference(model: &Model, schema: &Schema, id: EntityId, name: &str) -> Option<EntityId> {
    attribute(model, schema, id, name)?.as_ref_id()
}
