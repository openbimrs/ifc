//! Several models as one.

use std::collections::{BTreeMap, BTreeSet};

use ifc_model::guid::Guid;
use ifc_model::{EntityId, Model, Transaction, Value};
use ifc_properties::{exact_project_unit, resolve_unit, ConversionUnit};
use ifc_schema::Schema;

use super::{all, declared, links, slot, RecipeError};
use crate::authoring::stage_merge;
use crate::{
    convert_length_unit, georeferencing, AppendOptions, CopiedEntity, GlobalIdMode,
    LengthUnitOptions,
};

/// What [`merge`] did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MergeReport {
    /// Every entity copied, and its copy.
    pub copied: Vec<CopiedEntity>,
    /// Objects both models have under one `GlobalId`, and shared resources:
    /// the target's stays as it is and stands for both.
    pub shared: Vec<CopiedEntity>,
    /// Relationships and property sets of a shared object that the target's
    /// own take precedence over; they are not copied.
    pub superseded: Vec<EntityId>,
    /// Copies with a new `GlobalId`.
    pub regenerated: Vec<EntityId>,
    /// Units the target did not have and has now.
    pub units: Vec<EntityId>,
    /// Contexts added beside the target's own.
    pub contexts: Vec<EntityId>,
    /// Whether the source's lengths were converted to the target's unit.
    pub converted: bool,
}

/// Relationships an object can be in only once: the class and the attribute
/// with the object.
const ONCE: [(&str, &str); 8] = [
    ("IfcRelAggregates", "RelatedObjects"),
    ("IfcRelNests", "RelatedObjects"),
    ("IfcRelContainedInSpatialStructure", "RelatedElements"),
    ("IfcRelDefinesByType", "RelatedObjects"),
    ("IfcRelVoidsElement", "RelatedOpeningElement"),
    ("IfcRelFillsElement", "RelatedBuildingElement"),
    ("IfcRelDeclares", "RelatedDefinitions"),
    ("IfcRelAssociatesMaterial", "RelatedObjects"),
];

