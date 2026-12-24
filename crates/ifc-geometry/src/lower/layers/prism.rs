//! A layer of an extrusion as an extrusion (#707).
//!
//! Between two parallel planes an extrusion is another extrusion in the two
//! cases layered elements are made of: planes parallel to the profile shorten
//! the sweep (a slab), planes along the sweep cut the profile (a wall). The
//! part is then stated exactly, without a boolean for a kernel to evaluate.
//!
//! Only what is certain is taken. The profile of a wall must be a convex
//! polygon, a rectangle or an outline, since cutting any other may leave
//! several pieces. A layer that would leave nothing, or an edge no longer than
//! the session's linear resolution, is left to the boolean, which decides
//! such cases by the tolerance it is given.

use axiolid_core::{Interval, Point2, Transform3, Vec3};
use axiolid_curve::{Curve2, Line2};
use axiolid_model::{GeometryNode, Instance, NodeId, SolidOperation};
use axiolid_profile::{Contour, ContourProfile, Profile, ProfileSegment};
use ifc_model::EntityId;

use crate::error::GeometryResult;
use crate::input::profile::{describe_profile, profile_outline, ProfileParameters};
use crate::lower::profile::lower_profile_node;
use crate::lower::session::NodeShape;
use crate::lower::swept::direction_ratios;
use crate::lower::LoweringSession;
use crate::solid::swept::{ExtrudedAreaSolid, SweptAreaSolid};

/// How far a plane may lean, as a sine, and still count as parallel to the
/// profile or the sweep: rounding, not a tolerance on the file.
const PARALLEL: f64 = 1e-12;

/// The shortest edge or sweep a direct part may have, metres. Shorter ones
/// are the boolean's to judge.
const SHORTEST: f64 = 1e-6;

/// Instances followed from a head to its extrusion.
const MAX_INSTANCES: usize = 32;

/// A head that is one `IfcExtrudedAreaSolid`, and which way the planes run.
pub(super) struct Prism {
    solid: EntityId,
    profile: EntityId,
    /// Extrusion frame to host frame.
    transform: Transform3,
    direction: Vec3,
    depth: f64,
    /// The planes in the extrusion frame: `normal . p = boundary - offset`.
    normal: Vec3,
    offset: f64,
    cut: Cut,
}

enum Cut {
    /// Planes parallel to the profile: `normal . p` gained over the sweep.
    Sweep { rise: f64 },
    /// Planes along the sweep, with the convex profile, anticlockwise.
    Profile { polygon: Vec<[f64; 2]> },
}

impl Prism {
    /// Read `head` as an extrusion the planes across `normal` cut directly.
    /// `None` for every other head, which the boolean cuts.
    pub(super) fn of(
        session: &LoweringSession<'_>,
        head: NodeId,
        normal: [f64; 3],
    ) -> GeometryResult<Option<Self>> {
        let mut transform = Transform3::IDENTITY;
        let mut node = head;
        for _ in 0..MAX_INSTANCES {
            let Some(NodeShape::Instance {
                source,
                transform: own,
            }) = session.shape(node)
            else {
                break;
            };
            transform *= *own;
            node = *source;
        }
        if !matches!(session.shape(node), Some(NodeShape::Solid)) {
            return Ok(None);
        }
        let Some(solid) = session.provenance().source(node) else {
            return Ok(None);
        };
        let entity = session.entity(solid, solid)?;
        if !entity.is_type("IFCEXTRUDEDAREASOLID") {
            return Ok(None);
        }
        let view = ExtrudedAreaSolid::new(solid, entity);
        let profile = SweptAreaSolid::new(solid, entity).swept_area()?;
        let direction = Vec3::from_array(direction_ratios(
            session.model(),
            view.extruded_direction()?,
        )?)
        .normalize();
        let depth = session.units().length(view.checked_depth()?);

        let world = Vec3::from_array(normal);
        let local = transform.matrix3.transpose() * world;
        let offset = world.dot(transform.translation);
        let length = local.length();
        if !(length.is_finite() && length > 0.0 && direction.is_finite()) {
            return Ok(None);
        }
        let cut = if local.truncate().length() <= PARALLEL * length {
            Cut::Sweep {
                rise: local.dot(direction) * depth,
            }
        } else if local.dot(direction).abs() <= PARALLEL * length {
            match convex_polygon(session, profile)? {
                Some(polygon) => Cut::Profile { polygon },
                None => return Ok(None),
            }
        } else {
            return Ok(None);
        };
        Ok(Some(Self {
            solid,
            profile,
            transform,
            direction,
            depth,
            normal: local,
            offset,
            cut,
        }))
    }

