//! Segments as numbers: what the points come to, and what a file states.

use super::{plan, profile, AlignmentDesign, AlignmentDesignError, TransitionKind};

/// How a segment of the plan bends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bend {
    Line,
    Arc,
    Transition(TransitionKind),
    Cubic,
}

impl Bend {
    pub(super) const fn token(self) -> &'static str {
        match self {
            Self::Line => "LINE",
            Self::Arc => "CIRCULARARC",
            Self::Cubic => "CUBIC",
            Self::Transition(kind) => match kind {
                TransitionKind::Clothoid => "CLOTHOID",
                TransitionKind::Bloss => "BLOSSCURVE",
                TransitionKind::Cosine => "COSINECURVE",
                TransitionKind::Sine => "SINECURVE",
                TransitionKind::Helmert => "HELMERTCURVE",
            },
        }
    }

    pub(super) fn from_token(token: &str) -> Option<Self> {
        let transitions = [
            TransitionKind::Clothoid,
            TransitionKind::Bloss,
            TransitionKind::Cosine,
            TransitionKind::Sine,
            TransitionKind::Helmert,
        ];
        let all = [Self::Line, Self::Arc, Self::Cubic]
            .into_iter()
            .chain(transitions.into_iter().map(Self::Transition));
        all.into_iter().find(|bend| bend.token() == token)
    }
}

/// A segment of the plan, metres and radians. Radii are positive to the left
/// and 0 for a straight, as IFC states them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PlanRow {
    pub(super) bend: Bend,
    pub(super) start: [f64; 2],
    pub(super) direction: f64,
    /// At its start and end.
    pub(super) radii: [f64; 2],
    pub(super) length: f64,
}

/// How a segment of the profile bends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Slope {
    Constant,
    Parabola,
    Circle,
}

impl Slope {
    pub(super) const fn token(self) -> &'static str {
        match self {
            Self::Constant => "CONSTANTGRADIENT",
            Self::Parabola => "PARABOLICARC",
            Self::Circle => "CIRCULARARC",
        }
    }
}

/// A segment of the profile, metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ProfileRow {
    pub(super) slope: Slope,
    pub(super) start: [f64; 2],
    pub(super) grades: [f64; 2],
    /// Positive for a sag; 0 for a constant grade.
    pub(super) radius: f64,
    /// Along the plan.
    pub(super) length: f64,
}

/// Both, each with the zero-length segment that ends it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Layouts {
    pub(super) plan: Vec<PlanRow>,
    /// Empty without a profile.
    pub(super) profile: Vec<ProfileRow>,
}

impl Layouts {
    pub(super) fn of(design: &AlignmentDesign) -> Result<Self, AlignmentDesignError> {
        let plan = plan::rows(&design.horizontal)?;
        let length = plan.iter().map(|row| row.length).sum();
        let profile = profile::rows(&design.vertical, length)?;
        Ok(Self { plan, profile })
    }
}
