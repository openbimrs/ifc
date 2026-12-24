//! Recipes: changes to a whole model, each one checked step (#471).
//!
//! | Recipe | What it changes |
//! | --- | --- |
//! | [`regenerate_global_ids`] | every `GlobalId`, or only the unusable ones |
//! | [`move_model`] | where every product is, or only the numbers that say so |
//! | [`reset_context_origin`] | the `WorldCoordinateSystem` of the contexts |
//! | [`reset_absolute_coordinates`] | shapes with far-off coordinates: those go into the placements |
//! | [`extract`] | the elements: only those asked for stay |
//! | [`split_by_storey`] | nothing; it returns a model for each storey |
//! | [`migrate`] | the release, with everything that needs another form there |
//! | [`merge`] | the target: everything of the source joins it |
//!
//! Two more have their own modules: `AuthorOp::Purge` removes what nothing
//! uses and `convert_length_unit` changes the length unit.
//!
//! A recipe either does all of its work or refuses and leaves the model as it
//! was. It reports what it changed. Nothing here is a repair: which recipe a
//! model needs is the caller's decision.

#![cfg(feature = "recipe")]

mod absolute;
pub(crate) mod context_origin;
mod extract;
mod frames;
mod global_ids;
pub(crate) mod links;
mod merge;
mod migrate;
mod move_model;

use std::fmt;

use ifc_geometry::GeometryError;
use ifc_model::{Conflict, EntityId, Model};
use ifc_schema::{for_version, Schema, SchemaVersion};

use crate::{AuthoringError, GeoreferencingError, LengthUnitError};
use ifc_properties::UnitConversionError;

pub use absolute::{reset_absolute_coordinates, AbsoluteReason, AbsoluteReport};
pub use context_origin::{reset_context_origin, ContextOriginReport, KeepOnReset};
pub use extract::{
    elements, extract, split_by_storey, ExtractReport, Leftovers, StoreyModel, StoreySplit,
};
pub use global_ids::{regenerate_global_ids, GlobalIdChange, GlobalIdScope};
pub use merge::{merge, MergeReport};
pub use migrate::{migrate, MigrationFinding, MigrationLoss, MigrationReport};
pub use move_model::{move_model, ModelMove, MoveReport};

/// Why a recipe refused. The model is unchanged.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum RecipeError {
    /// The header names no release this build bundles.
    Schema {
        /// The `FILE_SCHEMA` token, empty when there is none.
        token: String,
    },
    /// A number asked for is not finite.
    NotFinite {
        /// Which one.
        what: &'static str,
    },
    /// The project's units, a placement or a context cannot be read.
    Geometry(GeometryError),
    /// The coordinate operation that would have to be kept cannot be read.
    Georeferencing(GeoreferencingError),
    /// The entity cannot be carried through this recipe.
    Unsupported {
        /// The entity.
        entity: EntityId,
        /// Why.
        reason: &'static str,
    },
    /// These products would not have ended up where the recipe says.
    NotMoved {
        /// The products, ascending.
        products: Vec<EntityId>,
    },
    /// The contexts state different origins, so there is no single one to
    /// carry into the placements.
    DifferentOrigins {
        /// The contexts, ascending.
        contexts: Vec<EntityId>,
    },
    /// A derived `GlobalId` is one the model already holds: the seed was used
    /// on this model before.
    SeedReused {
        /// The entity that holds it.
        holder: EntityId,
    },
    /// An entity cannot be removed or copied.
    Authoring(AuthoringError),
    /// The source's lengths cannot be converted to the target's unit.
    LengthUnit(LengthUnitError),
    /// A project unit cannot be read.
    Unit {
        /// The unit; `#0` when the project's assignment itself is at fault.
        unit: EntityId,
        /// Why.
        error: UnitConversionError,
    },
    /// Two models measure something in different units, so that a value
    /// without a unit of its own would change its meaning.
    DifferentUnits {
        /// The kind of unit, such as `AREAUNIT`.
        kind: String,
        /// The unit in the source.
        source: EntityId,
        /// The unit in the target.
        target: EntityId,
    },
    /// Two models state different places on the map for the same coordinates.
    DifferentMaps {
        /// The coordinate operation in the source.
        source: EntityId,
        /// The coordinate operation in the target.
        target: EntityId,
    },
    /// The model refused the write.
    Conflicts(Vec<Conflict>),
}

impl fmt::Display for RecipeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let list = |f: &mut fmt::Formatter<'_>, ids: &[EntityId]| {
            for (index, id) in ids.iter().take(10).enumerate() {
                write!(f, "{}#{}", if index == 0 { " " } else { ", " }, id.0)?;
            }
            if ids.len() > 10 {
                write!(f, " and {} more", ids.len() - 10)?;
            }
            Ok(())
        };
        match self {
            Self::Schema { token } => write!(f, "unsupported schema {token:?}"),
            Self::NotFinite { what } => write!(f, "the {what} is not a finite number"),
            Self::Geometry(error) => write!(f, "{error}"),
            Self::Georeferencing(error) => write!(f, "{error}"),
            Self::Unsupported { entity, reason } => write!(f, "#{}: {reason}", entity.0),
            Self::NotMoved { products } => {
                f.write_str("these products do not follow their placement:")?;
                list(f, products)
            }
            Self::DifferentOrigins { contexts } => {
                f.write_str("these contexts state different origins:")?;
                list(f, contexts)
            }
            Self::SeedReused { holder } => write!(
                f,
                "the seed was used on this model before: #{} holds a GlobalId it gives",
                holder.0
            ),
            Self::Authoring(error) => write!(f, "{error}"),
            Self::LengthUnit(error) => write!(f, "{error}"),
            Self::Unit { unit, error } => write!(f, "unit #{}: {error}", unit.0),
            Self::DifferentUnits {
                kind,
                source,
                target,
            } => write!(
                f,
                "the models have different units of kind {kind}: #{} and #{}",
                source.0, target.0
            ),
            Self::DifferentMaps { source, target } => write!(
                f,
                "the models state different places on the map, #{} and #{}; move the origin of one first",
                source.0, target.0
            ),
            Self::Conflicts(conflicts) => {
                write!(f, "the model refused {} change(s)", conflicts.len())
            }
        }
    }
}

impl std::error::Error for RecipeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Geometry(error) => Some(error),
            Self::Georeferencing(error) => Some(error),
            _ => None,
        }
    }
}

impl From<GeometryError> for RecipeError {
    fn from(error: GeometryError) -> Self {
        Self::Geometry(error)
    }
}

/// The table of the release the header declares.
pub(crate) fn declared(model: &Model) -> Result<&'static Schema, RecipeError> {
    let token = model.header().schema_token().unwrap_or_default();
    SchemaVersion::from_header_token(token)
        .and_then(|version| for_version(version).ok())
        .ok_or_else(|| RecipeError::Schema {
            token: token.to_owned(),
        })
}

/// The slot of `attribute` in `entity`, `None` when the release lacks it.
pub(crate) fn slot(schema: &Schema, entity: &str, attribute: &str) -> Option<usize> {
    schema
        .attribute_names(entity)
        .iter()
        .position(|name| name.eq_ignore_ascii_case(attribute))
}

/// Every entity of `class` and its subtypes, in file order.
pub(crate) fn all(model: &Model, schema: &Schema, class: &str) -> Vec<EntityId> {
    crate::ids_of_type_including_subtypes(model, schema, class)
}
