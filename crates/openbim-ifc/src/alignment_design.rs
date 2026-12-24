//! Alignments designed by points of intersection (#490).
//!
//! An engineer states where the straights would meet and how each corner is
//! rounded. [`create_alignment`] works out the segments, writes them as the
//! layouts of an `IfcAlignment`, and derives its geometry from them:
//!
//! | Written | As |
//! | --- | --- |
//! | Layouts | `IfcAlignmentHorizontal` and `IfcAlignmentVertical`, nested in this order, each with its segments and the zero-length one IFC4.3 ends a layout with |
//! | Plan | `IfcCompositeCurve`: `Axis` of an alignment without a profile, else `FootPrint` |
//! | Plan and profile | `IfcGradientCurve`: `Axis` |
//! | Each segment | `Axis` with its `IfcCurveSegment`s |
//!
//! [`read_design`] gives the points of an alignment that has only layouts of
//! this kind, [`update_alignment`] writes changed ones back, and
//! [`represent_alignment`] derives the geometry of any layouts, whoever wrote
//! them. The curves keep their entities, so what is placed along the
//! alignment stays on it.
//!
//! Lengths are metres and angles radians, whatever the model's units.
//!
//! ```no_run
//! use ifc::alignment_design::{
//!     create_alignment, AlignmentDesign, HorizontalPoint, Transition, TransitionKind,
//!     VerticalCurve, VerticalPoint,
//! };
//!
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! # let mut model = ifc::Model::new();
//! let clothoid = Transition::new(60.0, TransitionKind::Clothoid);
//! let mut design = AlignmentDesign::new(vec![
//!     HorizontalPoint::end([0.0, 0.0]),
//!     HorizontalPoint::arc([400.0, 0.0], 200.0).with_transitions(clothoid),
//!     HorizontalPoint::end([700.0, 300.0]),
//! ]);
//! let length = design.plan_length()?;
//! design.vertical = vec![
//!     VerticalPoint::new(0.0, 100.0),
//!     VerticalPoint::new(300.0, 106.0).rounded(VerticalCurve::Parabola(80.0)),
//!     VerticalPoint::new(length, 101.0),
//! ];
//! let made = create_alignment(&mut model, "A1", &design, ifc::fresh_seed()?)?;
//! # Ok(())
//! # }
//! ```
//!
//! # What is not derived
//!
//! The geometry of cant: IFC4.3 states no rule that takes a cant segment to a
//! segment of an `IfcSegmentedReferenceCurve` (#311), and readers differ. A
//! cant layout is left as it is and named in [`AlignmentMade::without_cant`].
//! Neither are a `VIENNESEBEND`, which depends on the cant, a vertical
//! `CLOTHOID`, which does not state its curvature, or a `CUBIC` that starts
//! curved, for which IFC4.3 has no formula: these are refused.

#![cfg(feature = "alignment-design")]

mod geometry;
mod layout;
mod plan;
mod profile;
mod read;
mod write;

use std::fmt;

use ifc_alignment::{AlignmentError, AlignmentView};
use ifc_geometry::GeometryError;
use ifc_model::{EntityId, Model};

use crate::AuthoringError;

pub use read::read_design;

/// An alignment by its points of intersection.
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct AlignmentDesign {
    /// The plan: its start, its corners and its end.
    pub horizontal: Vec<HorizontalPoint>,
    /// The profile: its start, its grade changes and its end; empty for an
    /// alignment without one. It runs from 0 to [`plan_length`].
    ///
    /// [`plan_length`]: Self::plan_length
    pub vertical: Vec<VerticalPoint>,
}

impl AlignmentDesign {
    /// A plan without a profile.
    #[must_use]
    pub const fn new(horizontal: Vec<HorizontalPoint>) -> Self {
        Self {
            horizontal,
            vertical: Vec::new(),
        }
    }

    /// The length of the plan along its curves, metres. A profile ends there.
    ///
    /// # Errors
    ///
    /// [`AlignmentDesignError::Horizontal`] for points that make no plan.
    pub fn plan_length(&self) -> Result<f64, AlignmentDesignError> {
        let rows = plan::rows(&self.horizontal)?;
        Ok(rows.iter().map(|row| row.length).sum())
    }
}

