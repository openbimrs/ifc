//! Shapes from parameters (#482): [`wall`], [`slab`], [`door`], [`window`]
//! and [`railing`] give an element the representations its kind has in IFC.
//!
//! | Generator | From | Gives |
//! | --- | --- | --- |
//! | [`wall`] | two points, a height and a layer set | placement, `Axis`, `Body`, `IfcMaterialLayerSetUsage` along y |
//! | [`slab`] | an outline and a layer set or a thickness | `Body`, `IfcMaterialLayerSetUsage` along z |
//! | [`door`], [`window`] | the lining and panel properties of the type | `Body` |
//! | [`railing`] | a path, a height and the sizes of rail and posts | `Body` |
//!
//! Lengths in the drafts are metres, whatever the model's unit; the lengths
//! the model states are read in its own. Each generator is one checked
//! authoring batch: it does all of its work or refuses and changes nothing.
//! What the element had of the same representations goes, so running one again
//! regenerates the shape.
//!
//! # Doors and windows
//!
//! x runs across the width from 0, y through the wall from its outer side, z
//! up from the sill, as the documentation of `IfcDoorLiningProperties` and
//! `IfcWindowLiningProperties` draws them. Panels are closed. The offset from
//! lining to panel is taken as its figures show it:
//!
//! - `LiningToPanelOffsetX` runs from the edge of the opening to the panel. When
//!   not stated, the panel starts where the lining ends.
//! - `LiningToPanelOffsetY` runs, for a door, from the x axis to the near face
//!   of the panel, and for a window from the inner face of the lining to the
//!   inner face of the panel. When not stated, both faces are flush.
//!
//! IFC2X3 states neither. The thickness of a pane is stated by no release:
//! [`OpeningFillDraft::glass`] has it. A lining without a depth is as deep as
//! the wall, which [`OpeningFillDraft::wall_thickness`] has to say.
//!
//! ```no_run
//! use ifc::generate::{door, wall, OpeningFillDraft, WallDraft};
//! use ifc::EntityId;
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let mut model = ifc::Model::new();
//! // Wall #20 from (0, 0) to (5, 0), 2.7 m high, of the layers of #15.
//! let draft = WallDraft::new(EntityId(20), [0.0, 0.0], [5.0, 0.0], 2.7, EntityId(15));
//! wall(&mut model, &draft, ifc::fresh_seed()?)?;
//! // Door #30 as its type describes it.
//! door(&mut model, &OpeningFillDraft::new(EntityId(30)), ifc::fresh_seed()?)?;
//! # Ok(())
//! # }
//! ```

#![cfg(feature = "generate")]

mod fill;
mod planar;
mod railing;
mod shape;

use std::fmt;

use ifc_geometry::GeometryError;
use ifc_model::{EntityId, Model};

use crate::AuthoringError;

pub use fill::{door, window, OpeningFillDraft};
pub use planar::{slab, wall, SlabDraft, SlabThickness, WallDraft};
pub use railing::{railing, RailingDraft};

/// What a generator made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Generated {
    /// The `Body` representation.
    pub body: Option<EntityId>,
    /// The `Axis` representation of a wall.
    pub axis: Option<EntityId>,
    /// The `IfcMaterialLayerSetUsage` of a wall or a slab.
    pub usage: Option<EntityId>,
    /// The representations it replaced.
    pub replaced: Vec<EntityId>,
}

/// Why a generator refused. The model is unchanged.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum GenerateError {
    /// The header names no release this build bundles.
    Schema {
        /// The `FILE_SCHEMA` token, empty when there is none.
        token: String,
    },
    /// The project's length unit cannot be read.
    Units(GeometryError),
    /// The model has no representation context for a body.
    NoContext,
    /// The entity is of another class than the generator is for.
    NotA {
        /// The entity.
        entity: EntityId,
        /// The class.
        expected: &'static str,
    },
    /// A parameter the shape needs is not stated.
    Missing {
        /// Where it would be stated.
        entity: EntityId,
        /// The attribute, or the field of the draft.
        what: &'static str,
    },
    /// The parameters make no shape: a length that is not positive, parts that
    /// do not fit into the opening, panels that contradict the operation.
    Invalid {
        /// The entity.
        entity: EntityId,
        /// What is wrong.
        reason: &'static str,
    },
    /// The parameters do not say what the shape is.
    Unsupported {
        /// The entity.
        entity: EntityId,
        /// Why.
        reason: &'static str,
    },
    /// The model refused the shape.
    Authoring(AuthoringError),
}

impl fmt::Display for GenerateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Schema { token } => write!(f, "unsupported schema {token:?}"),
            Self::Units(error) => write!(f, "{error}"),
            Self::NoContext => write!(f, "the model has no representation context for a body"),
            Self::NotA { entity, expected } => write!(f, "#{} is no {expected}", entity.0),
            Self::Missing { entity, what } => write!(f, "#{}: {what} is not stated", entity.0),
            Self::Invalid { entity, reason } | Self::Unsupported { entity, reason } => {
                write!(f, "#{}: {reason}", entity.0)
            }
            Self::Authoring(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for GenerateError {}

impl From<AuthoringError> for GenerateError {
    fn from(error: AuthoringError) -> Self {
        Self::Authoring(error)
    }
}

/// The representation contexts a generator writes to by default: the `Body`
/// and `Axis` sub-contexts, else the first 3D context for both.
#[must_use]
pub fn default_contexts(model: &Model) -> Option<(EntityId, EntityId)> {
    let contexts = ifc_geometry::all_contexts(model);
    let named = |name: &str| {
        contexts
            .iter()
            .find(|context| {
                let own = context.identifier();
                context.is_sub_context() && own.is_some_and(|own| own.eq_ignore_ascii_case(name))
            })
            .map(|context| context.id())
    };
    let root = || {
        contexts
            .iter()
            .find(|context| {
                let kind = context.context_type();
                !context.is_sub_context()
                    && kind.is_none_or(|kind| !kind.eq_ignore_ascii_case("Plan"))
            })
            .map(|context| context.id())
    };
    let body = named("Body").or_else(root)?;
    Some((body, named("Axis").unwrap_or(body)))
}