    /// The part between two planes, `None` for an open side, as a node in the
    /// host frame. `Ok(None)` when the boolean must decide it.
    pub(super) fn between(
        &self,
        session: &mut LoweringSession<'_>,
        lower: Option<f64>,
        upper: Option<f64>,
    ) -> GeometryResult<Option<NodeId>> {
        let lower = lower.map(|boundary| boundary - self.offset);
        let upper = upper.map(|boundary| boundary - self.offset);
        let (profile, depth, transform) = match &self.cut {
            Cut::Sweep { rise } => {
                if *rise == 0.0 {
                    return Ok(None);
                }
                // Where along the sweep, 0 to 1, each plane lies.
                let at = |boundary: Option<f64>, open: f64| {
                    boundary.map_or(open, |boundary| (boundary / rise).clamp(0.0, 1.0))
                };
                let (start, end) = if *rise > 0.0 {
                    (at(lower, 0.0), at(upper, 1.0))
                } else {
                    (at(upper, 0.0), at(lower, 1.0))
                };
                let depth = (end - start) * self.depth;
                if depth.is_nan() || depth <= SHORTEST {
                    return Ok(None);
                }
                let shift = Transform3::from_translation(self.direction * (start * self.depth));
                (
                    lower_profile_node(session, self.profile)?,
                    depth,
                    self.transform * shift,
                )
            }
            Cut::Profile { polygon } => {
                let normal = [self.normal.x, self.normal.y];
                let mut polygon = polygon.clone();
                if let Some(lower) = lower {
                    polygon = clip(&polygon, normal, lower);
                }
                if let Some(upper) = upper {
                    polygon = clip(&polygon, normal.map(|n| -n), -upper);
                }
                if polygon.len() < 3 || shortest_edge(&polygon) <= SHORTEST {
                    return Ok(None);
                }
                let profile =
                    session.node_for(self.profile, GeometryNode::Profile(contour(&polygon)))?;
                (profile, self.depth, self.transform)
            }
        };
        let source = session.node_for(
            self.solid,
            GeometryNode::SolidOperation(SolidOperation::Extrusion {
                profile,
                direction: self.direction,
                depth,
            }),
        )?;
        session
            .node_for(
                self.solid,
                GeometryNode::Instance(Instance { source, transform }),
            )
            .map(Some)
    }
}

/// The profile as a convex polygon in metres, anticlockwise; `None` when it is
/// another family, curved, holed or not convex.
fn convex_polygon(
    session: &LoweringSession<'_>,
    profile: EntityId,
) -> GeometryResult<Option<Vec<[f64; 2]>>> {
    let description = describe_profile(session.model(), session.units(), profile)?;
    let mut polygon = match description.parameters {
        ProfileParameters::Rectangle { x_dim, y_dim } => {
            let (x, y) = (x_dim / 2.0, y_dim / 2.0);
            let corners = [[-x, -y], [x, -y], [x, y], [-x, y]];
            match description.position {
                None => corners.to_vec(),
                Some(at) => corners
                    .iter()
                    .map(|[x, y]| {
                        [0, 1].map(|i| at.origin[i] + x * at.x_axis[i] + y * at.y_axis()[i])
                    })
                    .collect(),
            }
        }
        ProfileParameters::ArbitraryClosed { .. } => {
            // An outline that is not all straight edges is the boolean's.
            match profile_outline(session.model(), session.units(), profile) {
                Ok(outline) => outline.outer,
                Err(_) => return Ok(None),
            }
        }
        _ => return Ok(None),
    };
    if signed_area(&polygon) < 0.0 {
        polygon.reverse();
    }
    Ok(is_convex(&polygon).then_some(polygon))
}