/// A point of the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct HorizontalPoint {
    /// East and north, metres.
    pub position: [f64; 2],
    /// The radius of the arc, metres. Zero for the first and the last point.
    pub radius: f64,
    /// The transition before the arc.
    pub entry: Option<Transition>,
    /// The transition after the arc.
    pub exit: Option<Transition>,
}

impl HorizontalPoint {
    /// The start or the end.
    #[must_use]
    pub const fn end(position: [f64; 2]) -> Self {
        Self::arc(position, 0.0)
    }

    /// A corner rounded by an arc.
    #[must_use]
    pub const fn arc(position: [f64; 2], radius: f64) -> Self {
        Self {
            position,
            radius,
            entry: None,
            exit: None,
        }
    }

    /// Put the same transition before and after the arc.
    #[must_use]
    pub const fn with_transitions(mut self, transition: Transition) -> Self {
        self.entry = Some(transition);
        self.exit = Some(transition);
        self
    }
}

/// A transition between a straight and an arc.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Transition {
    /// Its length along the curve, metres.
    pub length: f64,
    /// How its curvature grows.
    pub kind: TransitionKind,
}

impl Transition {
    /// A transition of this length.
    #[must_use]
    pub const fn new(length: f64, kind: TransitionKind) -> Self {
        Self { length, kind }
    }
}

/// How the curvature of a transition grows along it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TransitionKind {
    /// `CLOTHOID`: evenly.
    Clothoid,
    /// `BLOSSCURVE`: by a cubic without a jump in its rate.
    Bloss,
    /// `COSINECURVE`: by half a cosine wave.
    Cosine,
    /// `SINECURVE`: evenly, less a full sine wave.
    Sine,
    /// `HELMERTCURVE`: by two quadratic halves.
    Helmert,
}

/// A point of the profile.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct VerticalPoint {
    /// The distance along the plan, metres.
    pub distance: f64,
    /// The height, metres.
    pub height: f64,
    /// How the change of grade is rounded.
    pub curve: VerticalCurve,
}

impl VerticalPoint {
    /// The start, the end or a sharp change of grade.
    #[must_use]
    pub const fn new(distance: f64, height: f64) -> Self {
        Self {
            distance,
            height,
            curve: VerticalCurve::None,
        }
    }

    /// Round the change of grade.
    #[must_use]
    pub const fn rounded(mut self, curve: VerticalCurve) -> Self {
        self.curve = curve;
        self
    }
}

/// How a change of grade is rounded.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum VerticalCurve {
    /// Not at all.
    None,
    /// By a parabola this long, metres of distance along the plan, half of it
    /// on either side of the point.
    Parabola(f64),
    /// By a circle of this radius, metres.
    Circle(f64),
}

/// What was written.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AlignmentMade {
    /// The `IfcAlignment`.
    pub alignment: EntityId,
    /// The `IfcCompositeCurve` of its plan.
    pub plan: EntityId,
    /// The `IfcGradientCurve` of its plan and profile.
    pub gradient: Option<EntityId>,
    /// A cant layout, whose geometry is not derived.
    pub without_cant: Option<EntityId>,
}

/// Why an alignment was refused. The model is unchanged.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum AlignmentDesignError {
    /// The model does not declare IFC4X3.
    Schema {
        /// The `FILE_SCHEMA` token, empty when there is none.
        token: String,
    },
    /// The project's units cannot be read.
    Units(GeometryError),
    /// The model has no project, no unit for angles, or no representation context for an
    /// axis.
    Missing {
        /// What it lacks.
        what: &'static str,
    },
    /// A point of the plan makes none.
    Horizontal {
        /// Its index, from 0.
        point: usize,
        /// Why.
        reason: &'static str,
    },
    /// A point of the profile makes none.
    Vertical {
        /// Its index, from 0.
        point: usize,
        /// Why.
        reason: &'static str,
    },
    /// The profile does not end where the plan does.
    ProfileLength {
        /// The length of the plan, metres.
        plan: f64,
        /// The distance of the last point of the profile, metres.
        profile: f64,
    },
    /// An existing layout cannot be read.
    Layout(AlignmentError),
    /// A layout, or a segment of one, has no counterpart here.
    Unsupported {
        /// The entity.
        entity: EntityId,
        /// Why.
        reason: &'static str,
    },
    /// The model refused the entities.
    Authoring(AuthoringError),
}

