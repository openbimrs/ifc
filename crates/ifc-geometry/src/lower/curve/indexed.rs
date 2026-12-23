//! `IfcIndexedPolyCurve`, and its three-point arcs: the exact arc, or the
//! polyline IFC prescribes.
//!
//! An `IfcArcIndex` names "the start point of the circular arc, ... a point
//! on arc, ... the end point". Its three points are classified once, by
//! [`arc_points`], the helper the profile and half-space boundary reader
//! shares (#335, #393, #396), within the model's `Precision`, in the curve's
//! own coordinates (before the caller's frame):
//!
//! - coincident points define neither a circle nor a polyline segment and
//!   are refused as `Degenerate`;
//! - three distinct collinear points are, in IFC4 ADD2 TC1's and IFC4X3
//!   ADD2's words, "treated as a polyline segment": a `Polyline3` from start
//!   to end, through the middle point when it does not lie between them;
//! - otherwise the exact circle through the points, trimmed at the start
//!   and end points, with every derived value checked finite.
//!
//! A sweep's `StartParam`/`EndParam` over an indexed directrix are in its own
//! parameter (IFC4 ADD2 TC1 `IfcIndexedPolyCurve`, Figure 392): "the
//! parametric length of the total poly curve is the sum of the parametric
//! length of its segments", 1.0 for a straight edge and for an arc its angle in
//! the file's plane-angle unit. [`lower_indexed_directrix`] cuts the segments
//! at it; it is never read as a length (#694).

use axiolid_core::{Frame3, Point3, Vec3};
use axiolid_curve::{Circle3, Curve3, Polyline3};
use axiolid_model::{
    CurveRelation, CurveSegment, GeometryNode, NodeId, Transition, TrimSelector,
    TrimmingPreference as KernelPreference,
};
use ifc_model::EntityId;

use super::composite_range::{covered, Covered};
use super::lower_curve_node;
use crate::constraint::tolerance::{arc_points, model_precision_metres, ArcPoints};
use crate::curve::polyline::{IndexedPolyCurve, PolySegment};
use crate::error::GeometryResult;
use crate::lower::session::LoweringSession;
use crate::resource::point::{CartesianPointList2D, CartesianPointList3D};
use crate::transform::Transform;

fn vec3_is_finite(value: Vec3) -> bool {
    value
        .to_array()
        .into_iter()
        .all(|component| component.is_finite())
}

/// Lower one `IfcArcIndex` of `owner`.
///
/// `local` are its points in metres in the curve's own coordinates, where
/// `precision` (metres) applies; `world` the same points under the frame.
fn indexed_arc(
    session: &mut LoweringSession<'_>,
    owner: EntityId,
    precision: f64,
    local: [[f64; 3]; 3],
    world: [Point3; 3],
) -> GeometryResult<NodeId> {
    let [start, mid, end] = world;
    let points = match arc_points(precision, local[0], local[1], local[2]) {
        ArcPoints::Coincident => {
            return Err(session.degenerate(
                owner,
                "IFCINDEXEDPOLYCURVE",
                "an IfcArcIndex has two points that coincide within the model's Precision, \
                 so no circle is defined",
            ))
        }
        ArcPoints::NonFinite => {
            return Err(session.degenerate(
                owner,
                "IFCINDEXEDPOLYCURVE",
                "arc point arithmetic is non-finite",
            ))
        }
        // "In case that this informal proposition is not maintained, the arc
        // segment shall be treated as a polyline segment."
        ArcPoints::Collinear { through_mid: false } => vec![start, end],
        ArcPoints::Collinear { through_mid: true } => vec![start, mid, end],
        ArcPoints::Circular => return circular_arc(session, owner, start, mid, end),
    };
    session.node_for(
        owner,
        GeometryNode::Curve3(Curve3::Polyline(Polyline3 {
            points,
            closed: false,
        })),
    )
}

/// The circle through three points, in a frame whose x points at the first
/// and in which the arc runs counter-clockwise to the last.
struct Arc {
    frame: Frame3,
    radius: f64,
    /// Radians from the first point.
    mid_angle: f64,
    end_angle: f64,
}

