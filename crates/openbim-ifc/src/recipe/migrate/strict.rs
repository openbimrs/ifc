//! What IFC2X3 allows once only: a placement and a shape are of one product,
//! and a group has one assignment.

use std::collections::{BTreeMap, BTreeSet};

use ifc_geometry::constraint::local::LocalPlacement;
use ifc_geometry::transform::Transform;
use ifc_model::{EntityId, Model, Transaction, Value};
use ifc_schema::Schema;

use crate::recipe::{all, frames, links, RecipeError};

/// Make `model`, in IFC2X3, state each of them once.
pub(super) fn once(model: &mut Model, schema: &Schema) -> Result<(), RecipeError> {
    single_group_assignment(model, schema)?;
    own_part(model, schema, "ObjectPlacement")?;
    own_part(model, schema, "Representation")?;
    own_representations(model)?;
    without_products(model, schema)
}

/// Give each product its own copy of what another has already.
fn own_part(model: &mut Model, schema: &Schema, attribute: &str) -> Result<(), RecipeError> {
    let Some(slot) = super::super::slot(schema, "IfcProduct", attribute) else {
        return Ok(());
    };
    let mut taken = BTreeSet::new();
    let mut edits = Transaction::new(model);
    for product in all(model, schema, "IfcProduct") {
        for part in links::ends(model, schema, product, attribute) {
            let Some(entity) = model.get(part).filter(|_| !taken.insert(part)) else {
                continue;
            };
            let copy = edits.create(entity.clone());
            edits.set_attribute(product, slot, Value::Ref(copy));
        }
    }
    edits.commit(model).map_err(RecipeError::Conflicts)?;
    Ok(())
}

/// Give each product shape its own copy of a representation another has.
fn own_representations(model: &mut Model) -> Result<(), RecipeError> {
    let mut taken = BTreeSet::new();
    let mut edits = Transaction::new(model);
    for (shape, entity) in model.of_type("IFCPRODUCTDEFINITIONSHAPE") {
        let Some(Value::List(listed)) = entity.attributes.get(2) else {
            continue;
        };
        let own: Vec<Value> = listed
            .iter()
            .map(|item| {
                let again = item.as_ref_id().filter(|id| !taken.insert(*id));
                match again.and_then(|id| model.get(id)) {
                    Some(representation) => Value::Ref(edits.create(representation.clone())),
                    None => item.clone(),
                }
            })
            .collect();
        if own != *listed {
            edits.set_attribute(shape, 2, Value::List(own));
        }
    }
    edits.commit(model).map_err(RecipeError::Conflicts)?;
    Ok(())
}

/// Join the assignments of each group into its first.
fn single_group_assignment(model: &mut Model, schema: &Schema) -> Result<(), RecipeError> {
    let mut of: BTreeMap<EntityId, Vec<EntityId>> = BTreeMap::new();
    for (relation, _) in model.of_type("IFCRELASSIGNSTOGROUP") {
        for group in links::ends(model, schema, relation, "RelatingGroup") {
            of.entry(group).or_default().push(relation);
        }
    }
    let mut edits = Transaction::new(model);
    for relations in of.values().filter(|relations| relations.len() > 1) {
        let mut members = Vec::new();
        for relation in relations {
            for member in links::ends(model, schema, *relation, "RelatedObjects") {
                if !members.contains(&member) {
                    members.push(member);
                }
            }
        }
        if let Some(slot) = super::super::slot(schema, "IfcRelAssignsToGroup", "RelatedObjects") {
            let members = members.into_iter().map(Value::Ref).collect();
            edits.set_attribute(relations[0], slot, Value::List(members));
            for extra in &relations[1..] {
                edits.remove(*extra);
            }
        }
    }
    edits.commit(model).map_err(RecipeError::Conflicts)?;
    Ok(())
}

/// Remove placements no product has. What is placed relative to one is placed
/// relative to that one's own reference instead, with both steps in one.
fn without_products(model: &mut Model, schema: &Schema) -> Result<(), RecipeError> {
    let used: BTreeSet<EntityId> = all(model, schema, "IfcProduct")
        .into_iter()
        .flat_map(|product| links::ends(model, schema, product, "ObjectPlacement"))
        .collect();
    let placements: BTreeSet<EntityId> = all(model, schema, "IfcLocalPlacement")
        .into_iter()
        .collect();
    let read = |id: EntityId| -> Result<(Option<EntityId>, Transform), RecipeError> {
        let entity = model.get(id).ok_or(RecipeError::Unsupported {
            entity: id,
            reason: "the placement is not in the model",
        })?;
        let placement = LocalPlacement::new(id, entity);
        Ok((placement.parent(), placement.local_transform(model)?))
    };
    let mut edits = Transaction::new(model);
    for id in placements.iter().filter(|id| used.contains(id)) {
        let (mut parent, mut at) = read(*id)?;
        let mut steps = 0;
        while let Some(above) = parent.filter(|above| !used.contains(above)) {
            // Not a local placement, or a circle: leave the chain alone.
            if !placements.contains(&above) || steps > placements.len() {
                break;
            }
            let (next, frame) = read(above)?;
            at = frame.compose(&at);
            parent = next;
            steps += 1;
        }
        if steps > 0 {
            let axes = frames::axis_placement(&mut edits, &at)?;
            edits.set_attribute(*id, 0, parent.map_or(Value::Null, Value::Ref));
            edits.set_attribute(*id, 1, Value::Ref(axes));
        }
    }
    edits.commit(model).map_err(RecipeError::Conflicts)?;
    let unused: Vec<EntityId> = placements
        .into_iter()
        .filter(|id| !used.contains(id))
        .collect();
    // A grid placement can still name one.
    let mut edits = Transaction::new(model);
    let gone: BTreeSet<EntityId> = unused.iter().copied().collect();
    for id in unused {
        let named = model.reverse_index().referrers(id);
        if named.iter().all(|by| gone.contains(&by.from)) {
            edits.remove(id);
        }
    }
    edits.commit(model).map_err(RecipeError::Conflicts)?;
    Ok(())
}
