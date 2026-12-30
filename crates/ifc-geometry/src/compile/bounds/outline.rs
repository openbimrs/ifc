//! How far a profile's outer boundary reaches in a direction.
//!
//! A boundary of lines and arcs is held as the points and arcs its convex
//! hull is made of. An affine map sends an elliptic arc to an elliptic arc,
//! and the furthest point of one has a closed form, so the reach is exact in
//! every direction and under every placement.

use std::f64::consts::TAU;

use axiolid_core::{Interval, Point2, Scalar, Transform2, Vec2};
use axiolid_curve::Curve2;
use axiolid_profile::{Contour, Profile};

/// Corners and arcs whose convex hull is the hull of a profile.
pub(super) struct Outline {
    points: Vec<Point2>,
    arcs: Vec<Arc>,
}

/// The points `centre + u cos t + v sin t` for `t` in `domain`.
struct Arc {
    centre: Point2,
    u: Vec2,
    v: Vec2,
    domain: Interval,
}

impl Outline {
    /// The outer boundary of `profile`; holes never extend a bound.
    ///
    /// `None` for a boundary with a curve other than a line, circle or
    /// ellipse, for a parameterised steel section, a centre line, and for
    /// dimensions that make no profile: the compiler names those.
    pub(super) fn of(profile: &Profile) -> Option<Self> {
        match profile {
            Profile::Rectangle(rectangle) => {
                let (hx, hy) = (positive(rectangle.x)? / 2.0, positive(rectangle.y)? / 2.0);
                match rectangle.outer_radius {
                    Some(radius) if radius != 0.0 => {
                        let radius = positive(radius).filter(|r| *r <= hx.min(hy))?;
                        // The hull of the four corner circles.
                        Some(Self {
                            points: Vec::new(),
                            arcs: corners(hx - radius, hy - radius)
                                .map(|centre| Arc::full(centre, radius, radius))
                                .into(),
                        })
                    }
                    _ => Some(Self {
                        points: corners(hx, hy).into(),
                        arcs: Vec::new(),
                    }),
                }
            }
            Profile::Circle(circle) => {
                let radius = positive(circle.radius)?;
                if circle.thickness.is_some_and(|t| !(t > 0.0 && t < radius)) {
                    return None;
                }
                Some(Self::round(radius, radius))
            }
            Profile::Ellipse(ellipse) => Some(Self::round(
                positive(ellipse.semi_axis_x)?,
                positive(ellipse.semi_axis_y)?,
            )),
            Profile::Contour(contour) => Self::contour(&contour.outer),
            Profile::Derived { basis, transform } => Some(Self::of(basis)?.placed(*transform)),
            Profile::Composite(members) => {
                let mut whole = Self {
                    points: Vec::new(),
                    arcs: Vec::new(),
                };
                for member in members {
                    let member = Self::of(member)?;
                    whole.points.extend(member.points);
                    whole.arcs.extend(member.arcs);
                }
                (!members.is_empty()).then_some(whole)
            }
            _ => None,
        }
    }

    fn round(semi_axis_x: Scalar, semi_axis_y: Scalar) -> Self {
        Self {
            points: Vec::new(),
            arcs: vec![Arc::full(Point2::ZERO, semi_axis_x, semi_axis_y)],
        }
    }

    fn contour(contour: &Contour) -> Option<Self> {
        let mut points = Vec::with_capacity(contour.segments.len() * 2);
        let mut arcs = Vec::new();
        for segment in &contour.segments {
            let domain = segment.domain;
            if !(domain.start.is_finite() && domain.end.is_finite()) {
                return None;
            }
            let (frame, x, y) = match &segment.curve {
                Curve2::Line(line) => {
                    points.push(line.origin + line.direction * domain.start);
                    points.push(line.origin + line.direction * domain.end);
                    continue;
                }
                Curve2::Circle(circle) => (circle.frame, circle.radius, circle.radius),
                Curve2::Ellipse(ellipse) => {
                    (ellipse.frame, ellipse.semi_axis_x, ellipse.semi_axis_y)
                }
                _ => return None,
            };
            arcs.push(Arc {
                centre: frame.origin,
                u: frame.x * positive(x)?,
                v: frame.y * positive(y)?,
                domain,
            });
        }
        let finite = points.iter().all(|p| p.is_finite())
            && arcs
                .iter()
                .all(|arc| arc.centre.is_finite() && arc.u.is_finite() && arc.v.is_finite());
        // Fewer than three straight edges enclose no area; the compiler
        // names that.
        (finite && (contour.segments.len() >= 3 || !arcs.is_empty()))
            .then_some(Self { points, arcs })
    }

