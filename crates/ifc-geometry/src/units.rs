//! Unit resolution: what one coordinate unit actually means.
//!
//! # Why this is not optional
//!
//! IFC coordinates are bare numbers. `IFCCARTESIANPOINT((3000.,0.,0.))` is
//! three metres or three millimetres depending on the project's
//! `IfcUnitAssignment`, and nothing in the geometry says which. A viewer that
//! assumes metres renders a 1000x oversized building; one that assumes
//! millimetres renders a speck.
//!
//! The resolved [`UnitScale`] is therefore an input to every lowering
//! operation, not an afterthought. IFC defines no default length or plane
//! angle unit, and `UnitsInContext` is optional on `IfcContext` in IFC4 and
//! IFC4X3, so a model that does not declare its length unit has no scale to
//! resolve: [`resolve`] refuses it (#585).
//!
//! # What is resolved
//!
//! - `IfcSIUnit` with an `IfcSIPrefix` (`MILLI`, `CENTI`, `KILO`, ...); a
//!   length unit must be the `METRE` and an angle unit the `RADIAN`
//!   (`IfcNamedUnit` WR1)
//! - `IfcConversionBasedUnit` (inch, foot, degree): its `ValueComponent`
//!   stated in its `UnitComponent`, so an inch given as 25.4 millimetres reads
//!   as 0.0254 metres
//! - Angle units, because `IfcPlaneAngleMeasure` may be degrees or radians and
//!   every rotation depends on knowing which. A missing angle unit is refused
//!   only where an angle is read ([`UnitScale::angle`])
//!
//! # What is refused
//!
//! No project, no `UnitsInContext`, no `LENGTHUNIT`; two projects; two units
//! of one type; an unknown prefix; a misnamed SI unit; a context-dependent or
//! offset unit; a conversion factor that is not a positive finite number.
//! A project, assignment, assigned unit, conversion factor, unit component or
//! `Dimensions` the reader reported, and a lenient model whose skipped records
//! may hide one, are refused too (#684).
//! So are a record of the length or angle unit with a wrong number of slots,
//! and one whose `Dimensions` contradict its type (#590). A broken unit of
//! another kind does not matter here. A conversion-based unit may be defined
//! through another one.

use crate::error::{GeometryError, GeometryResult};
use ifc_model::{EntityId, Model};
use ifc_units::UnitError;

/// Multipliers converting file units into SI base units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnitScale {
    /// Multiply a stored length by this to get metres.
    pub length_to_metres: f64,
    /// Multiply a stored plane angle by this to get radians; `None` when the
    /// project declares no `PLANEANGLEUNIT`.
    pub angle_to_radians: Option<f64>,
}

impl UnitScale {
    /// Metres and radians, both factors of one; never a fallback for a
    /// model's missing units.
    pub const SI: Self = Self {
        length_to_metres: 1.0,
        angle_to_radians: Some(1.0),
    };

    /// Convert a stored length to metres.
    pub fn length(&self, value: f64) -> f64 {
        value * self.length_to_metres
    }

    /// Convert a stored plane angle to radians.
    ///
    /// `entity` is the entity holding the angle; it names the refusal when the
    /// project declares no angle unit.
    pub fn angle(&self, entity: EntityId, value: f64) -> GeometryResult<f64> {
        Ok(value * self.radians_per_unit(entity)?)
    }

    /// Radians per stored plane angle unit.
    ///
    /// # Errors
    ///
    /// [`GeometryError::AngleUnitUndeclared`] naming `entity` when the project
    /// declares no angle unit.
    pub fn radians_per_unit(&self, entity: EntityId) -> GeometryResult<f64> {
        self.angle_to_radians
            .ok_or(GeometryError::AngleUnitUndeclared { entity })
    }

    /// Are lengths already in metres?
    pub fn is_metric_identity(&self) -> bool {
        (self.length_to_metres - 1.0).abs() < f64::EPSILON
    }
}