fn edges(polygon: &[[f64; 2]]) -> impl Iterator<Item = [f64; 2]> + Clone + '_ {
    (0..polygon.len()).map(|i| {
        let (a, b) = (polygon[i], polygon[(i + 1) % polygon.len()]);
        [b[0] - a[0], b[1] - a[1]]
    })
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn signed_area(polygon: &[[f64; 2]]) -> f64 {
    let Some(&origin) = polygon.first() else {
        return 0.0;
    };
    let from = |p: [f64; 2]| [p[0] - origin[0], p[1] - origin[1]];
    polygon
        .windows(2)
        .map(|pair| cross(from(pair[0]), from(pair[1])))
        .sum::<f64>()
        / 2.0
}

fn shortest_edge(polygon: &[[f64; 2]]) -> f64 {
    edges(polygon)
        .map(|edge| edge[0].hypot(edge[1]))
        .fold(f64::INFINITY, f64::min)
}

/// Whether an anticlockwise polygon turns left at every vertex, once around.
fn is_convex(polygon: &[[f64; 2]]) -> bool {
    if polygon.len() < 3 {
        return false;
    }
    let mut turned = 0.0;
    for (edge, next) in edges(polygon).zip(edges(polygon).cycle().skip(1)) {
        let angle = cross(edge, next).atan2(edge[0] * next[0] + edge[1] * next[1]);
        // Collinear vertices turn by rounding only; a spike turns by a half.
        if !(-1e-9..std::f64::consts::PI - 1e-9).contains(&angle) {
            return false;
        }
        turned += angle;
    }
    (turned - std::f64::consts::TAU).abs() < 1e-6
}

/// The part of a convex polygon where `normal . p >= boundary`.
fn clip(polygon: &[[f64; 2]], normal: [f64; 2], boundary: f64) -> Vec<[f64; 2]> {
    let above = |p: [f64; 2]| normal[0] * p[0] + normal[1] * p[1] - boundary;
    let mut kept = Vec::with_capacity(polygon.len() + 1);
    for (i, &point) in polygon.iter().enumerate() {
        let next = polygon[(i + 1) % polygon.len()];
        let (here, there) = (above(point), above(next));
        if here >= 0.0 {
            kept.push(point);
        }
        if (here > 0.0 && there < 0.0) || (here < 0.0 && there > 0.0) {
            let t = here / (here - there);
            kept.push([0, 1].map(|k| point[k] + t * (next[k] - point[k])));
        }
    }
    kept
}

fn contour(polygon: &[[f64; 2]]) -> Profile {
    let segments = polygon
        .iter()
        .zip(edges(polygon))
        .map(|(point, edge)| ProfileSegment {
            curve: Curve2::Line(Line2 {
                origin: Point2::from_array(*point),
                direction: Point2::from_array(edge),
            }),
            domain: Interval::UNIT,
            same_sense: true,
        })
        .collect();
    Profile::Contour(ContourProfile {
        outer: Contour::new(segments),
        holes: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::{clip, is_convex, signed_area};

    #[test]
    fn only_a_convex_ring_is_convex() {
        let square = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        assert!(is_convex(&square));
        let on_an_edge = [[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        assert!(is_convex(&on_an_edge));
        let l = [
            [0.0, 0.0],
            [2.0, 0.0],
            [2.0, 1.0],
            [1.0, 1.0],
            [1.0, 2.0],
            [0.0, 2.0],
        ];
        assert!(!is_convex(&l));
        // Turns left everywhere, but twice around.
        let star = [0.0_f64, 2.0, 4.0, 1.0, 3.0].map(|k| {
            let (y, x) = (k * std::f64::consts::TAU / 5.0).sin_cos();
            [x, y]
        });
        assert!(!is_convex(&star));
        let bow = [[0.0, 0.0], [2.0, 0.0], [0.0, 2.0], [2.0, 2.0]];
        assert!(!is_convex(&bow));
    }

    #[test]
    fn a_clip_keeps_the_side_of_the_normal() {
        let square = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        let kept = clip(&square, [1.0, 0.0], 0.5);
        assert_eq!(signed_area(&kept), 3.0);
        assert!(kept.iter().all(|p| p[0] >= 0.5));
        assert_eq!(clip(&square, [1.0, 0.0], 0.0), square, "through an edge");
        assert!(clip(&square, [1.0, 0.0], 3.0).is_empty());
    }
}
