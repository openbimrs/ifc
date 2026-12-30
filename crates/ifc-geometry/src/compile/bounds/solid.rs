//! Solid leaves whose extent follows from their numbers.
//!
//! Each is described by its reach: the greatest `p . d` over its points `p`
//! for a direction `d`. A placement `p -> M p + t` reaches `t . d` plus the
//! reach of the leaf along `M^T d`, so the box of a placed leaf takes six
//! reaches and is exact under any placement, rotated or not. No local box is
//! ever turned.
//!
//! - A linear extrusion reaches as far as its base or its far end, which for
//!   a tapered one is another profile.
//! - A revolution reaches as far as its profile does at the angle that turns
//!   furthest towards `d`.
//! - The CSG primitives have closed forms.
//!
//! Only well-formed values are admitted. A zero depth, a degenerate
//! rectangle or a profile that crosses its axis of revolution returns
//! `None`, so the compiler reports it rather than this module returning a
//! plausible box for geometry that does not build. A steel section, a
//! B-spline and every sweep along a curve return `None` as well, and the
//! caller falls back to the compiled mesh.

use std::f64::consts::TAU;

use axiolid_core::{Aabb, Interval, Point2, Point3, Scalar, Transform3, Vec2, Vec3};
use axiolid_model::{GeometryGraph, GeometryNode, NodeId, SolidOperation};
use axiolid_primitive::Primitive;

use super::outline::{positive, swing, Outline};

/// How far off its plane or side a profile's axis of revolution may lie, in
/// metres: rounding from the file's units, no more.
const ROUNDING: Scalar = 1e-9;

/// A leaf by what its reach is computed from.
pub(super) enum Solid {
    /// The hull of `base` at z = 0 and `top` moved by `offset`; `None` when
    /// the top is the base.
    Extrusion {
        base: Outline,
        top: Option<Outline>,
        offset: Vec3,
    },
    /// `outline` turned about the line through `origin` along `axis`, both
    /// in its plane. `radial` is the unit normal of the axis in that plane,
    /// on the side of the outline.
    Revolution {
        outline: Outline,
        origin: Point2,
        axis: Vec2,
        radial: Vec2,
        angle: Scalar,
    },
    /// The hull of points.
    Points(Vec<Point3>),
    /// The hull of a disk of `radius` at z = 0 and one of `top` at `height`.
    Round {
        radius: Scalar,
        top: Scalar,
        height: Scalar,
    },
    /// A circle of `ring` about z, thickened by `radius`; a sphere when
    /// `ring` is zero.
    Ball { ring: Scalar, radius: Scalar },
}

impl Solid {
    /// The solid of `operation`, or `None` when its extent does not follow
    /// from its numbers.
    pub(super) fn of(graph: &GeometryGraph, operation: &SolidOperation) -> Option<Self> {
        match operation {
            SolidOperation::Extrusion {
                profile,
                direction,
                depth,
            } => Some(Self::Extrusion {
                base: outline(graph, *profile)?,
                top: None,
                offset: offset(*direction, *depth)?,
            }),
            SolidOperation::TaperedExtrusion {
                start_profile,
                end_profile,
                direction,
                depth,
            } => Some(Self::Extrusion {
                base: outline(graph, *start_profile)?,
                top: Some(outline(graph, *end_profile)?),
                offset: offset(*direction, *depth)?,
            }),
            SolidOperation::Revolution {
                profile,
                axis_origin,
                axis_direction,
                angle,
            } => revolution(
                outline(graph, *profile)?,
                *axis_origin,
                *axis_direction,
                *angle,
            ),
            _ => None,
        }
    }

    /// The solid of a CSG primitive in the frame its compiler builds it in:
    /// a block is centred, the others stand on z = 0 about the z axis.
    ///
    /// `lower::csg` puts the shift that gives `IfcBlock` its corner anchor
    /// on the enclosing `Instance`.
    pub(super) fn primitive(primitive: &Primitive) -> Option<Self> {
        match *primitive {
            Primitive::Block { x, y, z } => {
                let (hx, hy, hz) = (positive(x)? / 2.0, positive(y)? / 2.0, positive(z)? / 2.0);
                Some(Self::Points(
                    rectangle(hx, hy, -hz)
                        .into_iter()
                        .chain(rectangle(hx, hy, hz))
                        .collect(),
                ))
            }
            Primitive::Pyramid { x, y, height } => {
                let mut points = rectangle(positive(x)? / 2.0, positive(y)? / 2.0, 0.0).to_vec();
                points.push(Point3::new(0.0, 0.0, positive(height)?));
                Some(Self::Points(points))
            }
            Primitive::Cylinder { radius, height } => Some(Self::Round {
                radius: positive(radius)?,
                top: radius,
                height: positive(height)?,
            }),
            Primitive::Cone { radius, height } => Some(Self::Round {
                radius: positive(radius)?,
                top: 0.0,
                height: positive(height)?,
            }),
            Primitive::Sphere { radius } => Some(Self::Ball {
                ring: 0.0,
                radius: positive(radius)?,
            }),
            _ => None,
        }
    }

