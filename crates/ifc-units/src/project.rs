//! The units the project assigns.

use std::sync::Arc;

use ifc_model::{EntityId, Model, Value};

use crate::refs::{ref_at, refs_at};
use crate::resolve::{declared_unit_type, Rules, UnitReader};
use crate::UnitError;

/// `IfcProject.UnitsInContext`, the same slot in every bundled release.
const UNITS_IN_CONTEXT: usize = 8;
/// `IfcNamedUnit.UnitType`.
const UNIT_TYPE: usize = 1;

impl UnitReader<'_> {
    /// The one unit of `unit_type` (`LENGTHUNIT`, `AREADENSITYUNIT`, ...) the
    /// single project assigns, unresolved.
    ///
    /// # Errors
    ///
    /// [`UnitError::NoProject`], [`UnitError::MultipleProjects`],
    /// [`UnitError::NoProjectUnit`], [`UnitError::DuplicateProjectUnit`], and
    /// any refusal of a record on the way, the other assigned units included.
    pub fn project_unit(&self, unit_type: &Arc<str>) -> Result<EntityId, UnitError> {
        let (project, assignment) = self.assignment()?;
        let missing = || {
            self.damage.undeclared(UnitError::NoProjectUnit {
                unit_type: unit_type.clone(),
                project,
                assignment,
            })
        };
        let Some(assignment) = assignment else {
            return Err(missing());
        };
        let mut found = None;
        for unit in self.assigned(assignment)? {
            let entity = self.record_of(assignment, unit)?;
            self.rules.require_slots(unit, entity)?;
            if !self.rules.is_unit(&entity.type_name) {
                return Err(UnitError::UnsupportedUnit {
                    unit,
                    type_name: entity.type_name.clone(),
                });
            }
            let declared = declared_unit_type(self.rules, unit, entity)?;
            if declared.is_some_and(|declared| declared.eq_ignore_ascii_case(unit_type)) {
                if let Some(first) = found.replace(unit) {
                    return Err(UnitError::DuplicateProjectUnit {
                        unit_type: unit_type.clone(),
                        first,
                        second: unit,
                    });
                }
            }
        }
        found.ok_or_else(missing)
    }

    /// The single project and its `IfcUnitAssignment`, `None` when it names
    /// none.
    fn assignment(&self) -> Result<(EntityId, Option<EntityId>), UnitError> {
        let project = match self.model.ids_of_type("IFCPROJECT") {
            [] => return Err(self.damage.no_project()),
            [project] => *project,
            [first, second, ..] => {
                return Err(UnitError::MultipleProjects {
                    first: *first,
                    second: *second,
                })
            }
        };
        let entity = self.record_of(project, project)?;
        if matches!(self.rules, Rules::Release(..)) {
            self.rules.require_slots(project, entity)?;
        }
        let value = entity.attributes.get(UNITS_IN_CONTEXT);
        // Optional in IFC4, mandatory in IFC2X3; a `$` states no units either
        // way.
        if matches!(value, None | Some(Value::Null)) {
            return Ok((project, None));
        }
        let assignment = ref_at(project, value, "UnitsInContext")?;
        let entity = self.record_of(project, assignment)?;
        if matches!(self.rules, Rules::Release(..)) {
            self.rules.require_slots(assignment, entity)?;
        }
        if !entity.is_type("IFCUNITASSIGNMENT") {
            return Err(UnitError::UnsupportedUnit {
                unit: assignment,
                type_name: entity.type_name.clone(),
            });
        }
        Ok((project, Some(assignment)))
    }

    fn assigned(&self, assignment: EntityId) -> Result<Vec<EntityId>, UnitError> {
        let entity = self.record_of(assignment, assignment)?;
        refs_at(assignment, entity.attributes.first(), "Units")
    }

    /// A record that exists and the reader did not report.
    fn record_of(&self, from: EntityId, id: EntityId) -> Result<&ifc_model::Entity, UnitError> {
        let entity = self
            .model
            .get(id)
            .ok_or(UnitError::MissingReference { from, to: id })?;
        self.damage.check(id)?;
        Ok(entity)
    }
}

/// The project's length and plane angle units, as factors.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct LengthAndAngle {
    /// Metres per stored length.
    pub length_to_metres: f64,
    /// Radians per stored plane angle; `None` when the project assigns no
    /// `PLANEANGLEUNIT`.
    pub angle_to_radians: Option<f64>,
}

/// The project's length and plane angle units.
///
/// Needs no declared release, and refuses only what makes one of the two
/// doubtful; see the [crate documentation](crate). An assigned unit that is
/// missing from the model is refused whatever it was: its type is unknown.
///
/// # Errors
///
/// [`UnitError::NoProject`], [`UnitError::MultipleProjects`],
/// [`UnitError::NoProjectUnit`] without a length unit,
/// [`UnitError::DuplicateProjectUnit`] for two of one kind, and
/// [`UnitError::ProjectUnit`] naming the one that cannot be read. A missing
/// angle unit is no error.
pub fn length_and_angle(model: &Model) -> Result<LengthAndAngle, UnitError> {
    const KINDS: [&str; 2] = ["LENGTHUNIT", "PLANEANGLEUNIT"];
    let mut reader = UnitReader::with_rules(model, Rules::Common)?;
    let (project, assignment) = reader.assignment()?;
    let undeclared = |reader: &UnitReader<'_>| {
        reader.damage.undeclared(UnitError::NoProjectUnit {
            unit_type: KINDS[0].into(),
            project,
            assignment,
        })
    };
    let Some(units) = assignment else {
        return Err(undeclared(&reader));
    };
    // Classify every member first: two units of one type are ambiguous even
    // when the first cannot be read.
    let mut found = [None; 2];
    for unit in reader.assigned(units)? {
        let entity = reader.record_of(units, unit)?;
        let Some(Value::Enum(unit_type)) = entity.attributes.get(UNIT_TYPE) else {
            continue;
        };
        let named = Rules::Common.is_unit(&entity.type_name);
        let Some(kind) = KINDS.iter().position(|kind| named && **kind == **unit_type) else {
            continue;
        };
        if let Some(first) = found[kind].replace(unit) {
            return Err(UnitError::DuplicateProjectUnit {
                unit_type: KINDS[kind].into(),
                first,
                second: unit,
            });
        }
    }
    let mut factors = [None; 2];
    for (kind, unit) in found.into_iter().enumerate() {
        let Some(unit) = unit else { continue };
        let resolved = reader.resolve(unit).map_err(|cause| match cause {
            UnitError::DamagedRecord { .. } => cause,
            cause => UnitError::ProjectUnit {
                unit,
                unit_type: KINDS[kind],
                cause: Box::new(cause),
            },
        })?;
        factors[kind] = Some(resolved.scale);
    }
    let [Some(length_to_metres), angle_to_radians] = factors else {
        return Err(undeclared(&reader));
    };
    reader.settle(LengthAndAngle {
        length_to_metres,
        angle_to_radians,
    })
}
