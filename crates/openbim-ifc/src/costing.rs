//! Costs and work computed from what a model states (#489).
//!
//! `ifc-cost` reads cost items and adds up the amounts they state.
//! [`cost_of`] works an item out: it sums its quantities, its own or those of
//! the elements it is assigned to, evaluates the formulas of its values, and
//! multiplies. [`work_of`] does the same for a resource from its productivity.
//!
//! The rules are those of the documentation of `IfcCostItem`, `IfcAppliedValue`
//! and `IfcResourceTime`:
//!
//! - The values of an item add up. With quantities they are unit costs and are
//!   multiplied by the total quantity, without they are totals.
//! - The quantities of an item are all of one type.
//! - A value outside its `ApplicableDate` and `FixedUntilDate` does not count.
//! - A value of a nested item that states neither an amount nor components is
//!   the sum of the nested costs of its `Category`, with `*` of all of them.
//!
//! What they leave open is refused by name: `SUBTRACT` and `DIVIDE` of more
//! than two components, money added to a ratio, a rate per area for a volume.
//! IFC2X3 states costs another way and is refused as a release.

#![cfg(feature = "costing")]

mod amount;
mod item;
mod quantity;
mod resource;

use std::fmt;

use ifc_model::{EntityId, Model};
use ifc_properties::{ExactPropertyError, ExactUnitError};
use ifc_schema::SchemaVersion;

pub use amount::Worth;
pub use item::{cost_of, CostPart, CostingOptions, ItemCost};
pub use quantity::ItemQuantity;
pub use resource::{work_of, ResourceWork, PRODUCTIVITY_SET};

/// Why a cost or a resource's work could not be computed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum CostingError {
    /// The model declares no release this works for (IFC4 or IFC4X3), or
    /// cannot be read exactly.
    Model(ExactPropertyError),
    /// The entity is not there or not of the type asked for.
    WrongEntity {
        /// The entity.
        entity: EntityId,
        /// What was expected.
        expected: &'static str,
    },
    /// A quantity of an element cannot be read exactly.
    Property {
        /// The element.
        entity: EntityId,
        /// Why.
        error: ExactPropertyError,
    },
    /// A unit cannot be resolved exactly.
    Unit {
        /// The quantity or value that needs it.
        entity: EntityId,
        /// Why.
        error: ExactUnitError,
    },
    /// The quantities of an item are of different types and have no sum.
    MixedQuantities {
        /// The cost item or resource.
        entity: EntityId,
        /// Two of the types, as measures.
        measures: [String; 2],
    },
    /// A formula or a value has no defined result.
    Undefined {
        /// The applied value, cost item or resource.
        entity: EntityId,
        /// Why.
        reason: &'static str,
    },
    /// A value has a date and no date was given to compute for.
    NeedsDate {
        /// The applied value.
        entity: EntityId,
    },
    /// Values nest too deeply, or in a circle.
    TooDeep {
        /// Where it was given up.
        entity: EntityId,
    },
}

impl fmt::Display for CostingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Model(error) => write!(f, "{error}"),
            Self::WrongEntity { entity, expected } => write!(f, "#{} is no {expected}", entity.0),
            Self::Property { entity, error } => write!(f, "#{}: {error}", entity.0),
            Self::Unit { entity, error } => write!(f, "#{}: {error}", entity.0),
            Self::MixedQuantities { entity, measures } => write!(
                f,
                "#{} has quantities of {} and {}, which have no sum",
                entity.0, measures[0], measures[1]
            ),
            Self::Undefined { entity, reason } => write!(f, "#{}: {reason}", entity.0),
            Self::NeedsDate { entity } => write!(
                f,
                "#{} applies at certain dates; name the date to compute for",
                entity.0
            ),
            Self::TooDeep { entity } => write!(f, "#{} nests too deeply or in a circle", entity.0),
        }
    }
}

impl std::error::Error for CostingError {}

/// The release, when it is one this module's rules are written for.
fn require_release(model: &Model) -> Result<(), CostingError> {
    match ifc_properties::exact_schema(model).map_err(CostingError::Model)? {
        SchemaVersion::Ifc4 | SchemaVersion::Ifc4x3 => Ok(()),
        _ => Err(CostingError::Model(ExactPropertyError::UnsupportedSchema {
            schema: model.header().schema_token().unwrap_or_default().into(),
        })),
    }
}
