//! Cost schedules as tables (#476): [`import`] builds an `IfcCostSchedule`
//! from a [`Sheet`], [`export`] writes one worked out.
//!
//! A row is a cost item. The columns are named by the header, in any order:
//!
//! | Column | Meaning |
//! | --- | --- |
//! | `Index` | The level in the tree: 1 for a top item, 2 for one nested in it |
//! | `Identification`, `Name`, `Description` | The item's attributes |
//! | `Unit` | What a quantity counts and a cost is per: `m`, `m2`, `m3`, `kg`, `t`, `h`, `d`, or the name of a piece such as `sack` |
//! | `Quantity` | A number |
//! | `Query`, `Property` | Instead of a number: the elements a selector selects, and the quantity of theirs that counts |
//! | `Value` | The cost of one unit, or in all without a quantity |
//! | `Material Cost`, any `... Cost` | The same for one category |
//! | `Total` | Written by [`export`]; [`import`] compares it with what it computes |
//!
//! The names are those of `IfcOpenShell`'s `ifc5d`. The quantities of elements
//! are linked, not copied: change one in the model and the cost follows.
//!
//! An item without costs of its own above others gets a value of category `*`,
//! which IFC defines as the sum of the nested costs.
//!
//! Both directions report what they could not carry as [`CostSheetNote`]s.

#![cfg(feature = "cost-sheet")]

mod export;
mod import;
mod units;

use std::fmt;

use ifc_model::EntityId;

use crate::costing::CostingError;
use crate::selector::SelectorError;
use crate::AuthoringError;

pub use export::export;
pub use import::{import, CostSheetOptions, ImportedCosts};

#[allow(unused_imports)] // for the documentation above
use crate::sheet::Sheet;

/// What did not carry over. The rest did.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum CostSheetNote {
    /// A column the format does not know; its cells were not read.
    UnknownColumn {
        /// The header cell.
        name: String,
    },
    /// The `Total` of a row is not what its item comes to.
    TotalDiffers {
        /// The row, the header being 1.
        row: usize,
        /// What the table states.
        stated: f64,
        /// What the model gives.
        computed: Option<f64>,
    },
    /// Selected elements lack the quantity named, so the row counts too
    /// little.
    WithoutQuantity {
        /// The row, the header being 1.
        row: usize,
        /// The elements.
        elements: Vec<EntityId>,
    },
    /// A value has a formula, dates, a condition or a name. The table has the
    /// amount it comes to.
    ValueSimplified {
        /// The `IfcCostValue`.
        value: EntityId,
    },
    /// The item has several quantities of its own. The table has the sum.
    QuantitiesSummed {
        /// The `IfcCostItem`.
        item: EntityId,
    },
}

impl fmt::Display for CostSheetNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownColumn { name } => write!(f, "column {name:?} is not known and not read"),
            Self::TotalDiffers {
                row,
                stated,
                computed: Some(computed),
            } => write!(
                f,
                "row {row}: the total is stated as {stated} and comes to {computed}"
            ),
            Self::TotalDiffers { row, stated, .. } => {
                write!(
                    f,
                    "row {row}: the total is stated as {stated} and the item has none"
                )
            }
            Self::WithoutQuantity { row, elements } => write!(
                f,
                "row {row}: {} selected element(s) lack the quantity",
                elements.len()
            ),
            Self::ValueSimplified { value } => write!(
                f,
                "#{}: only the amount is in the table, not its formula, dates, condition or name",
                value.0
            ),
            Self::QuantitiesSummed { item } => {
                write!(
                    f,
                    "#{}: several quantities are in the table as their sum",
                    item.0
                )
            }
        }
    }
}

/// Why a table or a schedule was refused. The model is unchanged.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum CostSheetError {
    /// The header lacks a column there has to be.
    MissingColumn {
        /// Its name.
        name: &'static str,
    },
    /// The header names a column twice.
    DuplicateColumn {
        /// Its name.
        name: String,
    },
    /// A cell cannot be read.
    Cell {
        /// The row, the header being 1.
        row: usize,
        /// The column's name.
        column: String,
        /// Why.
        reason: String,
    },
    /// A row's selector was refused.
    Query {
        /// The row, the header being 1.
        row: usize,
        /// Why.
        error: SelectorError,
    },
    /// A cost cannot be worked out.
    Costing(CostingError),
    /// The entity is no `IfcCostSchedule`.
    NoSchedule {
        /// The entity.
        entity: EntityId,
    },
    /// The model refused the items.
    Authoring(AuthoringError),
}

impl fmt::Display for CostSheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingColumn { name } => write!(f, "the table has no column {name:?}"),
            Self::DuplicateColumn { name } => write!(f, "the table has two columns {name:?}"),
            Self::Cell {
                row,
                column,
                reason,
            } => write!(f, "row {row}, {column}: {reason}"),
            Self::Query { row, error } => write!(f, "row {row}, Query: {error}"),
            Self::Costing(error) => write!(f, "{error}"),
            Self::NoSchedule { entity } => write!(f, "#{} is no IfcCostSchedule", entity.0),
            Self::Authoring(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for CostSheetError {}