/// Copy everything in `source` into `target`, under the target's project.
///
/// With [`GlobalIdMode::Merge`], an object of the same type with the same
/// `GlobalId` in both models is one object: the target's version stays, and
/// what the source relates to it is related to that one, except where it can
/// have only one (its whole, its container, its type, its material, a property
/// set of the same name). Materials are shared when their properties and
/// styles are the same too. Two storeys with different `GlobalId`s stay two storeys. The
/// other modes keep every object apart.
///
/// The source is converted to the target's length unit if they differ. Its
/// project goes; its units join the target's where the target has none of the
/// kind. The header stays the target's.
///
/// # Errors
///
/// [`RecipeError::Schema`]; [`RecipeError::Unsupported`] for a model without
/// exactly one `IfcProject`; [`RecipeError::DifferentUnits`] for another unit
/// than that of length; [`RecipeError::LengthUnit`] when the conversion is
/// refused; [`RecipeError::DifferentMaps`] when both models state where they
/// are on the map and it is not the same place: move the origin of one first
/// ([`move_model`](super::move_model)); [`RecipeError::Authoring`] when an
/// entity cannot be copied, such as one the target's release lacks. The target
/// is then unchanged.
pub fn merge(
    target: &mut Model,
    source: &Model,
    global_ids: GlobalIdMode,
    seed: u128,
) -> Result<MergeReport, RecipeError> {
    let into = declared(target)?;
    let from = declared(source)?;
    let project = (project(source, from)?, project(target, into)?);
    let mut source = source.clone();
    let mut report = MergeReport::default();
    if let (Some(a), Some(b)) = (unit(&source, "LENGTHUNIT")?, unit(target, "LENGTHUNIT")?) {
        if !same_unit(&a, &b) {
            let options = LengthUnitOptions::new().area_and_volume(false);
            convert_length_unit(&mut source, &b, &options).map_err(RecipeError::LengthUnit)?;
            report.converted = true;
        }
    }
    let units = missing_units(&source, from, project.0, target, into, project.1)?;
    let mut operations = settle_maps(&mut source, from, target)?;
    let mut same = BTreeMap::from([project]);
    if global_ids == GlobalIdMode::Merge {
        let shared = shared(&source, from, target, into);
        report.superseded = supersede(&mut source, from, target, into, &shared, project)?;
        same.extend(shared);
    }
    let mut roots: Vec<EntityId> = all(&source, from, "IfcRoot");
    roots.retain(|id| *id != project.0);
    roots.append(&mut operations);
    roots.extend(&units);
    let options = AppendOptions::new().global_ids(global_ids);
    let staged = stage_merge(target, into, (&source, from), &roots, &same, &options, seed)
        .map_err(RecipeError::Authoring)?;
    let mut edits = staged.transaction;
    let copied: BTreeMap<EntityId, EntityId> = staged
        .report
        .copied
        .iter()
        .map(|entity| (entity.original, entity.copy))
        .collect();
    report.contexts = all(&source, from, "IfcGeometricRepresentationContext")
        .into_iter()
        .filter(|id| !is_a(&source, from, *id, "IfcGeometricRepresentationSubContext"))
        .filter_map(|id| copied.get(&id).copied())
        .collect();
    add_members(
        &mut edits,
        target,
        into,
        project.1,
        "RepresentationContexts",
        &report.contexts,
    );
    let assignment = links::ends(target, into, project.1, "UnitsInContext");
    report.units = units
        .iter()
        .filter_map(|id| staged.report.copy_of(*id))
        .collect();
    if let Some(assignment) = assignment.first() {
        add_members(
            &mut edits,
            target,
            into,
            *assignment,
            "Units",
            &report.units,
        );
    }
    report.copied = staged.report.copied;
    report.shared = staged.report.reused;
    report.regenerated = staged.report.regenerated;
    edits.commit(target).map_err(RecipeError::Conflicts)?;
    Ok(report)
}

fn is_a(model: &Model, schema: &Schema, id: EntityId, class: &str) -> bool {
    model
        .get(id)
        .is_some_and(|entity| schema.is_a(&entity.type_name, class))
}

/// The one `IfcProject`.
fn project(model: &Model, schema: &Schema) -> Result<EntityId, RecipeError> {
    match all(model, schema, "IfcProject")[..] {
        [project] => Ok(project),
        [] => Err(RecipeError::Unsupported {
            entity: EntityId(0),
            reason: "the model has no IfcProject",
        }),
        [_, second, ..] => Err(RecipeError::Unsupported {
            entity: second,
            reason: "the model has a second IfcProject",
        }),
    }
}

/// The project's unit of `kind`, `None` when it assigns none.
fn unit(model: &Model, kind: &str) -> Result<Option<ConversionUnit>, RecipeError> {
    match exact_project_unit(model, kind) {
        Ok(id) => resolve_unit(model, id)
            .map(Some)
            .map_err(|error| RecipeError::Unit { unit: id, error }),
        Err(ifc_properties::ExactUnitError::NoProjectUnit { .. }) => Ok(None),
        Err(error) => Err(RecipeError::Unit {
            unit: EntityId(0),
            error: error.into(),
        }),
    }
}

fn same_unit(a: &ConversionUnit, b: &ConversionUnit) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-12 * a.abs().max(b.abs());
    a.dimensions == b.dimensions && near(a.scale(), b.scale()) && near(a.offset, b.offset)
}