impl Arc {
    /// The point `angle` radians past the first.
    fn at(&self, angle: f64) -> Point3 {
        self.frame.origin + self.radius * (angle.cos() * self.frame.x + angle.sin() * self.frame.y)
    }
}

/// The circle through three points already classified as an arc.
fn arc_through(
    session: &LoweringSession<'_>,
    owner: EntityId,
    start: Point3,
    mid: Point3,
    end: Point3,
) -> GeometryResult<Arc> {
    let u = mid - start;
    let v = end - start;
    let normal_raw = u.cross(v);
    let normal_sq = normal_raw.length_squared();
    // Collinearity was judged by `arc_points`; this guards the arithmetic
    // only (an overflowing or vanishing product of finite coordinates).
    if !(normal_sq.is_finite() && normal_sq > 0.0) {
        return Err(session.degenerate(
            owner,
            "IFCINDEXEDPOLYCURVE",
            "arc plane normal arithmetic overflowed or vanished",
        ));
    }
    let center = start
        + (u.length_squared() * v.cross(normal_raw) + v.length_squared() * normal_raw.cross(u))
            / (2.0 * normal_sq);
    if !vec3_is_finite(center) {
        return Err(session.degenerate(
            owner,
            "IFCINDEXEDPOLYCURVE",
            "arc circumcenter arithmetic overflowed",
        ));
    }
    let radial = start - center;
    let radius = radial.length();
    let z = normal_raw.normalize();
    let x = radial / radius;
    let y = z.cross(x);
    let mid_radial = mid - center;
    let end_radial = end - center;
    if !radius.is_finite()
        || radius <= 0.0
        || !vec3_is_finite(radial)
        || !vec3_is_finite(z)
        || !vec3_is_finite(x)
        || !vec3_is_finite(y)
        || !vec3_is_finite(mid_radial)
        || !vec3_is_finite(end_radial)
    {
        return Err(session.degenerate(
            owner,
            "IFCINDEXEDPOLYCURVE",
            "arc derived frame or radius is non-finite or degenerate",
        ));
    }
    let mid_angle = mid_radial
        .dot(y)
        .atan2(mid_radial.dot(x))
        .rem_euclid(std::f64::consts::TAU);
    let end_angle = end_radial
        .dot(y)
        .atan2(end_radial.dot(x))
        .rem_euclid(std::f64::consts::TAU);
    if !mid_angle.is_finite() || !end_angle.is_finite() {
        return Err(session.degenerate(
            owner,
            "IFCINDEXEDPOLYCURVE",
            "arc trim-angle arithmetic is non-finite",
        ));
    }
    Ok(Arc {
        frame: Frame3 {
            origin: center,
            x,
            y,
            z,
        },
        radius,
        mid_angle,
        end_angle,
    })
}

/// The arc through three points already classified as one.
fn circular_arc(
    session: &mut LoweringSession<'_>,
    owner: EntityId,
    start: Point3,
    mid: Point3,
    end: Point3,
) -> GeometryResult<NodeId> {
    let arc = arc_through(session, owner, start, mid, end)?;
    let sense_agreement = arc.mid_angle <= arc.end_angle;
    let basis = session.node_for(
        owner,
        GeometryNode::Curve3(Curve3::Circle(Circle3 {
            frame: arc.frame,
            radius: arc.radius,
        })),
    )?;
    session.node_for(
        owner,
        GeometryNode::CurveRelation(CurveRelation::Trimmed {
            basis,
            start: vec![TrimSelector::Point3(start)],
            end: vec![TrimSelector::Point3(end)],
            sense_agreement,
            preference: KernelPreference::Cartesian,
        }),
    )
}