/// Resolve the project's unit assignment.
///
/// Reads the length and angle units from `IfcProject.UnitsInContext`, through
/// [`ifc_units::length_and_angle`], which `ifc-properties` shares. Any `Err`
/// means the model has no usable scale; nothing is assumed.
///
/// # Errors
///
/// [`GeometryError::LengthUnitUndeclared`] when there is no project, no
/// assignment or no `LENGTHUNIT`; [`GeometryError::UnitsAmbiguous`] for two
/// projects or two units of one type; [`GeometryError::UnitUnreadable`] for a
/// declared length or angle unit without an exact factor;
/// [`GeometryError::UnitRecordDamaged`] for a unit record the reader reported
/// and [`GeometryError::UnitsIncomplete`] when its diagnostics may hide one
/// (#684). A missing angle unit
/// is not an error here: see [`UnitScale::angle`].
pub fn resolve(model: &Model) -> GeometryResult<UnitScale> {
    let units = ifc_units::length_and_angle(model).map_err(|error| refused(model, error))?;
    Ok(UnitScale {
        length_to_metres: units.length_to_metres,
        angle_to_radians: units.angle_to_radians,
    })
}

/// The refusals of `ifc-units` as this crate's errors.
fn refused(model: &Model, error: UnitError) -> GeometryError {
    match error {
        UnitError::IncompleteModel { diagnostics } => {
            GeometryError::UnitsIncomplete { diagnostics }
        }
        UnitError::DamagedRecord { entity, diagnostic } => {
            GeometryError::UnitRecordDamaged { entity, diagnostic }
        }
        UnitError::MissingReference { from, to } => GeometryError::MissingEntity {
            referrer: from,
            missing: to,
        },
        UnitError::NoProject => GeometryError::LengthUnitUndeclared {
            project: None,
            assignment: None,
        },
        UnitError::MultipleProjects { first, second } => GeometryError::UnitsAmbiguous {
            first,
            second,
            kind: "IFCPROJECT",
        },
        UnitError::NoProjectUnit {
            project,
            assignment,
            ..
        } => GeometryError::LengthUnitUndeclared {
            project: Some(project),
            assignment,
        },
        UnitError::DuplicateProjectUnit {
            unit_type,
            first,
            second,
        } => GeometryError::UnitsAmbiguous {
            first,
            second,
            kind: if &*unit_type == "LENGTHUNIT" {
                "LENGTHUNIT"
            } else {
                "PLANEANGLEUNIT"
            },
        },
        UnitError::ProjectUnit {
            unit,
            unit_type,
            cause,
        } => GeometryError::UnitUnreadable {
            unit,
            unit_type,
            detail: cause.to_string(),
        },
        // Only the assignment is read as a unit outside `ProjectUnit`.
        UnitError::UnsupportedUnit { unit, type_name } => GeometryError::WrongEntityType {
            entity: unit,
            actual: type_name.to_string(),
            expected: "IFCUNITASSIGNMENT",
        },
        UnitError::MalformedReference { entity, .. }
        | UnitError::DuplicateMember { entity, .. } => GeometryError::Degenerate {
            entity,
            type_name: model
                .get(entity)
                .map_or_else(String::new, |entity| entity.type_name.to_string()),
            detail: error.to_string(),
        },
        // Refusals of one unit, which `ProjectUnit` wraps.
        UnitError::NotInSchema { .. }
        | UnitError::MalformedSlots { .. }
        | UnitError::MalformedUnit { .. }
        | UnitError::UnknownPrefix { .. }
        | UnitError::UnknownUnitName { .. }
        | UnitError::DimensionMismatch { .. }
        | UnitError::UnsupportedOffset { .. }
        | UnitError::CyclicConversion { .. }
        | UnitError::ChainTooDeep { .. } => GeometryError::Units(error.to_string()),
    }
}

#[cfg(test)]
mod tests;
