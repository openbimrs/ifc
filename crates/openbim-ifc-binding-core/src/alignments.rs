//! Alignments of roads and railways (feature `alignments`, #491): their
//! horizontal, vertical and cant layouts and their stationing.
//!
//! The facade's `alignment` readers. Only IFC4X3 states layouts, so another
//! release is refused with `unsupported-schema`. Lengths are in metres and
//! directions in radians, whatever units the file uses; gradients are ratios.
//! The parameters are the design's, as stated: no curve is computed.
//!
//! The readers are strict: the first alignment that contradicts itself refuses
//! the call and is named.

use crate::{BindingError, IfcModel};

/// An `IfcAlignment`.
#[derive(Debug, Clone, PartialEq)]
pub struct Alignment {
    /// Its entity id.
    pub id: u64,
    /// `GlobalId`.
    pub global_id: Option<String>,
    /// `Name`.
    pub name: Option<String>,
    /// The alignment it is a part of (`IfcRelAggregates`).
    pub parent: Option<u64>,
    /// Alignments that are part of it, such as one per track.
    pub children: Vec<u64>,
    /// The `IfcAlignmentHorizontal` that governs it: its own, or for a child
    /// without one its parent's.
    pub horizontal_layout: Option<u64>,
    /// The segments of its own horizontal layout, in order; the last has no
    /// length.
    pub horizontal: Vec<HorizontalSegment>,
    /// The segments of its vertical layout.
    pub vertical: Vec<VerticalSegment>,
    /// The segments of its cant layout.
    pub cant: Vec<CantSegment>,
    /// `RailHeadDistance` of the cant layout, metres.
    pub rail_head_distance: Option<f64>,
    /// Its stationing: where which station applies, ascending.
    pub stations: Vec<AlignmentStation>,
    /// Products it positions (`IfcRelPositions`), referents included.
    pub positioned: Vec<u64>,
}

/// An `IfcAlignmentHorizontalSegment`.
#[derive(Debug, Clone, PartialEq)]
pub struct HorizontalSegment {
    /// Its entity id.
    pub id: u64,
    /// `PredefinedType`, such as `LINE`, `CIRCULARARC` or `CLOTHOID`.
    pub predefined_type: String,
    /// `StartPoint`: x and y, metres.
    pub start_point: Vec<f64>,
    /// `StartDirection`, radians from the x axis.
    pub start_direction: f64,
    /// `StartRadiusOfCurvature`, metres; 0 is straight, positive turns left.
    pub start_radius: f64,
    /// `EndRadiusOfCurvature`.
    pub end_radius: f64,
    /// `SegmentLength`, metres.
    pub length: f64,
    /// `GravityCenterLineHeight` of a Viennese bend, metres.
    pub gravity_center_line_height: Option<f64>,
}

/// An `IfcAlignmentVerticalSegment`.
#[derive(Debug, Clone, PartialEq)]
pub struct VerticalSegment {
    /// Its entity id.
    pub id: u64,
    /// `PredefinedType`, such as `CONSTANTGRADIENT` or `PARABOLICARC`.
    pub predefined_type: String,
    /// `StartDistAlong`, metres along the horizontal layout.
    pub start_distance: f64,
    /// `HorizontalLength`, metres.
    pub length: f64,
    /// `StartHeight`, metres.
    pub start_height: f64,
    /// `StartGradient`: 0.02 rises 2 %.
    pub start_gradient: f64,
    /// `EndGradient`.
    pub end_gradient: f64,
    /// `RadiusOfCurvature` of an arc, metres.
    pub radius_of_curvature: Option<f64>,
}

/// An `IfcAlignmentCantSegment`.
#[derive(Debug, Clone, PartialEq)]
pub struct CantSegment {
    /// Its entity id.
    pub id: u64,
    /// `PredefinedType`, such as `CONSTANTCANT` or `LINEARTRANSITION`.
    pub predefined_type: String,
    /// `StartDistAlong`, metres along the horizontal layout.
    pub start_distance: f64,
    /// `HorizontalLength`, metres.
    pub length: f64,
    /// `StartCantLeft`, metres.
    pub start_cant_left: f64,
    /// `EndCantLeft`; unset when the cant stays.
    pub end_cant_left: Option<f64>,
    /// `StartCantRight`, metres.
    pub start_cant_right: f64,
    /// `EndCantRight`; unset when the cant stays.
    pub end_cant_right: Option<f64>,
}

/// An `IfcReferent` with a `Pset_Stationing`.
#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentStation {
    /// The `IfcReferent`.
    pub referent: u64,
    /// Where it is, metres along the alignment.
    pub distance: f64,
    /// `Station`: what is counted from here on, metres.
    pub station: f64,
    /// `IncomingStation`: what was counted up to here, at a station equation.
    pub incoming_station: Option<f64>,
    /// `HasIncreasingStation`; true when it is not stated.
    pub is_increasing: bool,
}

impl IfcModel {
    /// Every alignment, in file order, with its layouts and stationing.
    ///
    /// Refused with `unsupported-schema` for a release other than IFC4X3,
    /// `invalid-model` for an alignment that contradicts itself or a project
    /// without a length unit, `missing-reference` for a record that names an
    /// entity the file lacks, and without the `alignments` feature
    /// `feature-disabled`.
    pub fn alignments(&self) -> Result<Vec<Alignment>, BindingError> {
        #[cfg(feature = "alignments")]
        {
            read::alignments(self)
        }
        #[cfg(not(feature = "alignments"))]
        {
            Err(BindingError::FeatureDisabled("alignments"))
        }
    }
}

#[cfg(feature = "alignments")]
mod read;
mod records;