impl fmt::Display for AlignmentDesignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Schema { token } => write!(f, "alignments need IFC4X3, not {token:?}"),
            Self::Units(error) => write!(f, "{error}"),
            Self::Missing { what } => write!(f, "the model has no {what}"),
            Self::Horizontal { point, reason } => write!(f, "plan, point {point}: {reason}"),
            Self::Vertical { point, reason } => write!(f, "profile, point {point}: {reason}"),
            Self::ProfileLength { plan, profile } => write!(
                f,
                "the profile ends at {profile} m and the plan is {plan} m long"
            ),
            Self::Layout(error) => write!(f, "{error}"),
            Self::Unsupported { entity, reason } => write!(f, "#{}: {reason}", entity.0),
            Self::Authoring(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for AlignmentDesignError {}

impl From<AlignmentError> for AlignmentDesignError {
    fn from(error: AlignmentError) -> Self {
        Self::Layout(error)
    }
}

impl From<AuthoringError> for AlignmentDesignError {
    fn from(error: AuthoringError) -> Self {
        Self::Authoring(error)
    }
}

/// Write a new alignment, aggregated to the project.
///
/// `seed` names the batch; see [`apply_authoring`](crate::apply_authoring).
///
/// # Errors
///
/// [`AlignmentDesignError`]; the model is then unchanged.
pub fn create_alignment(
    model: &mut Model,
    name: &str,
    design: &AlignmentDesign,
    seed: u128,
) -> Result<AlignmentMade, AlignmentDesignError> {
    let layouts = layout::Layouts::of(design)?;
    let mut writer = write::Writer::new(model)?;
    let alignment = writer.alignment(name)?;
    let segments = writer.layouts(alignment, None, &layouts);
    let made = writer.geometry(alignment, None, &layouts, &segments)?;
    let batch = writer.finish(made);
    batch.apply(model, seed)
}

/// Give an alignment other points.
///
/// The alignment, its layouts and its curves keep their entities. Its segments
/// are replaced.
///
/// # Errors
///
/// [`AlignmentDesignError`]; the model is then unchanged. Among them
/// [`AlignmentDesignError::Unsupported`] for an alignment with a cant layout,
/// whose distances would no longer be right, or with several of a kind.
pub fn update_alignment(
    model: &mut Model,
    alignment: EntityId,
    design: &AlignmentDesign,
    seed: u128,
) -> Result<AlignmentMade, AlignmentDesignError> {
    let layouts = layout::Layouts::of(design)?;
    let mut writer = write::Writer::new(model)?;
    let existing = read::Existing::of(writer.model, alignment)?;
    if let Some(entity) = existing.cant {
        return Err(AlignmentDesignError::Unsupported {
            entity,
            reason: "its distances would no longer fit the plan; remove the cant layout first",
        });
    }
    let segments = writer.layouts(alignment, Some(&existing), &layouts);
    let made = writer.geometry(alignment, Some(&existing), &layouts, &segments)?;
    writer.discard(&existing);
    let batch = writer.finish(made);
    batch.apply(model, seed)
}

/// Derive the geometry of an alignment from its layouts, replacing what it
/// has.
///
/// # Errors
///
/// [`AlignmentDesignError`]; the model is then unchanged.
pub fn represent_alignment(
    model: &mut Model,
    alignment: EntityId,
    seed: u128,
) -> Result<AlignmentMade, AlignmentDesignError> {
    let mut writer = write::Writer::new(model)?;
    let existing = read::Existing::of(writer.model, alignment)?;
    let layouts = existing.layouts(writer.model, writer.units)?;
    let segments = existing.segments();
    let made = writer.geometry(alignment, Some(&existing), &layouts, &segments)?;
    let batch = writer.finish(made);
    batch.apply(model, seed)
}

/// The view of a model that declares IFC4X3.
fn view(model: &Model) -> Result<AlignmentView<'_>, AlignmentDesignError> {
    AlignmentView::for_model(model).map_err(|_| AlignmentDesignError::Schema {
        token: model.header().schema_token().unwrap_or_default().to_owned(),
    })
}
