//! Moving every root placement by one transform, and proving it.

use std::collections::BTreeSet;

use ifc_geometry::authoring::{axis2_placement_3d, cartesian_point, direction, local_placement};
use ifc_geometry::constraint::local::LocalPlacement;
use ifc_geometry::transform::Transform;
use ifc_geometry::units::UnitScale;
use ifc_geometry::{products_world_transforms, GeometryResult};
use ifc_model::{EntityId, Inverse, Model, Transaction, Value};
use ifc_schema::Schema;

use super::{all, slot, RecipeError};

/// Two positions this near each other, in metres, are the same.
const SAME_PLACE: f64 = 1e-6;
/// Two axes this near each other are the same.
const SAME_AXIS: f64 = 1e-9;

/// What was staged.
#[derive(Debug, Default)]
pub(super) struct Staged {
    /// Root placements given a new position.
    pub(super) placements: Vec<EntityId>,
    /// Products that had none and got one.
    pub(super) placed: Vec<EntityId>,
}

/// Where every product is, metres; for the ones that say so.
pub(super) struct Positions {
    positions: Vec<(EntityId, Transform)>,
    /// Products whose placement does not resolve.
    pub(super) unresolved: Vec<EntityId>,
}

impl Positions {
    /// Resolve every product that has a placement or will get one.
    pub(super) fn of(model: &Model, schema: &Schema, units: &UnitScale) -> Self {
        let products = all(model, schema, "IfcProduct").into_iter().filter(|id| {
            has(model, schema, *id, "ObjectPlacement") || needs_placement(model, schema, *id)
        });
        let mut found = Self {
            positions: Vec::new(),
            unresolved: Vec::new(),
        };
        for (id, transform) in products_world_transforms(model, units, products) {
            match transform {
                Ok(transform) => found.positions.push((id, transform)),
                Err(_) => found.unresolved.push(id),
            }
        }
        found
    }

    /// The products that are not `by` further on in `model`.
    pub(super) fn strays(&self, model: &Model, units: &UnitScale, by: &Transform) -> Vec<EntityId> {
        let ids = self.positions.iter().map(|(id, _)| *id);
        let after = products_world_transforms(model, units, ids);
        self.positions
            .iter()
            .zip(after)
            .filter(|((_, before), (_, after))| match after {
                Ok(after) => !same(&by.compose(before), after),
                Err(_) => true,
            })
            .map(|((id, _), _)| *id)
            .collect()
    }
}

pub(super) fn same(a: &Transform, b: &Transform) -> bool {
    let near = |a: &[f64; 3], b: &[f64; 3], tolerance: f64| {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() <= tolerance)
    };
    // Far from the origin an f64 holds fewer digits after the point.
    let far = a.origin.iter().fold(0.0_f64, |far, v| far.max(v.abs()));
    near(&a.origin, &b.origin, SAME_PLACE.max(far * 1e-12))
        && a.basis
            .iter()
            .zip(&b.basis)
            .all(|(a, b)| near(a, b, SAME_AXIS))
}

fn has(model: &Model, schema: &Schema, id: EntityId, attribute: &str) -> bool {
    slot(schema, "IfcProduct", attribute)
        .and_then(|slot| model.get(id)?.attributes.get(slot)?.as_ref_id())
        .is_some()
}

/// Whether a product without a placement is somewhere all the same: it has a
/// shape, or others are placed relative to it.
fn needs_placement(model: &Model, schema: &Schema, id: EntityId) -> bool {
    let is = |class| {
        model
            .get(id)
            .is_some_and(|entity| schema.is_a(&entity.type_name, class))
    };
    !has(model, schema, id, "ObjectPlacement")
        && (has(model, schema, id, "Representation") || is("IfcGrid") || is("IfcAlignment"))
}

