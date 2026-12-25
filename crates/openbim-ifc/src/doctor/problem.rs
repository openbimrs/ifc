//! What a doctor says.

use std::fmt;

use ifc_model::EntityId;

use super::Fix;

/// One problem and what can be done about it.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Diagnosis {
    /// What is wrong, with what was measured.
    pub problem: Problem,
    /// The entities of the examined model it rests on.
    pub entities: Vec<EntityId>,
    /// The fixes that fit, the likelier first; none when no recipe helps.
    pub fixes: Vec<Fix>,
    /// Whether the measurements leave only the first fix. Otherwise a person
    /// has to choose, or to check the numbers.
    pub certain: bool,
}

/// What is wrong. Lengths are in metres, angles in degrees.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Problem {
    /// The contexts state another origin than the reference's.
    ContextOrigin {
        /// The origin stated here.
        stated: [f64; 3],
        /// The origin the reference states.
        reference: [f64; 3],
        /// The share of the smaller model that lies within the other when the
        /// stated origins are ignored, 0 to 1.
        overlap_by_numbers: f64,
        /// The same with the stated origins applied.
        overlap_as_stated: f64,
    },
    /// The stated frames agree, and the objects lie apart from the
    /// reference's.
    ObjectsApart {
        /// From the middle of these objects to the middle of the reference's.
        offset: [f64; 3],
        /// The clear distance between them on the ground.
        gap: f64,
    },
    /// The model lies on the reference once it is turned.
    Turned {
        /// The turn that brings it there, counter-clockwise from above.
        degrees: f64,
    },
    /// The models are measured from different origins, and their map
    /// conversions say so correctly: put together by numbers they lie apart.
    LocalOrigins {
        /// Where the reference's origin is, as this model measures.
        reference_origin: [f64; 3],
    },
    /// The sites state places too far apart for one project.
    SitePlace {
        /// Latitude and longitude stated here.
        stated: [f64; 2],
        /// Latitude and longitude of the reference.
        reference: [f64; 2],
        /// The distance between them.
        distance: f64,
    },
    /// The model is larger or smaller than the reference by about the factor
    /// between two length units.
    LengthUnit {
        /// How many times larger it is.
        ratio: f64,
        /// The factor between units that comes close.
        factor: f64,
    },
    /// The storeys have the reference's spacing at another height.
    StoreysShifted {
        /// How much higher they are.
        by: f64,
    },
    /// The objects lie so far from the origin that single-precision viewers
    /// show them distorted.
    FarFromOrigin {
        /// The middle of the objects.
        centre: [f64; 3],
        /// Its distance from the origin.
        distance: f64,
    },
    /// A few objects lie far from all the others.
    Outliers {
        /// The distance of the farthest from the middle of the others.
        distance: f64,
    },
}

impl Problem {
    /// A stable name.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::ContextOrigin { .. } => "context-origin",
            Self::ObjectsApart { .. } => "objects-apart",
            Self::Turned { .. } => "turned",
            Self::LocalOrigins { .. } => "local-origins",
            Self::SitePlace { .. } => "site-place",
            Self::LengthUnit { .. } => "length-unit",
            Self::StoreysShifted { .. } => "storeys-shifted",
            Self::FarFromOrigin { .. } => "far-from-origin",
            Self::Outliers { .. } => "outliers",
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let point = |p: &[f64; 3]| format!("{:.3}, {:.3}, {:.3}", p[0], p[1], p[2]);
        match self {
            Self::ContextOrigin {
                stated,
                reference,
                overlap_by_numbers,
                overlap_as_stated,
            } => write!(
                f,
                "the context states its origin at {}, the reference at {}; the objects overlap by \
                 {:.0} % when that is ignored and by {:.0} % when it is applied",
                point(stated),
                point(reference),
                overlap_by_numbers * 100.0,
                overlap_as_stated * 100.0
            ),
            Self::ObjectsApart { offset, gap } => write!(
                f,
                "the objects lie {gap:.1} m from the reference's; from middle to middle it is {}",
                point(offset)
            ),
            Self::Turned { degrees } => write!(
                f,
                "the objects lie on the reference's once turned by {degrees:.3} degrees"
            ),
            Self::LocalOrigins { reference_origin } => write!(
                f,
                "the map conversions agree, but the models are measured from different origins: \
                 the reference's is at {} here",
                point(reference_origin)
            ),
            Self::SitePlace {
                stated,
                reference,
                distance,
            } => write!(
                f,
                "the site is stated at {:.5}, {:.5}, which is {:.1} km from the reference's {:.5}, {:.5}",
                stated[0],
                stated[1],
                distance / 1000.0,
                reference[0],
                reference[1]
            ),
            Self::LengthUnit { ratio, factor } => write!(
                f,
                "the model is {ratio:.4} times the size of the reference, close to the factor \
                 {factor} between two length units"
            ),
            Self::StoreysShifted { by } => write!(
                f,
                "the storeys have the reference's spacing, {:.3} m {}",
                by.abs(),
                if *by > 0.0 { "higher" } else { "lower" }
            ),
            Self::FarFromOrigin { centre, distance } => write!(
                f,
                "the objects lie {:.1} km from the origin, around {}",
                distance / 1000.0,
                point(centre)
            ),
            Self::Outliers { distance } => write!(
                f,
                "a few objects lie apart from all others, up to {:.1} km away",
                distance / 1000.0
            ),
        }
    }
}
