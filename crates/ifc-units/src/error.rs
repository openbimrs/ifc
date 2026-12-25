//! Why a unit has no exact meaning.

use std::fmt;
use std::sync::Arc;

use ifc_model::EntityId;
use ifc_schema::SchemaVersion;

/// Why a unit cannot be resolved.
///
/// Exhaustive on purpose: `ifc-geometry` and `ifc-properties` turn each into an
/// error of their own, and one they do not know must not compile.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::exhaustive_enums)]
pub enum UnitError {
    /// The reader's diagnostics may hide a unit record.
    IncompleteModel {
        /// How many diagnostics the model carries.
        diagnostics: usize,
    },
    /// The reader reported a record the resolution reads: its id is defined
    /// more than once, or a skipped record had it.
    DamagedRecord {
        /// The record.
        entity: EntityId,
        /// Position of the first diagnostic naming it.
        diagnostic: usize,
    },
    /// A reference to an entity the model does not hold.
    MissingReference {
        /// The entity holding the reference.
        from: EntityId,
        /// The missing one.
        to: EntityId,
    },
    /// The release declares no entity of this type.
    NotInSchema {
        /// The entity.
        entity: EntityId,
        /// Its type.
        name: Arc<str>,
        /// The release.
        schema: SchemaVersion,
    },
    /// A record with more or fewer slots than its type has.
    MalformedSlots {
        /// The entity.
        entity: EntityId,
        /// Its type.
        type_name: Arc<str>,
        /// The slots its type has.
        expected: usize,
        /// The slots it has.
        actual: usize,
    },
    /// A reference or list of references that is not one.
    MalformedReference {
        /// The entity.
        entity: EntityId,
        /// The attribute.
        attribute: &'static str,
    },
    /// A set that names a member twice.
    DuplicateMember {
        /// The entity.
        entity: EntityId,
        /// The attribute.
        attribute: &'static str,
        /// The member.
        member: EntityId,
    },
    /// The model has no `IfcProject`.
    NoProject,
    /// The model has several `IfcProject`s.
    MultipleProjects {
        /// The first.
        first: EntityId,
        /// The second.
        second: EntityId,
    },
    /// The project assigns no unit of the needed type.
    NoProjectUnit {
        /// The unit type.
        unit_type: Arc<str>,
        /// The project.
        project: EntityId,
        /// Its `IfcUnitAssignment`, when it names one.
        assignment: Option<EntityId>,
    },
    /// The project assigns two units of the needed type.
    DuplicateProjectUnit {
        /// The unit type.
        unit_type: Arc<str>,
        /// The first.
        first: EntityId,
        /// The second.
        second: EntityId,
    },
    /// Not a unit with an SI conversion: no `IfcUnit` at all, or a
    /// context-dependent or monetary one.
    UnsupportedUnit {
        /// The entity.
        unit: EntityId,
        /// Its type.
        type_name: Arc<str>,
    },
    /// A unit attribute that is not what it must be.
    MalformedUnit {
        /// The unit or a part of it.
        entity: EntityId,
        /// The attribute.
        attribute: &'static str,
    },
    /// A prefix that is no `IfcSIPrefix`.
    UnknownPrefix {
        /// The unit.
        unit: EntityId,
        /// The prefix as written.
        prefix: Arc<str>,
    },
    /// An `IfcSIUnit` name or a unit type without known dimensions.
    UnknownUnitName {
        /// The unit.
        unit: EntityId,
        /// The name or type as written.
        name: Arc<str>,
    },
    /// Dimensions that contradict the unit type, the declared `Dimensions` or
    /// the unit a conversion factor is stated in.
    DimensionMismatch {
        /// The unit.
        unit: EntityId,
        /// The dimensions required.
        expected: [i32; 7],
        /// Those found.
        found: [i32; 7],
    },
    /// A unit with an offset, where only a factor applies (#110).
    UnsupportedOffset {
        /// The unit.
        unit: EntityId,
    },
    /// Conversion-based units that define each other.
    CyclicConversion {
        /// The units, closing on the first.
        cycle: Vec<EntityId>,
    },
    /// A chain of units deeper than the budget.
    ChainTooDeep {
        /// Where it ran out.
        unit: EntityId,
        /// The budget.
        max_depth: usize,
    },
    /// The project's length or plane angle unit cannot be read.
    ProjectUnit {
        /// The assigned unit.
        unit: EntityId,
        /// `LENGTHUNIT` or `PLANEANGLEUNIT`.
        unit_type: &'static str,
        /// Why.
        cause: Box<UnitError>,
    },
}

impl fmt::Display for UnitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompleteModel { diagnostics } => {
                write!(f, "{diagnostics} reader diagnostics may hide a unit record")
            }
            Self::DamagedRecord { entity, diagnostic } => {
                write!(
                    f,
                    "{entity} was reported by the reader (diagnostic {diagnostic})"
                )
            }
            Self::MissingReference { from, to } => {
                write!(f, "{from} references missing entity {to}")
            }
            Self::NotInSchema {
                entity,
                name,
                schema,
            } => write!(
                f,
                "{entity} is an {name}, which {schema:?} does not declare"
            ),
            Self::MalformedSlots {
                entity,
                type_name,
                expected,
                actual,
            } => write!(
                f,
                "{entity} ({type_name}) has {actual} attributes, not {expected}"
            ),
            Self::MalformedReference { entity, attribute } => {
                write!(f, "{attribute} of {entity} is not a reference")
            }
            Self::DuplicateMember {
                entity,
                attribute,
                member,
            } => write!(f, "{attribute} of {entity} names {member} twice"),
            Self::NoProject => write!(f, "the model has no IfcProject"),
            Self::MultipleProjects { first, second } => {
                write!(f, "{first} and {second} are both the model's IfcProject")
            }
            Self::NoProjectUnit { unit_type, .. } => {
                write!(f, "the project assigns no {unit_type}")
            }
            Self::DuplicateProjectUnit {
                unit_type,
                first,
                second,
            } => write!(f, "{first} and {second} are both the project's {unit_type}"),
            Self::UnsupportedUnit { unit, type_name } => {
                write!(f, "{unit} is an {type_name}, which has no SI conversion")
            }
            Self::MalformedUnit { entity, attribute } => {
                write!(f, "{attribute} of {entity} is malformed")
            }
            Self::UnknownPrefix { unit, prefix } => {
                write!(f, "{prefix} of {unit} is not an IfcSIPrefix")
            }
            Self::UnknownUnitName { unit, name } => {
                write!(f, "{name} of {unit} is no unit with known dimensions")
            }
            Self::DimensionMismatch {
                unit,
                expected,
                found,
            } => write!(
                f,
                "{unit} has the dimensions {found:?}, not {expected:?} (IfcNamedUnit WR1)"
            ),
            Self::UnsupportedOffset { unit } => {
                write!(f, "{unit} has an offset, so no factor")
            }
            Self::CyclicConversion { cycle } => {
                write!(f, "the units {cycle:?} define each other")
            }
            Self::ChainTooDeep { unit, max_depth } => {
                write!(f, "the chain of units at {unit} is deeper than {max_depth}")
            }
            Self::ProjectUnit {
                unit,
                unit_type,
                cause,
            } => write!(f, "the project's {unit_type} {unit}: {cause}"),
        }
    }
}

impl std::error::Error for UnitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ProjectUnit { cause, .. } => Some(cause),
            _ => None,
        }
    }
}