/// Stage `by`, in the file's length unit, before every placement that is
/// relative to nothing. Grid and linear placements follow the grid or the
/// alignment they are stated on.
pub(super) fn stage(
    edits: &mut Transaction,
    model: &Model,
    schema: &Schema,
    by: &Transform,
) -> GeometryResult<Staged> {
    let mut staged = Staged::default();
    let referrers = model.reverse_index();
    let mut replaced = BTreeSet::new();
    for &id in model.ids_of_type("IFCLOCALPLACEMENT") {
        let Some(entity) = model.get(id) else {
            continue;
        };
        let placement = LocalPlacement::new(id, entity);
        if placement.parent().is_some() {
            continue;
        }
        let old = placement.relative_placement()?;
        let moved = by.compose(&placement.local_transform(model)?);
        let axes = model
            .get(old)
            .filter(|old| old.is_type("IFCAXIS2PLACEMENT3D"));
        let new = match axes {
            // Not turned: the axes stay as the file states them.
            Some(axes) if by.basis == Transform::identity().basis => {
                let location = cartesian_point(edits, &moved.origin)?;
                axis2_placement_3d(edits, location, axes.reference(1), axes.reference(2))
            }
            _ => axis_placement(edits, &moved)?,
        };
        edits.set_attribute(id, 1, Value::Ref(new));
        replaced.insert(old);
        staged.placements.push(id);
    }
    let moved: BTreeSet<EntityId> = staged.placements.iter().copied().collect();
    remove_unused(edits, model, referrers, replaced, &moved);
    if let Some(slot) = slot(schema, "IfcProduct", "ObjectPlacement") {
        for id in all(model, schema, "IfcProduct") {
            if needs_placement(model, schema, id) {
                let axes = axis_placement(edits, by)?;
                let placement = local_placement(edits, None, axes);
                edits.set_attribute(id, slot, Value::Ref(placement));
                staged.placed.push(id);
            }
        }
    }
    Ok(staged)
}

/// An `IfcAxis2Placement3D` for `transform`, its axes left out when they are
/// the default ones.
pub(super) fn axis_placement(
    edits: &mut Transaction,
    transform: &Transform,
) -> GeometryResult<EntityId> {
    let location = cartesian_point(edits, &transform.origin)?;
    let (axis, reference) = if transform.basis == Transform::identity().basis {
        (None, None)
    } else {
        (
            Some(direction(edits, &transform.basis[2])?),
            Some(direction(edits, &transform.basis[0])?),
        )
    };
    Ok(axis2_placement_3d(edits, location, axis, reference))
}

/// Remove the `replaced` axis placements, and their points and directions,
/// that only the `users` rewritten here referred to.
pub(super) fn remove_unused(
    edits: &mut Transaction,
    model: &Model,
    referrers: &ifc_model::ReverseIndex,
    replaced: BTreeSet<EntityId>,
    users: &BTreeSet<EntityId>,
) {
    let unused = |id: EntityId, by: &BTreeSet<EntityId>| {
        referrers
            .referrers(id)
            .iter()
            .all(|user| by.contains(&user.from))
    };
    let axes: BTreeSet<EntityId> = replaced
        .into_iter()
        .filter(|id| unused(*id, users))
        .collect();
    let mut parts = BTreeSet::new();
    for &id in &axes {
        if let Some(entity) = model.get(id) {
            parts.extend(entity.references());
        }
    }
    for &id in &axes {
        edits.remove(id);
    }
    // A direction whose placement goes may be in use by the new one.
    let kept: BTreeSet<EntityId> = edits
        .edits()
        .iter()
        .flat_map(|edit| match edit {
            ifc_model::Edit::Create { entity, .. } => entity.references(),
            _ => Vec::new(),
        })
        .collect();
    for id in parts {
        if unused(id, &axes) && !kept.contains(&id) {
            edits.remove(id);
        }
    }
}

/// Commit `edits`, and undo them unless every product in `before` is `by`
/// (metres) further on.
pub(super) fn commit_moved(
    edits: Transaction,
    model: &mut Model,
    units: &UnitScale,
    before: &Positions,
    by: &Transform,
) -> Result<Inverse, RecipeError> {
    let (_, inverse) = edits
        .commit_reversible(model)
        .map_err(RecipeError::Conflicts)?;
    let products = before.strays(model, units, by);
    if products.is_empty() {
        return Ok(inverse);
    }
    undo(model, inverse);
    Err(RecipeError::NotMoved { products })
}

/// Restore the model to where `inverse` was taken.
pub(super) fn undo(model: &mut Model, inverse: Inverse) {
    let undone = inverse.apply(model);
    debug_assert!(undone.is_ok(), "nothing changed since the commit");
}
