//! The origin of the representation contexts.

use std::collections::BTreeSet;

use ifc_geometry::all_contexts;
use ifc_geometry::authoring::{axis2_placement_2d, cartesian_point, direction};
use ifc_geometry::resource::placement::axis_placement_transform;
use ifc_geometry::transform::Transform;
use ifc_geometry::units;
use ifc_model::{EntityId, Model, Transaction, Value};

use super::{declared, frames, slot, RecipeError};

/// What stays the same when a context's origin is reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeepOnReset {
    /// The placements keep their numbers and nothing else changes. Right when
    /// the origin was stated by mistake: the objects lie where their
    /// placements say, and the context said otherwise.
    Numbers,
    /// The objects stay where they are, read strictly: the origin is carried
    /// into the placements.
    Positions,
}

/// What [`reset_context_origin`] changed.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct ContextOriginReport {
    /// Contexts that stated an origin other than 0, 0, 0 or turned axes, with
    /// that origin in metres.
    pub contexts: Vec<(EntityId, [f64; 3])>,
    /// Placements the origin was carried into.
    pub placements: Vec<EntityId>,
    /// Products with a shape and no placement, each given one.
    pub placed: Vec<EntityId>,
    /// Contexts whose `TrueNorth` was turned along.
    pub true_north: Vec<EntityId>,
    /// Products whose placement did not resolve before either.
    pub unresolved: Vec<EntityId>,
}

/// Set the `WorldCoordinateSystem` of every representation context to
/// 0, 0, 0 with the default axes. A model whose contexts say that already is
/// left alone.
///
/// # Errors
///
/// [`RecipeError::Schema`]; [`RecipeError::Geometry`] for an origin, a unit or
/// a placement that cannot be read. With [`KeepOnReset::Positions`] also
/// [`RecipeError::DifferentOrigins`], and [`RecipeError::NotMoved`].
pub fn reset_context_origin(
    model: &mut Model,
    keep: KeepOnReset,
) -> Result<ContextOriginReport, RecipeError> {
    let schema = declared(model)?;
    let contexts = root_contexts(model)?;
    let stated: Vec<_> = contexts
        .iter()
        .filter(|(_, frame)| *frame != Transform::identity())
        .collect();
    let Some((_, frame)) = stated.first() else {
        return Ok(ContextOriginReport::default());
    };
    let units = units::resolve(model)?;
    let mut report = ContextOriginReport {
        contexts: stated
            .iter()
            .map(|(id, frame)| (*id, frame.to_metres(&units).origin))
            .collect(),
        ..ContextOriginReport::default()
    };
    let mut edits = Transaction::new(model);
    let mut before = None;
    if keep == KeepOnReset::Positions {
        if contexts.iter().any(|(_, other)| other != frame) {
            return Err(RecipeError::DifferentOrigins {
                contexts: contexts.iter().map(|(id, _)| *id).collect(),
            });
        }
        before = Some(frames::Positions::of(model, schema, &units));
        let staged = frames::stage(&mut edits, model, schema, frame)?;
        report.placements = staged.placements;
        report.placed = staged.placed;
        if frame.basis != Transform::identity().basis {
            report.true_north = stage_true_north(&mut edits, model, frame)?;
        }
    }
    let Some(origin) = slot(
        schema,
        "IfcGeometricRepresentationContext",
        "WorldCoordinateSystem",
    ) else {
        return Ok(ContextOriginReport::default());
    };
    let mut replaced = BTreeSet::new();
    let mut users = BTreeSet::new();
    for (id, _) in &stated {
        let old = model.get(*id).and_then(|context| context.reference(origin));
        let plane = old
            .and_then(|old| model.get(old))
            .is_some_and(|old| old.is_type("IFCAXIS2PLACEMENT2D"));
        let new = if plane {
            let point = cartesian_point(&mut edits, &[0.0, 0.0])?;
            axis2_placement_2d(&mut edits, point, None)
        } else {
            frames::axis_placement(&mut edits, &Transform::identity())?
        };
        edits.set_attribute(*id, origin, Value::Ref(new));
        replaced.extend(old);
        users.insert(*id);
    }
    frames::remove_unused(&mut edits, model, model.reverse_index(), replaced, &users);
    if let Some(before) = before {
        report.unresolved.clone_from(&before.unresolved);
        frames::commit_moved(edits, model, &units, &before, &frame.to_metres(&units))?;
    } else {
        edits.commit(model).map_err(RecipeError::Conflicts)?;
    }
    Ok(report)
}

/// Every context that is no sub-context, with its frame in file units.
pub(crate) fn root_contexts(model: &Model) -> Result<Vec<(EntityId, Transform)>, RecipeError> {
    let mut found = Vec::new();
    for context in all_contexts(model) {
        if context.is_sub_context() {
            continue;
        }
        let frame = match context.world_coordinate_system(model) {
            Some(id) => {
                let entity = model
                    .get(id)
                    .ok_or(ifc_geometry::GeometryError::MissingEntity {
                        referrer: context.id(),
                        missing: id,
                    })?;
                axis_placement_transform(model, id, entity)?
            }
            None => Transform::identity(),
        };
        found.push((context.id(), frame));
    }
    Ok(found)
}

/// Turn the `TrueNorth` of every root context by `by`. A context that states
/// none has it along y.
pub(super) fn stage_true_north(
    edits: &mut Transaction,
    model: &Model,
    by: &Transform,
) -> Result<Vec<EntityId>, RecipeError> {
    let mut turned = Vec::new();
    for context in all_contexts(model) {
        if context.is_sub_context() {
            continue;
        }
        let stated = context.true_north(model).and_then(|id| model.get(id));
        let ratios: Vec<f64> = match stated.and_then(|entity| entity.attributes.first()) {
            Some(Value::List(ratios)) => ratios.iter().filter_map(number).collect(),
            _ => vec![0.0, 1.0],
        };
        let at = |index: usize| ratios.get(index).copied().unwrap_or(0.0);
        let north = by.apply_direction([at(0), at(1), 0.0]);
        if north[2].abs() > 1e-9 {
            return Err(RecipeError::Unsupported {
                entity: context.id(),
                reason: "TrueNorth cannot follow a tilted origin",
            });
        }
        let id = direction(edits, &north[..2])?;
        edits.set_attribute(context.id(), 5, Value::Ref(id));
        turned.push(context.id());
    }
    Ok(turned)
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Real(value) => Some(*value),
        Value::Integer(value) => Some(*value as f64),
        _ => None,
    }
}