    /// The box of the solid placed by `transform`.
    pub(super) fn bounds(&self, transform: Transform3) -> Aabb {
        let turned = transform.matrix3.transpose();
        let shift = transform.translation;
        let reach = |direction: Vec3| shift.dot(direction) + self.reach(turned * direction);
        Aabb {
            min: -Point3::new(reach(-Vec3::X), reach(-Vec3::Y), reach(-Vec3::Z)),
            max: Point3::new(reach(Vec3::X), reach(Vec3::Y), reach(Vec3::Z)),
        }
    }

    /// The greatest `p . d` over the solid's points `p`.
    fn reach(&self, d: Vec3) -> Scalar {
        match self {
            Self::Extrusion { base, top, offset } => {
                let flat = d.truncate();
                let near = base.reach(flat);
                let far = top.as_ref().map_or(near, |top| top.reach(flat));
                near.max(far + offset.dot(d))
            }
            Self::Revolution {
                outline,
                origin,
                axis,
                radial,
                angle,
            } => {
                // A point `origin + h axis + r radial` turned by t lies at
                // `origin + h axis + r (radial cos t + side sin t)`, and r is
                // never negative: every point is furthest at the same t.
                let side = axis.extend(0.0).cross(radial.extend(0.0));
                let flat = d.truncate();
                let turned = swing(radial.dot(flat), side.dot(d), Interval::new(0.0, *angle));
                let direction = *axis * axis.dot(flat) + *radial * turned;
                origin.dot(flat) + outline.reach(direction) - origin.dot(direction)
            }
            Self::Points(points) => points
                .iter()
                .map(|p| p.dot(d))
                .fold(Scalar::NEG_INFINITY, Scalar::max),
            Self::Round {
                radius,
                top,
                height,
            } => {
                let across = d.truncate().length();
                (radius * across).max(top * across + height * d.z)
            }
            Self::Ball { ring, radius } => ring * d.truncate().length() + radius * d.length(),
        }
    }
}

fn outline(graph: &GeometryGraph, profile: NodeId) -> Option<Outline> {
    match graph.get(profile)? {
        GeometryNode::Profile(profile) => Outline::of(profile),
        _ => None,
    }
}

/// The unit direction times `depth`, the convention the neutral
/// `SolidOperation::Extrusion` shares with its compiler.
fn offset(direction: Vec3, depth: Scalar) -> Option<Vec3> {
    if !direction.is_finite() {
        return None;
    }
    Some(direction.try_normalize()? * positive(depth)?)
}

fn revolution(outline: Outline, origin: Point3, axis: Vec3, angle: Scalar) -> Option<Solid> {
    let axis = axis.try_normalize()?;
    let in_plane = origin.is_finite() && origin.z.abs() <= ROUNDING && axis.z.abs() <= ROUNDING;
    // A full turn converted from degrees may end a rounding error past TAU.
    if !in_plane || positive(angle)? > TAU + ROUNDING {
        return None;
    }
    let (origin, axis) = (origin.truncate(), axis.truncate());
    let side = axis.perp();
    let from_axis = |radial: Vec2| outline.reach(radial) - origin.dot(radial);
    let (left, right) = (from_axis(side), from_axis(-side));
    let radial = if right <= ROUNDING {
        side
    } else if left <= ROUNDING {
        -side
    } else {
        return None;
    };
    Some(Solid::Revolution {
        outline,
        origin,
        axis,
        radial,
        angle,
    })
}

fn rectangle(hx: Scalar, hy: Scalar, z: Scalar) -> [Point3; 4] {
    [
        Point3::new(-hx, -hy, z),
        Point3::new(hx, -hy, z),
        Point3::new(hx, hy, z),
        Point3::new(-hx, hy, z),
    ]
}
