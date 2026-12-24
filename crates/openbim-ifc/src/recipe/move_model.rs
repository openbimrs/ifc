//! Moving the whole model, or its origin.

use ifc_geometry::transform::Transform;
use ifc_geometry::units;
use ifc_georef::{OperationKind, OperationSource, ProjectToMap};
use ifc_model::{EntityId, Model, Transaction, Value};
use ifc_schema::Schema;

use super::context_origin::{root_contexts, stage_true_north};
use super::{all, declared, frames, slot, RecipeError};
use crate::georeferencing;

/// How to move a model: turn it about the vertical through its origin, then
/// shift it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ModelMove {
    /// The shift in metres, whatever the model's unit.
    pub translation: [f64; 3],
    /// The turn in radians, counter-clockwise seen from above.
    pub rotation: f64,
    /// Whether the model stays where it is on the map.
    ///
    /// `false` moves the building: its map conversion is left alone, so it
    /// ends up elsewhere on the map. `true` moves the origin it is measured
    /// from: the map conversion and true north are changed to match.
    pub keep_on_map: bool,
}

impl ModelMove {
    /// Shift the building by `translation`, metres.
    #[must_use]
    pub const fn by(translation: [f64; 3]) -> Self {
        Self {
            translation,
            rotation: 0.0,
            keep_on_map: false,
        }
    }

    /// Measure the model from `point` (metres, as measured now) instead: that
    /// point becomes 0, 0, 0 and the building stays where it is on the map.
    #[must_use]
    pub fn origin_at(point: [f64; 3]) -> Self {
        Self {
            translation: point.map(|value| 0.0 - value),
            rotation: 0.0,
            keep_on_map: true,
        }
    }

    /// Turn by `rotation`, radians, before the shift.
    #[must_use]
    pub const fn turned(mut self, rotation: f64) -> Self {
        self.rotation = rotation;
        self
    }

    /// The move as a transform, its shift in units of `metres`.
    fn transform(&self, metres: f64) -> Transform {
        // A quarter turn is written 0 and 1, not 6e-17.
        let clean = |value: f64| {
            let whole = value.round();
            if (value - whole).abs() < 1e-15 {
                whole + 0.0
            } else {
                value
            }
        };
        let (sin, cos) = self.rotation.sin_cos();
        let (sin, cos) = (clean(sin), clean(cos));
        Transform {
            basis: [[cos, sin, 0.0], [0.0 - sin, cos, 0.0], [0.0, 0.0, 1.0]],
            origin: self.translation.map(|value| value / metres),
        }
    }
}

/// What [`move_model`] changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct MoveReport {
    /// The placements that were relative to nothing, each rewritten. All
    /// others are relative to one of these and follow.
    pub placements: Vec<EntityId>,
    /// Products with a shape and no placement, each given one.
    pub placed: Vec<EntityId>,
    /// Coordinate operations changed so that the model stays on the map.
    pub operations: Vec<EntityId>,
    /// Contexts whose `TrueNorth` was turned along.
    pub true_north: Vec<EntityId>,
    /// Products whose placement did not resolve before either. Whether they
    /// moved is not known.
    pub unresolved: Vec<EntityId>,
}

/// Move every product of `model` by `how`.
///
/// Placements that are relative to nothing are rewritten; everything placed
/// relative to them, on a grid or along an alignment follows. Afterwards every
/// product is resolved again, and the change is undone if one of them is not
/// where it should be. The positions are those the placements state: a
/// context's `WorldCoordinateSystem` applies on top of them.
///
/// Not changed: `IfcSite.RefLatitude`, `RefLongitude` and `RefElevation`, and
/// the elevations of buildings and storeys.
///
/// # Errors
///
/// [`RecipeError::Schema`]; [`RecipeError::NotFinite`];
/// [`RecipeError::Geometry`] for a project without a usable length unit or a
/// placement that cannot be read; [`RecipeError::NotMoved`]. When
/// `keep_on_map` is set, also [`RecipeError::Georeferencing`], and
/// [`RecipeError::Unsupported`] for a conversion that cannot state the result:
/// one held in IFC2X3 property sets, a turn of an `IfcRigidOperation` or of
/// unequal factors, or contexts with an origin of their own
/// ([`reset_context_origin`](super::reset_context_origin) removes that). A
/// turn is `Unsupported` too with structural actions in global coordinates,
/// which would keep their direction.
pub fn move_model(model: &mut Model, how: &ModelMove) -> Result<MoveReport, RecipeError> {
    let schema = declared(model)?;
    if how.translation.iter().any(|value| !value.is_finite()) {
        return Err(RecipeError::NotFinite { what: "shift" });
    }
    if !how.rotation.is_finite() {
        return Err(RecipeError::NotFinite { what: "turn" });
    }
    let units = units::resolve(model)?;
    let metres = how.transform(1.0);
    if metres == Transform::identity() {
        return Ok(MoveReport::default());
    }
    let turned = metres.basis != Transform::identity().basis;
    if turned {
        refuse_global_actions(model, schema)?;
    }
    let operations = if how.keep_on_map {
        georeferencing(model).map_err(RecipeError::Georeferencing)?
    } else {
        Vec::new()
    };
    let before = frames::Positions::of(model, schema, &units);
    let mut edits = Transaction::new(model);
    let by = how.transform(units.length_to_metres);
    let staged = frames::stage(&mut edits, model, schema, &by)?;
    let mut report = MoveReport {
        placements: staged.placements,
        placed: staged.placed,
        unresolved: before.unresolved.clone(),
        ..MoveReport::default()
    };
    if how.keep_on_map {
        refuse_context_origins(model, &operations)?;
        for operation in &operations {
            stage_operation(&mut edits, model, schema, operation, how, &metres)?;
            report.operations.push(operation.operation);
        }
        if turned {
            report.true_north = stage_true_north(&mut edits, model, &metres)?;
        }
    }
    let inverse = frames::commit_moved(edits, model, &units, &before, &metres)?;
    if let Some(entity) = off_the_map(model, &operations, &metres) {
        frames::undo(model, inverse);
        return Err(RecipeError::Unsupported {
            entity,
            reason: "the coordinate operation cannot state the moved origin",
        });
    }
    Ok(report)
}

