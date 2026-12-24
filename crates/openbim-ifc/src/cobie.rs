//! `COBie` 2.4 handover tables (#477): [`export`] writes a model as the sheets
//! a facility manager takes over, [`Cobie::check`] says what they lack.
//!
//! | Sheet | From |
//! | --- | --- |
//! | `Contact` | Every person in an organization, and every `IfcActor` |
//! | `Facility` | Every building; a workbook may have one |
//! | `Floor`, `Space` | Building storeys and spaces |
//! | `Zone` | Zones, one row for each space |
//! | `Type`, `Component` | Element types and elements that are maintained |
//! | `System` | Systems, one row for each component |
//! | `Assembly`, `Connection` | Components of components, and joined ports |
//! | `Spare`, `Resource` | Product and equipment resources |
//! | `Job` | Tasks that operate on a type, one row for each type |
//! | `Document` | Documents of anything that has a row |
//! | `Attribute` | Properties and quantities that have no column |
//!
//! Structure, pipes, ducts, coverings and fasteners are no components:
//! [`CobieOptions::excluded`] lists them. The sheets `Impact`, `Coordinate`
//! and `Issue` are not written.
//!
//! **Nothing is made up.** What the model does not state is `n/a`, the null of
//! the format, also where the format wants a value. The check then names the
//! cell. Its rules are those of the `COBieRules.sch` of the format's own
//! checker, for a design and for a construction handover, without the pick
//! lists, which each contract sets for itself.
//!
//! Numbers are in the project's units, which `Facility` names. A number that
//! states another unit goes to `Attribute` with it.

#![cfg(feature = "cobie")]

mod check;
mod columns;
mod groups;
mod objects;
mod reader;
mod sets;

use std::fmt;

use ifc_model::{EntityId, Model};

use crate::sheet::{Sheet, SheetFormatError};

pub use check::{CobieFinding, CobiePhase, CobieProblem};

/// What an export takes in.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CobieOptions {
    /// Classes whose elements, and whose types, get no row, with their
    /// subtypes.
    pub excluded: Vec<String>,
    /// The `Category` of every attribute, such as `Requirement` or `As Built`:
    /// how far it can be relied on, which IFC does not say.
    pub attribute_category: Option<String>,
}

impl Default for CobieOptions {
    fn default() -> Self {
        Self {
            excluded: columns::EXCLUDED.map(str::to_owned).to_vec(),
            attribute_category: None,
        }
    }
}

/// One table of the workbook.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CobieSheet {
    /// `Contact`, `Facility`, ...
    pub name: &'static str,
    /// Its rows.
    pub table: Sheet,
}

/// The tables, and what is not in them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Cobie {
    /// Every sheet in the order of the format, also those without rows.
    pub sheets: Vec<CobieSheet>,
    /// What the model states and no sheet has.
    pub notes: Vec<CobieNote>,
}

impl Cobie {
    /// The table of a sheet.
    #[must_use]
    pub fn sheet(&self, name: &str) -> Option<&Sheet> {
        let sheet = self.sheets.iter().find(|sheet| sheet.name == name)?;
        Some(&sheet.table)
    }

    /// The workbook as XLSX, every cell text.
    ///
    /// # Errors
    ///
    /// [`SheetFormatError`], also in a build without `sheet-xlsx`.
    pub fn to_xlsx(&self) -> Result<Vec<u8>, SheetFormatError> {
        let sheets: Vec<(&str, &Sheet)> = self
            .sheets
            .iter()
            .map(|sheet| (sheet.name, &sheet.table))
            .collect();
        crate::sheet::write_workbook(&sheets)
    }
}

/// Something the model states and no sheet has.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct CobieNote {
    /// The entity that states it.
    pub entity: EntityId,
    /// Why it is left out.
    pub reason: CobieReason,
}

/// Why something is left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum CobieReason {
    /// A task that operates on no type of the `Type` sheet, as those of a
    /// construction schedule.
    TaskWithoutType,
    /// A document of an object without a row, or of none.
    DocumentWithoutRow,
    /// A member of a zone that is no space.
    ZoneMember,
    /// A table, a reference or a kind of property that is not known.
    PropertyForm,
    /// A classification with neither a code nor a name.
    EmptyClassification,
}

impl fmt::Display for CobieReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TaskWithoutType => "tasks that operate on no type of the Type sheet",
            Self::DocumentWithoutRow => "documents of objects without a row",
            Self::ZoneMember => "zone members that are no spaces",
            Self::PropertyForm => "properties that are tables or references",
            Self::EmptyClassification => "classifications with neither a code nor a name",
        })
    }
}

/// Why a model was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CobieError {
    /// The model declares no release this can read.
    Schema {
        /// What it declares.
        token: String,
    },
}

impl fmt::Display for CobieError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Schema { token } => write!(f, "unsupported schema {token:?}"),
        }
    }
}

impl std::error::Error for CobieError {}

/// `model` as COBie sheets. The [module](self) says what goes where.
///
/// # Errors
///
/// [`CobieError::Schema`] for any release but IFC2X3, IFC4 and IFC4X3.
pub fn export(model: &Model, options: &CobieOptions) -> Result<Cobie, CobieError> {
    let mut writer = objects::Writer::new(model, options)?;
    writer.contacts();
    writer.facilities();
    writer.floors();
    writer.spaces();
    writer.types();
    writer.components();
    writer.zones()?;
    writer.systems()?;
    writer.assemblies();
    writer.connections()?;
    writer.spares();
    writer.resources();
    writer.jobs();
    writer.documents();
    writer.attributes();
    Ok(writer.finish())
}
