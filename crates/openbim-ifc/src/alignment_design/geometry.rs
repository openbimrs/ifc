//! Segments as pieces of parent curves, the way `ifc-geometry` reads them.
//!
//! Every law below is the one of the layout's segment, stated through the terms
//! of the IFC4.3 curve: a term `A` of degree `n` stands for the coefficient
//! `sign(A) / |A|^(n + 1)`.

use std::f64::consts::TAU;

use super::layout::{Bend, PlanRow, ProfileRow, Slope};
use super::TransitionKind;

/// The curve a segment is cut from, metres.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Parent {
    Line,
    Circle {
        radius: f64,
    },
    /// The class of the spiral and its terms.
    Spiral(&'static str, Vec<(&'static str, f64)>),
    /// `x = u` and `y` by its coefficients, lowest first.
    Polynomial(Vec<f64>),
}

/// An `IfcCurveSegment`, metres.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Piece {
    pub(super) at: [f64; 2],
    /// Its direction there, a unit vector.
    pub(super) along: [f64; 2],
    /// `SegmentStart`.
    pub(super) start: f64,
    /// `SegmentLength`; below 0 for a circle that turns right.
    pub(super) length: f64,
    pub(super) parent: Parent,
}

/// The term that stands for `coefficient` of degree `n`; none for 0.
fn term(coefficient: f64, n: i32) -> Option<f64> {
    let size = coefficient.abs().powf(-1.0 / f64::from(n + 1));
    (coefficient != 0.0).then(|| size.copysign(coefficient))
}

fn spiral(class: &'static str, terms: &[(&'static str, Option<f64>)]) -> Parent {
    let stated = terms
        .iter()
        .filter_map(|(name, term)| Some((*name, (*term)?)));
    Parent::Spiral(class, stated.collect())
}

/// The pieces of a segment of the plan: two for a Helmert curve, else one.
pub(super) fn plan_pieces(row: &PlanRow) -> Vec<Piece> {
    let (sin, cos) = row.direction.sin_cos();
    let piece = |start, length, parent| Piece {
        at: row.start,
        along: [cos, sin],
        start,
        length,
        parent,
    };
    let [from, to] = row.curvature();
    let (length, change) = (row.length, to - from);
    let circle = |radius: f64| {
        let parent = Parent::Circle {
            radius: radius.abs(),
        };
        vec![piece(0.0, length.copysign(radius), parent)]
    };
    let kind = match row.bend {
        _ if length == 0.0 => return vec![piece(0.0, 0.0, Parent::Line)],
        Bend::Line => return vec![piece(0.0, length, Parent::Line)],
        Bend::Arc => return circle(row.radii[0]),
        Bend::Cubic => {
            let rise = to / (6.0 * length);
            let parent = Parent::Polynomial(vec![0.0, 0.0, 0.0, rise]);
            return vec![piece(0.0, length, parent)];
        }
        // It changes nothing.
        Bend::Transition(_) if change == 0.0 && from == 0.0 => {
            return vec![piece(0.0, length, Parent::Line)]
        }
        Bend::Transition(_) if change == 0.0 => return circle(row.radii[0]),
        Bend::Transition(kind) => kind,
    };
    let constant = ("ConstantTerm", term(from, 0));
    match kind {
        TransitionKind::Clothoid => {
            // A clothoid starts straight: enter it where it is bent enough.
            let rate = change / length;
            let constant = ("ClothoidConstant", term(rate, 1));
            let parent = spiral("IfcClothoid", &[constant]);
            vec![piece(from / rate, length, parent)]
        }
        TransitionKind::Bloss => {
            let terms = [
                ("CubicTerm", term(-2.0 * change / length.powi(3), 3)),
                ("QuadraticTerm", term(3.0 * change / length.powi(2), 2)),
                constant,
            ];
            let parent = spiral("IfcThirdOrderPolynomialSpiral", &terms);
            vec![piece(0.0, length, parent)]
        }
        TransitionKind::Cosine => {
            let terms = [
                ("CosineTerm", Some(-2.0 / change)),
                ("ConstantTerm", term(from + change / 2.0, 0)),
            ];
            vec![piece(0.0, length, spiral("IfcCosineSpiral", &terms))]
        }
        TransitionKind::Sine => {
            let terms = [
                ("SineTerm", Some(-TAU / change)),
                ("LinearTerm", term(change / length, 1)),
                constant,
            ];
            vec![piece(0.0, length, spiral("IfcSineSpiral", &terms))]
        }
        TransitionKind::Helmert => {
            let half = length / 2.0;
            let bend = 2.0 * change / (length * length);
            let class = "IfcSecondOrderPolynomialSpiral";
            let first = [("QuadraticTerm", term(bend, 2)), constant];
            let second = [
                ("QuadraticTerm", term(0.0 - bend, 2)),
                ("LinearTerm", term(2.0 * change / length, 1)),
                ("ConstantTerm", term(from + change / 2.0, 0)),
            ];
            let (sin, cos) = (row.direction + row.turn(half)).sin_cos();
            vec![
                piece(0.0, half, spiral(class, &first)),
                Piece {
                    at: row.point(half),
                    along: [cos, sin],
                    ..piece(0.0, half, spiral(class, &second))
                },
            ]
        }
    }
}

/// The piece of a segment of the profile, in the plane of distance and height.
pub(super) fn profile_piece(row: &ProfileRow) -> Piece {
    let [from, to] = row.grades;
    let slant = from.hypot(1.0);
    let (length, parent) = match row.slope {
        _ if row.length == 0.0 => (0.0, Parent::Line),
        Slope::Constant => (row.length * slant, Parent::Line),
        Slope::Parabola if to == from => (row.length * slant, Parent::Line),
        Slope::Parabola => {
            let bend = (to - from) / (2.0 * row.length);
            // The length of a parabola, by the grade along it.
            let part = |grade: f64| (grade * grade.hypot(1.0) + grade.asinh()) / 2.0;
            let length = (part(to) - part(from)) / (2.0 * bend);
            (length, Parent::Polynomial(vec![0.0, from, bend]))
        }
        Slope::Circle => {
            let start = from.atan();
            let end = (start.sin() + row.length / row.radius).asin();
            let run = (row.radius * (end - start)).abs();
            let radius = row.radius.abs();
            (run.copysign(row.radius), Parent::Circle { radius })
        }
    };
    Piece {
        at: row.start,
        along: [1.0 / slant, from / slant],
        start: 0.0,
        length,
        parent,
    }
}