/// Lower indexed line and arc segments against one shared point list.
///
/// An `IfcArcIndex` is read by [`indexed_arc`]: the exact arc through its
/// three points, or the polyline segment IFC prescribes when they are
/// collinear within the model's `Precision` (#396).
pub(super) fn indexed_polycurve(
    session: &mut LoweringSession<'_>,
    id: EntityId,
    frame: Transform,
) -> GeometryResult<NodeId> {
    let entity = session.entity(id, id)?;
    let view = IndexedPolyCurve::new(id, entity);
    let point_list_ref = view.points_ref()?;
    let local = indexed_points(session, id, point_list_ref)?;
    let points: Vec<Point3> = local
        .iter()
        .map(|p| Point3::from_array(frame.apply(*p)))
        .collect();
    let explicit = view.has_explicit_segments();
    let segments = view.segments(points.len())?;

    if !explicit {
        return session.node_for(
            id,
            GeometryNode::Curve3(Curve3::Polyline(Polyline3 {
                points,
                closed: false,
            })),
        );
    }

    // Read only when the curve has an arc: a line-only curve lowers
    // whatever the contexts declare.
    let mut precision = None;
    let mut children = Vec::with_capacity(segments.len());
    for segment in segments {
        let curve = match segment {
            PolySegment::Line(indices) => {
                let closed = indices.first() == indices.last();
                let mut selected: Vec<_> = indices.into_iter().map(|i| points[i]).collect();
                if closed && selected.len() > 1 {
                    selected.pop();
                }
                session.node_for(
                    id,
                    GeometryNode::Curve3(Curve3::Polyline(Polyline3 {
                        points: selected,
                        closed,
                    })),
                )?
            }
            PolySegment::Arc { start, mid, end } => {
                let precision = match precision {
                    Some(precision) => precision,
                    None => {
                        *precision.insert(model_precision_metres(session.model(), session.units())?)
                    }
                };
                indexed_arc(
                    session,
                    id,
                    precision,
                    [local[start], local[mid], local[end]],
                    [points[start], points[mid], points[end]],
                )?
            }
        };
        children.push(CurveSegment {
            curve,
            same_sense: true,
            transition: Transition::Continuous,
        });
    }
    session.node_for(
        id,
        GeometryNode::CurveRelation(CurveRelation::Composite { segments: children }),
    )
}

/// How one segment's parameter maps onto geometry.
enum Span {
    /// Straight edges, 1 each, through these world points.
    Edges(Vec<Point3>),
    /// An arc, its angle in the file's unit.
    Arc { arc: Arc, angle: f64 },
}

impl Span {
    fn length(&self) -> f64 {
        match self {
            Self::Edges(points) => (points.len() - 1) as f64,
            Self::Arc { angle, .. } => *angle,
        }
    }
}

/// Lower an indexed sweep directrix with `(StartParam, EndParam)` applied,
/// exactly as authored. The returned node needs no `parameter_range`.
///
/// # Errors
///
/// Those of the curve; `Degenerate` for a range past it or an empty one; and
/// `AngleUnitUndeclared` when a range is given over an arc and the project
/// declares no plane-angle unit.
pub(super) fn lower_indexed_directrix(
    session: &mut LoweringSession<'_>,
    sweep: EntityId,
    sweep_type: &str,
    directrix: EntityId,
    frame: Transform,
    range: Option<(f64, f64)>,
) -> GeometryResult<NodeId> {
    let Some(range) = range else {
        return lower_curve_node(session, directrix, frame);
    };
    let spans = spans(session, directrix, frame)?;
    let total = spans.iter().map(Span::length).sum();
    let Some(Covered { lo, hi, slack }) = covered(session, sweep, sweep_type, total, range)? else {
        return lower_curve_node(session, directrix, frame);
    };
    let mut curves = Vec::new();
    let mut from = 0.0;
    for span in &spans {
        let to = from + span.length();
        // Within the segment, its own parameter from 0.
        let (v0, v1) = (lo.max(from) - from, hi.min(to) - from);
        if v1 - v0 > slack {
            curves.push(cut(session, directrix, span, v0, v1)?);
        }
        from = to;
    }
    if let [only] = curves.as_slice() {
        return Ok(*only);
    }
    let segments = curves
        .into_iter()
        .map(|curve| CurveSegment {
            curve,
            same_sense: true,
            transition: Transition::Continuous,
        })
        .collect();
    session.node_for(
        directrix,
        GeometryNode::CurveRelation(CurveRelation::Composite { segments }),
    )
}

