//! The refusals of `ifc-units` as this crate's errors.

use ifc_units::UnitError;

use super::super::ExactPropertyError;
use super::ExactUnitError;

impl From<UnitError> for ExactUnitError {
    fn from(error: UnitError) -> Self {
        match error {
            UnitError::IncompleteModel { diagnostics } => {
                ExactPropertyError::IncompleteModel { diagnostics }.into()
            }
            UnitError::MissingReference { from, to } => {
                ExactPropertyError::MissingReference { from, to }.into()
            }
            UnitError::NotInSchema {
                entity,
                name,
                schema,
            } => ExactPropertyError::NotInSchema {
                entity,
                name,
                schema,
            }
            .into(),
            UnitError::MalformedSlots {
                entity,
                type_name,
                expected,
                actual,
            } => ExactPropertyError::MalformedEntitySlots {
                entity,
                type_name,
                expected,
                actual,
            }
            .into(),
            UnitError::MalformedReference { entity, attribute } => {
                ExactPropertyError::MalformedAggregate { entity, attribute }.into()
            }
            UnitError::DuplicateMember {
                entity,
                attribute,
                member,
            } => ExactPropertyError::DuplicateAggregateMember {
                entity,
                attribute,
                member,
            }
            .into(),
            UnitError::DamagedRecord { entity, diagnostic } => {
                Self::DamagedRecord { entity, diagnostic }
            }
            UnitError::NoProject => Self::NoProject,
            UnitError::MultipleProjects { first, second } => {
                Self::MultipleProjects { first, second }
            }
            UnitError::NoProjectUnit { unit_type, .. } => Self::NoProjectUnit { unit_type },
            UnitError::DuplicateProjectUnit {
                unit_type,
                first,
                second,
            } => Self::DuplicateProjectUnit {
                unit_type,
                first,
                second,
            },
            UnitError::UnsupportedUnit { unit, type_name } => {
                Self::UnsupportedUnit { unit, type_name }
            }
            UnitError::MalformedUnit { entity, attribute } => {
                Self::MalformedUnit { entity, attribute }
            }
            UnitError::UnknownPrefix { unit, prefix } => Self::UnknownPrefix { unit, prefix },
            UnitError::UnknownUnitName { unit, name } => Self::UnknownUnitName { unit, name },
            UnitError::DimensionMismatch {
                unit,
                expected,
                found,
            } => Self::DimensionMismatch {
                unit,
                expected,
                found,
            },
            UnitError::UnsupportedOffset { unit } => Self::UnsupportedOffset { unit },
            UnitError::CyclicConversion { cycle } => Self::CyclicConversion { cycle },
            UnitError::ChainTooDeep { unit, max_depth } => {
                Self::ConversionChainTooDeep { unit, max_depth }
            }
            UnitError::ProjectUnit { cause, .. } => (*cause).into(),
        }
    }
}