/// A project's units by kind: `LENGTHUNIT`, `USERDEFINED` with its name,
/// `MONEY`.
fn units_by_kind(model: &Model, schema: &Schema, project: EntityId) -> BTreeMap<String, EntityId> {
    let mut found = BTreeMap::new();
    for assignment in links::ends(model, schema, project, "UnitsInContext") {
        for id in links::ends(model, schema, assignment, "Units") {
            let kind = match links::value(model, schema, id, "UnitType") {
                Some(Value::Enum(kind)) if &**kind == "USERDEFINED" => {
                    let name = links::value(model, schema, id, "UserDefinedType");
                    format!(
                        "USERDEFINED {}",
                        name.and_then(Value::as_text).unwrap_or("")
                    )
                }
                Some(Value::Enum(kind)) => kind.to_string(),
                _ => "MONEY".to_owned(),
            };
            found.insert(kind, id);
        }
    }
    found
}

/// The source's units of kinds the target has none of. A kind both have must
/// be the same unit: a value without a unit of its own would change meaning.
fn missing_units(
    source: &Model,
    from: &Schema,
    source_project: EntityId,
    target: &Model,
    into: &Schema,
    target_project: EntityId,
) -> Result<Vec<EntityId>, RecipeError> {
    let ours = units_by_kind(target, into, target_project);
    let mut missing = Vec::new();
    for (kind, id) in units_by_kind(source, from, source_project) {
        let Some(own) = ours.get(&kind) else {
            missing.push(id);
            continue;
        };
        let same = match (resolve_unit(source, id), resolve_unit(target, *own)) {
            (Ok(a), Ok(b)) => same_unit(&a, &b),
            // Money and context-dependent units have no factor to compare.
            _ => {
                let named = |model, schema, id| {
                    ["Currency", "Name"]
                        .iter()
                        .find_map(|name| links::value(model, schema, id, name).cloned())
                };
                named(source, from, id) == named(target, into, *own)
            }
        };
        if !same {
            return Err(RecipeError::DifferentUnits {
                kind,
                source: id,
                target: *own,
            });
        }
    }
    Ok(missing)
}

/// Compare where the models are on the map. When both say so and agree, the
/// source's operations go; when only the source does, they are returned to be
/// copied.
fn settle_maps(
    source: &mut Model,
    from: &Schema,
    target: &Model,
) -> Result<Vec<EntityId>, RecipeError> {
    let theirs = georeferencing(source).map_err(RecipeError::Georeferencing)?;
    let ours = georeferencing(target).map_err(RecipeError::Georeferencing)?;
    let operations = all(source, from, "IfcCoordinateOperation");
    let (Some(a), Some(b)) = (theirs.first(), ours.first()) else {
        return Ok(operations);
    };
    let probes = [
        [0.0; 3],
        [100.0, 0.0, 0.0],
        [0.0, 100.0, 0.0],
        [0.0, 0.0, 100.0],
    ];
    let same = probes.iter().all(|probe| {
        let (a, b) = (a.map_point(*probe), b.map_point(*probe));
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
    });
    if !same || a.target_crs.name != b.target_crs.name {
        return Err(RecipeError::DifferentMaps {
            source: a.operation,
            target: b.operation,
        });
    }
    let mut edits = Transaction::new(source);
    for id in operations {
        edits.remove(id);
    }
    edits.commit(source).map_err(RecipeError::Conflicts)?;
    Ok(Vec::new())
}

/// The objects both models hold: one `GlobalId`, one type. Relationships are
/// left to the planner, which joins them.
fn shared(
    source: &Model,
    from: &Schema,
    target: &Model,
    into: &Schema,
) -> BTreeMap<EntityId, EntityId> {
    let guid = |model: &Model, schema: &Schema, id| {
        links::value(model, schema, id, "GlobalId")
            .and_then(Value::as_text)
            .and_then(Guid::parse)
    };
    let mut ours = BTreeMap::new();
    for id in all(target, into, "IfcRoot") {
        if let Some(guid) = guid(target, into, id) {
            ours.entry(guid.to_string()).or_insert(id);
        }
    }
    let mut found = BTreeMap::new();
    for id in all(source, from, "IfcRoot") {
        if is_a(source, from, id, "IfcRelationship") {
            continue;
        }
        let own = guid(source, from, id).and_then(|guid| ours.get(&guid.to_string()));
        let same_type = |own: &EntityId| {
            let types = (source.get(id), target.get(*own));
            matches!(types, (Some(a), Some(b)) if a.type_name == b.type_name)
        };
        if let Some(own) = own.copied().filter(same_type) {
            found.insert(id, own);
        }
    }
    found
}