/// The first operation that no longer takes the moved model to where it was.
fn off_the_map(model: &Model, before: &[ProjectToMap], by: &Transform) -> Option<EntityId> {
    let first = before.first()?.operation;
    let Ok(after) = georeferencing(model) else {
        return Some(first);
    };
    let probes = [
        [0.0; 3],
        [100.0, 0.0, 0.0],
        [0.0, 100.0, 0.0],
        [0.0, 0.0, 100.0],
    ];
    before.iter().enumerate().find_map(|(index, old)| {
        let same = after.get(index).is_some_and(|new| {
            probes.iter().all(|point| {
                let (was, is) = (old.map_point(*point), new.map_point(by.apply(*point)));
                was.iter().zip(is).all(|(a, b)| (a - b).abs() < 1e-6)
            })
        });
        (!same).then_some(old.operation)
    })
}

fn refuse_global_actions(model: &Model, schema: &Schema) -> Result<(), RecipeError> {
    let Some(slot) = slot(schema, "IfcStructuralActivity", "GlobalOrLocal") else {
        return Ok(());
    };
    let global = |id: &EntityId| {
        let value = model
            .get(*id)
            .and_then(|entity| entity.attributes.get(slot));
        matches!(value, Some(Value::Enum(name)) if &**name == "GLOBAL_COORDS")
    };
    match all(model, schema, "IfcStructuralActivity")
        .iter()
        .find(|id| global(id))
    {
        Some(&entity) => Err(RecipeError::Unsupported {
            entity,
            reason: "a structural action in global coordinates does not turn with the model",
        }),
        None => Ok(()),
    }
}

/// The operation applies to coordinates that the context's own origin also
/// takes part in; which comes first is not for this recipe to decide.
fn refuse_context_origins(model: &Model, operations: &[ProjectToMap]) -> Result<(), RecipeError> {
    if operations.is_empty() {
        return Ok(());
    }
    match root_contexts(model)?
        .into_iter()
        .find(|(_, frame)| *frame != Transform::identity())
    {
        Some((entity, _)) => Err(RecipeError::Unsupported {
            entity,
            reason: "the context has an origin of its own; reset it first",
        }),
        None => Ok(()),
    }
}

/// Stage `operation` for coordinates that `by` (metres) has moved.
fn stage_operation(
    edits: &mut Transaction,
    model: &Model,
    schema: &Schema,
    operation: &ProjectToMap,
    how: &ModelMove,
    by: &Transform,
) -> Result<(), RecipeError> {
    let id = operation.operation;
    let refuse = |reason| Err(RecipeError::Unsupported { entity: id, reason });
    if matches!(operation.source, OperationSource::PropertySet { .. }) {
        return refuse("a map conversion held in property sets is not changed");
    }
    let turned = by.basis != Transform::identity().basis;
    // Where the new origin was: the shift undone, then the turn.
    let shift = by.origin;
    let was = by
        .basis
        .map(|axis| 0.0 - (axis[0] * shift[0] + axis[1] * shift[1] + axis[2] * shift[2]));
    let map = operation
        .map_point(was)
        .map(|value| value / operation.map_unit.metres_per_unit);
    let names = match &operation.kind {
        OperationKind::RigidOperation { height } => {
            if turned {
                return refuse("an IfcRigidOperation states no turn");
            }
            if height.is_none() && shift[2] != 0.0 {
                return refuse("the operation states no height to change");
            }
            ["FirstCoordinate", "SecondCoordinate", "Height"]
        }
        OperationKind::MapConversionScaled { factors } if turned && factors.0 != factors.1 => {
            return refuse("a turn with different factors along x and y");
        }
        _ => ["Eastings", "Northings", "OrthogonalHeight"],
    };
    let Some(entity) = model.get(id) else {
        return refuse("the operation is not in the model");
    };
    let mut set = |name: &str, value: f64| {
        let Some(slot) = slot(schema, &entity.type_name, name) else {
            return;
        };
        let value = match entity.attributes.get(slot) {
            Some(Value::Typed { type_name, .. }) => Value::Typed {
                type_name: type_name.clone(),
                value: Box::new(Value::Real(value)),
            },
            // A height the file leaves out stays out.
            Some(Value::Null) if name == "Height" => return,
            _ => Value::Real(value),
        };
        edits.set_attribute(id, slot, value);
    };
    for (name, value) in names.into_iter().zip(map) {
        set(name, value);
    }
    if turned {
        let (sin, cos) = how.rotation.sin_cos();
        let (x, y) = operation.x_axis_direction;
        set("XAxisAbscissa", x * cos + y * sin);
        set("XAxisOrdinate", y * cos - x * sin);
    }
    Ok(())
}