/// The segments of an indexed curve with their parametric lengths.
fn spans(
    session: &LoweringSession<'_>,
    id: EntityId,
    frame: Transform,
) -> GeometryResult<Vec<Span>> {
    let view = IndexedPolyCurve::new(id, session.entity(id, id)?);
    let local = indexed_points(session, id, view.points_ref()?)?;
    let world = |index: usize| Point3::from_array(frame.apply(local[index]));
    let segments = if view.has_explicit_segments() {
        view.segments(local.len())?
    } else {
        vec![PolySegment::Line(
            IndexedPolyCurve::implicit_polyline_indices(local.len()),
        )]
    };
    let mut spans = Vec::with_capacity(segments.len());
    for segment in segments {
        spans.push(match segment {
            PolySegment::Line(indices) => Span::Edges(indices.into_iter().map(world).collect()),
            PolySegment::Arc { start, mid, end } => {
                let precision = model_precision_metres(session.model(), session.units())?;
                match arc_points(precision, local[start], local[mid], local[end]) {
                    ArcPoints::Circular => {
                        let arc = arc_through(session, id, world(start), world(mid), world(end))?;
                        let angle = arc.end_angle / session.units().radians_per_unit(id)?;
                        Span::Arc { arc, angle }
                    }
                    // Read as the polyline segment `indexed_arc` lowers.
                    ArcPoints::Collinear { through_mid: false } => {
                        Span::Edges(vec![world(start), world(end)])
                    }
                    ArcPoints::Collinear { through_mid: true } => {
                        Span::Edges(vec![world(start), world(mid), world(end)])
                    }
                    ArcPoints::Coincident | ArcPoints::NonFinite => {
                        return Err(session.degenerate(
                            id,
                            "IFCINDEXEDPOLYCURVE",
                            "an IfcArcIndex whose points define no circle",
                        ))
                    }
                }
            }
        });
    }
    Ok(spans)
}

/// The part of `span` between its own parameters `v0 < v1`.
fn cut(
    session: &mut LoweringSession<'_>,
    owner: EntityId,
    span: &Span,
    v0: f64,
    v1: f64,
) -> GeometryResult<NodeId> {
    match span {
        Span::Edges(points) => {
            let at = |v: f64| {
                let index = (v.floor() as usize).min(points.len() - 2);
                points[index].lerp(points[index + 1], v - index as f64)
            };
            let mut path = vec![at(v0)];
            path.extend(
                points
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| *index as f64 > v0 && (*index as f64) < v1)
                    .map(|(_, point)| *point),
            );
            path.push(at(v1));
            path.dedup();
            session.node_for(
                owner,
                GeometryNode::Curve3(Curve3::Polyline(Polyline3 {
                    points: path,
                    closed: false,
                })),
            )
        }
        Span::Arc { arc, angle } => {
            let at = |v: f64| arc.at(arc.end_angle * (v / angle));
            circular_arc(session, owner, at(v0), at(0.5 * (v0 + v1)), at(v1))
        }
    }
}

/// The point list in metres, in the curve's own coordinates: 2D points get
/// `z = 0`. The caller applies the frame.
fn indexed_points(
    session: &LoweringSession<'_>,
    owner: EntityId,
    list_id: EntityId,
) -> GeometryResult<Vec<[f64; 3]>> {
    let entity = session.entity(owner, list_id)?;
    let raw: Vec<[f64; 3]> = match entity.type_name.to_ascii_uppercase().as_str() {
        "IFCCARTESIANPOINTLIST2D" => CartesianPointList2D::new(list_id, entity)
            .coordinates()?
            .into_iter()
            .map(|p| [p[0], p[1], 0.0])
            .collect(),
        "IFCCARTESIANPOINTLIST3D" => CartesianPointList3D::new(list_id, entity).coordinates()?,
        other => {
            return Err(session.unsupported(
                list_id,
                other,
                "indexed curve requires IfcCartesianPointList2D or IfcCartesianPointList3D",
            ));
        }
    };
    if raw.len() < 2 {
        return Err(session.degenerate(
            list_id,
            &entity.type_name,
            "point list needs at least two points",
        ));
    }
    raw.into_iter()
        .map(|p| {
            let metres = p.map(|value| session.units().length(value));
            if !metres.iter().all(|value| value.is_finite()) {
                return Err(session.degenerate(
                    list_id,
                    &entity.type_name,
                    "coordinates must be finite",
                ));
            }
            Ok(metres)
        })
        .collect()
}
