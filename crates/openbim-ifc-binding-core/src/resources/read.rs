//! The facade's resource readers into owned snapshots. Nesting and assignments
//! are read once: asked per resource, the readers scan the model each time.

use std::collections::HashMap;

use ifc::resource::{ResourceError, ResourceResult, ResourceView};
use ifc::schema::for_version;
use ifc::{EntityId, SchemaVersion};

use super::{ConstructionResource, Inventory, ResourceTime};
use crate::value::Tagged;
use crate::{BindingError, IfcModel};

fn view(model: &IfcModel) -> Result<ResourceView<'_, 'static>, BindingError> {
    // A header with no schema reads as IFC4, as in the other views.
    if model.inner.header().schema.is_empty() {
        let schema = for_version(SchemaVersion::Ifc4)
            .map_err(|error| BindingError::UnsupportedSchema(error.to_string()))?;
        return ResourceView::new(&model.inner, schema).map_err(error);
    }
    ResourceView::for_model(&model.inner).map_err(error)
}

/// An attribute the release does not declare is absent, not an error.
fn declared<T: Default>(value: ResourceResult<T>) -> Result<T, BindingError> {
    match value {
        Err(ResourceError::NotInSchema { .. }) => Ok(T::default()),
        other => other.map_err(error),
    }
}

fn owned(value: ResourceResult<Option<&str>>) -> Result<Option<String>, BindingError> {
    Ok(declared(value)?.map(str::to_owned))
}

fn id(value: ResourceResult<Option<EntityId>>) -> Result<Option<u64>, BindingError> {
    Ok(declared(value)?.map(|id| id.0))
}

fn ids(value: ResourceResult<Vec<EntityId>>) -> Result<Vec<u64>, BindingError> {
    Ok(declared(value)?.into_iter().map(|id| id.0).collect())
}

/// `RelatingObject` and `RelatedObjects` of `IfcRelNests`, the same places in
/// every release read here.
const WHOLE: usize = 4;
const PARTS: usize = 5;

pub(super) fn resources(model: &IfcModel) -> Result<Vec<ConstructionResource>, BindingError> {
    let view = view(model)?;
    let inner = &model.inner;
    let schema = view.schema();
    let is_resource = |id: EntityId| {
        let entity = inner.get(id);
        entity.is_some_and(|entity| schema.is_a(&entity.type_name, "IfcConstructionResource"))
    };
    let mut parents: HashMap<EntityId, u64> = HashMap::new();
    let mut children: HashMap<EntityId, Vec<u64>> = HashMap::new();
    for (_, nests) in inner.of_type("IFCRELNESTS") {
        let whole = nests.reference(WHOLE).filter(|whole| is_resource(*whole));
        let (Some(whole), Some(parts)) = (whole, nests.attributes.get(PARTS)) else {
            continue;
        };
        parts.for_each_ref(&mut |part| {
            if is_resource(part) && !parents.contains_key(&part) {
                parents.insert(part, whole.0);
                children.entry(whole).or_default().push(part.0);
            }
        });
    }
    let mut objects: HashMap<EntityId, Vec<u64>> = HashMap::new();
    for (relation, _) in inner.of_type("IFCRELASSIGNSTORESOURCE") {
        let allocation = view.allocation(relation).map_err(error)?;
        let list = objects.entry(allocation.resource_id()).or_default();
        list.extend(allocation.related_objects().iter().map(|id| id.0));
    }

    let mut out = Vec::new();
    let found = inner.ids().filter(|id| is_resource(*id));
    for key in found {
        let resource = view.resource(key).map_err(error)?;
        let type_name = inner.get(key).map(|entity| entity.type_name.to_string());
        let base_quantity = id(resource.base_quantity())?;
        out.push(ConstructionResource {
            id: key.0,
            global_id: model.identity(key.0)?.global_id,
            type_name: type_name.unwrap_or_default(),
            name: owned(resource.name())?,
            identification: owned(resource.identification())?,
            long_description: owned(resource.long_description())?,
            predefined_type: owned(resource.predefined_type())?,
            parent: parents.get(&key).copied(),
            children: children.remove(&key).unwrap_or_default(),
            usage: declared(resource.usage())?
                .map(|time| {
                    Ok::<_, BindingError>(ResourceTime {
                        id: time.id().0,
                        schedule_work: owned(time.schedule_work())?,
                        schedule_usage: declared(time.schedule_usage())?,
                        schedule_start: owned(time.schedule_start())?,
                        schedule_finish: owned(time.schedule_finish())?,
                        leveling_delay: owned(time.leveling_delay())?,
                        is_over_allocated: declared(time.is_over_allocated())?,
                        actual_work: owned(time.actual_work())?,
                        actual_usage: declared(time.actual_usage())?,
                        remaining_work: owned(time.remaining_work())?,
                        remaining_usage: declared(time.remaining_usage())?,
                        completion: declared(time.completion())?,
                    })
                })
                .transpose()?,
            base_costs: ids(resource.base_costs())?,
            base_quantity: match base_quantity {
                Some(quantity) => Some(quantity),
                None => id(resource.base_quantity_measure())?,
            },
            objects: objects.remove(&key).unwrap_or_default(),
            resource_group: owned(resource.resource_group())?,
            resource_consumption: owned(resource.resource_consumption())?,
            skill_set: owned(resource.skill_set())?,
            suppliers: ids(resource.suppliers())?,
            usage_ratio: declared(resource.usage_ratio())?,
            sub_contractor: id(resource.sub_contractor())?,
            job_description: owned(resource.job_description())?,
        });
    }
    Ok(out)
}

pub(super) fn inventories(model: &IfcModel) -> Result<Vec<Inventory>, BindingError> {
    let view = view(model)?;
    let mut out = Vec::new();
    for (key, _) in model.inner.of_type("IFCINVENTORY") {
        let inventory = view.inventory(key).map_err(error)?;
        let text = owned(inventory.last_update_date())?.map(Tagged::Text);
        let last_update_date = match text {
            Some(text) => Some(text),
            None => match inventory.last_update_calendar_date() {
                Ok(date) => Some(Tagged::Ref(date.0)),
                Err(ResourceError::NotInSchema { .. }) => None,
                Err(refused) => return Err(error(refused)),
            },
        };
        out.push(Inventory {
            id: key.0,
            global_id: model.identity(key.0)?.global_id,
            name: owned(inventory.name())?,
            description: owned(inventory.description())?,
            predefined_type: owned(inventory.predefined_type())?,
            jurisdiction: id(inventory.jurisdiction())?,
            responsible_persons: ids(inventory.responsible_person_ids())?,
            last_update_date,
            current_value: id(inventory.current_value())?,
            original_value: id(inventory.original_value())?,
            items: ids(view.inventory_items(key))?,
        });
    }
    Ok(out)
}

fn error(error: ResourceError) -> BindingError {
    use ResourceError as E;
    match error {
        E::MissingSchema | E::AmbiguousSchema { .. } | E::UnsupportedSchema { .. } => {
            BindingError::UnsupportedSchema(error.to_string())
        }
        E::DanglingReference { .. } | E::EntityNotFound { .. } => {
            BindingError::MissingReference(error.to_string())
        }
        E::BudgetExceeded { .. } => BindingError::BudgetExceeded(error.to_string()),
        other => BindingError::InvalidModel(other.to_string()),
    }
}
