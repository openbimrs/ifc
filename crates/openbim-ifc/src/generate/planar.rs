//! Walls and slabs.

use ifc_model::{EntityId, Model};

use super::shape::{rectangle, Frame, Shaper, Solid};
use super::{GenerateError, Generated};
use crate::{AuthorOp, PlacementChildren, PlacementFrame};

/// A straight wall. Lengths in metres.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct WallDraft {
    /// The `IfcWall`.
    pub wall: EntityId,
    /// Where its axis starts, in the placement its own is relative to.
    pub from: [f64; 2],
    /// Where its axis ends.
    pub to: [f64; 2],
    /// The height of its foot in the same placement.
    pub elevation: f64,
    /// Its height.
    pub height: f64,
    /// The `IfcMaterialLayerSet`; the wall is as thick as its layers.
    pub layer_set: EntityId,
    /// How far to the left of the axis, seen along it, the layers start.
    pub offset: f64,
    /// Whether the layers follow each other to the left of the axis (y), or to
    /// its right.
    pub to_the_left: bool,
    /// The contexts of `Body` and `Axis`;
    /// [`default_contexts`](super::default_contexts) when `None`.
    pub contexts: Option<(EntityId, EntityId)>,
}

impl WallDraft {
    /// A wall between two points, on the ground of the placement it is
    /// relative to, its layers to the left of its axis.
    #[must_use]
    pub const fn new(
        wall: EntityId,
        from: [f64; 2],
        to: [f64; 2],
        height: f64,
        layer_set: EntityId,
    ) -> Self {
        Self {
            wall,
            from,
            to,
            elevation: 0.0,
            height,
            layer_set,
            offset: 0.0,
            to_the_left: true,
            contexts: None,
        }
    }

    /// Set the axis in the middle of layers that are `thickness` metres.
    #[must_use]
    pub fn centred(mut self, thickness: f64) -> Self {
        self.offset = if self.to_the_left {
            thickness / -2.0
        } else {
            thickness / 2.0
        };
        self
    }
}

/// Give a wall its placement, `Axis`, `Body` and layer set usage.
///
/// The wall is placed at the start of its axis with x along it. What is placed
/// relative to it, as its openings are, moves along. `seed` names the batch;
/// see [`apply_authoring`](crate::apply_authoring).
///
/// # Errors
///
/// [`GenerateError`]; the model is then unchanged.
pub fn wall(model: &mut Model, draft: &WallDraft, seed: u128) -> Result<Generated, GenerateError> {
    let mut shaper = Shaper::new(model, draft.wall, &["IfcWall"], draft.contexts)?;
    let [dx, dy] = [draft.to[0] - draft.from[0], draft.to[1] - draft.from[1]];
    let run = dx.hypot(dy);
    let length = shaper.length(run, "its axis has no length")?;
    let height = shaper.length(draft.height, "its height is not positive")?;
    if !(draft.elevation.is_finite() && draft.offset.is_finite()) {
        return shaper.invalid("its elevation or offset is not finite");
    }
    let thickness = shaper.thickness(draft.layer_set)?;
    let offset = draft.offset * shaper.metre;
    let far = if draft.to_the_left {
        offset + thickness
    } else {
        offset - thickness
    };
    let metre = shaper.metre;
    let (x, y) = (dx / run, dy / run);
    let at = [draft.from[0], draft.from[1], draft.elevation].map(|value| value * metre);
    shaper.push(AuthorOp::PlaceProduct {
        product: draft.wall,
        matrix: [
            [x, 0.0 - y, 0.0, at[0]],
            [y, x, 0.0, at[1]],
            [0.0, 0.0, 1.0, at[2]],
            [0.0, 0.0, 0.0, 1.0],
        ],
        frame: PlacementFrame::Parent,
        children: PlacementChildren::Follow,
    });
    shaper.axis([0.0, 0.0], [length, 0.0]);
    shaper.body(&[Solid::Prism {
        outline: rectangle([0.0, length], [offset.min(far), offset.max(far)]),
        holes: Vec::new(),
        frame: Frame::Flat(0.0),
        depth: height,
    }]);
    shaper.use_layers(draft.layer_set, "AXIS2", draft.to_the_left, offset);
    shaper.finish().apply(model, seed)
}

