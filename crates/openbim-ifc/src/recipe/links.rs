//! The relationships recipes walk, read by attribute name.

use std::collections::BTreeMap;

use ifc_model::{EntityId, Model, Value};
use ifc_schema::Schema;

use super::{all, slot};

/// The entities `attribute` of `id` references, one or a list.
pub(super) fn ends(model: &Model, schema: &Schema, id: EntityId, attribute: &str) -> Vec<EntityId> {
    let mut found = Vec::new();
    if let Some(value) = value(model, schema, id, attribute) {
        value.for_each_ref(&mut |id| found.push(id));
    }
    found
}

/// `attribute` of `id`, `None` when the release lacks it.
pub(super) fn value<'m>(
    model: &'m Model,
    schema: &Schema,
    id: EntityId,
    attribute: &str,
) -> Option<&'m Value> {
    let entity = model.get(id)?;
    entity
        .attributes
        .get(slot(schema, &entity.type_name, attribute)?)
}

/// `(relationship, one end, other end)` of every relationship of `class`.
pub(super) fn pairs(
    model: &Model,
    schema: &Schema,
    class: &str,
    one: &str,
    other: &str,
) -> Vec<(EntityId, EntityId, EntityId)> {
    let mut found = Vec::new();
    for id in all(model, schema, class) {
        let others = ends(model, schema, id, other);
        for one in ends(model, schema, id, one) {
            found.extend(others.iter().map(|other| (id, one, *other)));
        }
    }
    found
}

/// What each object is part of or in: its whole, its spatial structure, the
/// element an opening voids. The whole goes before the structure.
pub(super) fn parents(model: &Model, schema: &Schema) -> BTreeMap<EntityId, EntityId> {
    let mut found = BTreeMap::new();
    for (class, part, whole) in [
        ("IfcRelAggregates", "RelatedObjects", "RelatingObject"),
        ("IfcRelNests", "RelatedObjects", "RelatingObject"),
        (
            "IfcRelContainedInSpatialStructure",
            "RelatedElements",
            "RelatingStructure",
        ),
        (
            "IfcRelVoidsElement",
            "RelatedOpeningElement",
            "RelatingBuildingElement",
        ),
        (
            "IfcRelFillsElement",
            "RelatedBuildingElement",
            "RelatingOpeningElement",
        ),
    ] {
        for (_, part, whole) in pairs(model, schema, class, part, whole) {
            found.entry(part).or_insert(whole);
        }
    }
    found
}