    fn placed(self, transform: Transform2) -> Self {
        Self {
            points: self
                .points
                .into_iter()
                .map(|p| transform.transform_point2(p))
                .collect(),
            arcs: self
                .arcs
                .into_iter()
                .map(|arc| Arc {
                    centre: transform.transform_point2(arc.centre),
                    u: transform.transform_vector2(arc.u),
                    v: transform.transform_vector2(arc.v),
                    domain: arc.domain,
                })
                .collect(),
        }
    }

    /// The greatest `p . direction` over the boundary.
    pub(super) fn reach(&self, direction: Vec2) -> Scalar {
        let points = self.points.iter().map(|p| p.dot(direction));
        let arcs = self.arcs.iter().map(|arc| {
            arc.centre.dot(direction)
                + swing(arc.u.dot(direction), arc.v.dot(direction), arc.domain)
        });
        points.chain(arcs).fold(Scalar::NEG_INFINITY, Scalar::max)
    }
}

impl Arc {
    fn full(centre: Point2, x: Scalar, y: Scalar) -> Self {
        Self {
            centre,
            u: Vec2::X * x,
            v: Vec2::Y * y,
            domain: Interval::new(0.0, TAU),
        }
    }
}

/// The greatest `a cos t + b sin t` for `t` in `domain`, which may run
/// either way and past a full turn.
pub(super) fn swing(a: Scalar, b: Scalar, domain: Interval) -> Scalar {
    let (low, high) = (domain.start.min(domain.end), domain.start.max(domain.end));
    // The first angle at or after `low` that points along `(a, b)`.
    let peak = low + (b.atan2(a) - low).rem_euclid(TAU);
    if peak <= high {
        return a.hypot(b);
    }
    let at = |t: Scalar| a * t.cos() + b * t.sin();
    at(low).max(at(high))
}

/// `value` when it is a finite length above zero.
pub(super) fn positive(value: Scalar) -> Option<Scalar> {
    (value.is_finite() && value > 0.0).then_some(value)
}

fn corners(hx: Scalar, hy: Scalar) -> [Point2; 4] {
    [
        Point2::new(-hx, -hy),
        Point2::new(hx, -hy),
        Point2::new(hx, hy),
        Point2::new(-hx, hy),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_2, PI};

    #[test]
    fn an_arc_reaches_its_summit_only_when_it_passes_it() {
        let quarter = Interval::new(0.0, FRAC_PI_2);
        // Along the bisector the summit is inside, along -x it is not.
        assert!((swing(1.0, 1.0, quarter) - 2f64.sqrt()).abs() < 1e-15);
        assert!(swing(-1.0, 0.0, quarter).abs() < 1e-15);
        // The same arc written backwards and a turn later.
        for domain in [
            Interval::new(FRAC_PI_2, 0.0),
            Interval::new(TAU, TAU + FRAC_PI_2),
        ] {
            assert!((swing(1.0, 1.0, domain) - 2f64.sqrt()).abs() < 1e-15);
            assert!(swing(-1.0, 0.0, domain).abs() < 1e-14);
        }
        // From 3/2 pi to 5/2 pi the arc passes angle 0.
        assert_eq!(swing(1.0, 0.0, Interval::new(1.5 * PI, 2.5 * PI)), 1.0);
    }
}