/// How thick a slab is.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum SlabThickness {
    /// As thick as the layers of this `IfcMaterialLayerSet`, of which the slab
    /// gets a usage.
    Layers(EntityId),
    /// This many metres. The material of the slab is left alone.
    Metres(f64),
}

/// A slab of one thickness. Lengths in metres.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct SlabDraft {
    /// The `IfcSlab`.
    pub slab: EntityId,
    /// Its outline in its own placement, not closed.
    pub outline: Vec<[f64; 2]>,
    /// The outlines of holes in it.
    pub holes: Vec<Vec<[f64; 2]>>,
    /// An `IfcProfileDef` of the model, instead of an outline.
    pub profile: Option<EntityId>,
    /// Its thickness.
    pub thickness: SlabThickness,
    /// The height the layers start at, in its own placement.
    pub offset: f64,
    /// Whether the layers follow each other upwards from there, or down.
    pub upwards: bool,
    /// The contexts of `Body` and `Axis`;
    /// [`default_contexts`](super::default_contexts) when `None`.
    pub contexts: Option<(EntityId, EntityId)>,
}

impl SlabDraft {
    /// A slab that lies on its placement.
    #[must_use]
    pub const fn new(slab: EntityId, outline: Vec<[f64; 2]>, thickness: SlabThickness) -> Self {
        Self {
            slab,
            outline,
            holes: Vec::new(),
            profile: None,
            thickness,
            offset: 0.0,
            upwards: true,
            contexts: None,
        }
    }
}

/// Give a slab its `Body` and, with a layer set, its usage. The placement is
/// left alone.
///
/// # Errors
///
/// [`GenerateError`]; the model is then unchanged.
pub fn slab(model: &mut Model, draft: &SlabDraft, seed: u128) -> Result<Generated, GenerateError> {
    let mut shaper = Shaper::new(model, draft.slab, &["IfcSlab"], draft.contexts)?;
    let thickness = match draft.thickness {
        SlabThickness::Layers(layer_set) => shaper.thickness(layer_set)?,
        SlabThickness::Metres(metres) => shaper.length(metres, "its thickness is not positive")?,
    };
    if !draft.offset.is_finite() {
        return shaper.invalid("its offset is not finite");
    }
    let offset = draft.offset * shaper.metre;
    let foot = if draft.upwards {
        offset
    } else {
        offset - thickness
    };
    let frame = Frame::Flat(foot);
    let depth = thickness;
    let solid = match draft.profile {
        Some(profile) if !shaper.is_a(profile, "IfcProfileDef") => {
            return Err(GenerateError::NotA {
                entity: profile,
                expected: "IfcProfileDef",
            });
        }
        Some(profile) => Solid::Profile {
            profile,
            frame,
            depth,
        },
        None => {
            let metre = shaper.metre;
            let scaled = |outline: &Vec<[f64; 2]>| -> Vec<[f64; 2]> {
                outline.iter().map(|p| p.map(|v| v * metre)).collect()
            };
            let outlines = std::iter::once(&draft.outline).chain(&draft.holes);
            for outline in outlines {
                if outline.len() < 3 || !area(outline).is_finite() || area(outline) == 0.0 {
                    return shaper.invalid("an outline encloses nothing");
                }
            }
            Solid::Prism {
                outline: scaled(&draft.outline),
                holes: draft.holes.iter().map(scaled).collect(),
                frame,
                depth,
            }
        }
    };
    shaper.body(&[solid]);
    if let SlabThickness::Layers(layer_set) = draft.thickness {
        shaper.use_layers(layer_set, "AXIS3", draft.upwards, offset);
    }
    shaper.finish().apply(model, seed)
}

/// Twice the signed area.
fn area(outline: &[[f64; 2]]) -> f64 {
    let next = outline.iter().cycle().skip(1);
    let cross = outline
        .iter()
        .zip(next)
        .map(|(a, b)| a[0] * b[1] - b[0] * a[1]);
    cross.sum()
}