/// Take shared objects out of source relationships that the target's own
/// already settle, and drop the ones left empty.
fn supersede(
    source: &mut Model,
    from: &Schema,
    target: &Model,
    into: &Schema,
    shared: &BTreeMap<EntityId, EntityId>,
    project: (EntityId, EntityId),
) -> Result<Vec<EntityId>, RecipeError> {
    let mut edits = Transaction::new(source);
    let mut dropped = Vec::new();
    let mut strip = |id: EntityId, attribute: &str, settled: &dyn Fn(EntityId) -> bool| {
        let members = links::ends(source, from, id, attribute);
        let left: Vec<Value> = members
            .iter()
            .filter(|member| !settled(**member))
            .map(|member| Value::Ref(*member))
            .collect();
        if left.len() == members.len() {
            return;
        }
        dropped.push(id);
        let entity = source.get(id);
        match entity.and_then(|entity| slot(from, &entity.type_name, attribute)) {
            Some(slot) if !left.is_empty() => {
                edits.set_attribute(id, slot, Value::List(left));
            }
            _ => {
                edits.remove(id);
            }
        }
    };
    for (class, attribute) in ONCE {
        let settled: BTreeSet<EntityId> = all(target, into, class)
            .into_iter()
            .flat_map(|id| links::ends(target, into, id, attribute))
            .collect();
        for id in all(source, from, class) {
            strip(id, attribute, &|member| {
                shared.get(&member).is_some_and(|own| settled.contains(own))
            });
        }
    }
    let ours = property_sets(target, into);
    for id in all(source, from, "IfcRelDefinesByProperties") {
        let sets = links::ends(source, from, id, "RelatingPropertyDefinition");
        // IFC4 can relate several sets at once; those come along as they are.
        let [set] = sets[..] else {
            continue;
        };
        let Some(name) = links::value(source, from, set, "Name").and_then(Value::as_text) else {
            continue;
        };
        strip(id, "RelatedObjects", &|member| {
            let own = if member == project.0 {
                Some(project.1)
            } else {
                shared.get(&member).copied()
            };
            own.is_some_and(|own| ours.contains(&(own, name.to_owned())))
        });
    }
    edits.commit(source).map_err(RecipeError::Conflicts)?;
    dropped.sort_unstable();
    Ok(dropped)
}

/// `(object, name)` of every property and quantity set in use.
fn property_sets(model: &Model, schema: &Schema) -> BTreeSet<(EntityId, String)> {
    links::pairs(
        model,
        schema,
        "IfcRelDefinesByProperties",
        "RelatedObjects",
        "RelatingPropertyDefinition",
    )
    .into_iter()
    .filter_map(|(_, object, set)| {
        let name = links::value(model, schema, set, "Name")?.as_text()?;
        Some((object, name.to_owned()))
    })
    .collect()
}

/// Add `members` to the list `attribute` of `id`.
fn add_members(
    edits: &mut Transaction,
    model: &Model,
    schema: &Schema,
    id: EntityId,
    attribute: &str,
    members: &[EntityId],
) {
    let Some(entity) = model.get(id).filter(|_| !members.is_empty()) else {
        return;
    };
    if let Some(slot) = slot(schema, &entity.type_name, attribute) {
        let present = links::ends(model, schema, id, attribute);
        let list = present.iter().chain(members).map(|id| Value::Ref(*id));
        edits.set_attribute(id, slot, Value::List(list.collect()));
    }
}
