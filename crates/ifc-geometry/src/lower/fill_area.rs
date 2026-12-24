//! `IfcAnnotationFillArea` as the planar area its boundaries enclose (#642).
//!
//! ISO 10303-46: "a set of curves ... [that] form the boundary of planar
//! areas". The outer boundary minus the inner ones lowers to the neutral
//! curve-bounded plane an `IfcCurveBoundedPlane` lowers to, so an area is a
//! surface: it has triangles and no volume. The style that fills it is not
//! geometry (`ifc_style::StyleView::annotation_fill_area`).
//!
//! # The plane
//!
//! IFC states no plane, only curves. 2D boundaries lie in the xy plane of the
//! representation. 3D ones state it by their own geometry: the points of a
//! polyline or an indexed poly-curve, the placement of a conic, and those of a
//! trimmed curve's basis and a composite's parents. The boundaries are then
//! written in that plane's parameters. A 3D boundary of another family, one
//! that leaves the plane by more than the model's `Precision`, and boundaries
//! of different dimensions are refused by name.

use axiolid_model::{GeometryNode, NodeId, SurfaceRelation};
use axiolid_surface::{Plane as KernelPlane, Surface};
use ifc_model::EntityId;

use crate::constraint::tolerance::model_precision_metres;
use crate::curve::composite::{CompositeCurve, CompositeCurveSegment};
use crate::curve::polyline::{IndexedPolyCurve, Polyline};
use crate::curve::trimmed::TrimmedCurve;
use crate::error::{GeometryError, GeometryResult};
use crate::lower::curve::lower_curve_node;
use crate::lower::session::LoweringSession;
use crate::resource::placement::axis_placement_transform;
use crate::resource::point::CartesianPointList;
use crate::transform::Transform;

const TYPE: &str = "IFCANNOTATIONFILLAREA";

/// Nesting of trimmed and composite curves followed before refusing.
const MAX_DEPTH: usize = 32;

/// The curves bounding a fill area, the outer one first.
pub(crate) fn boundaries(
    session: &LoweringSession<'_>,
    id: EntityId,
) -> GeometryResult<Vec<EntityId>> {
    let slots = session.slots(id)?;
    let mut curves = vec![slots.req_ref(0, "OuterBoundary")?];
    if slots.opt(1).is_some() {
        curves.extend(slots.req_ref_list(1, "InnerBoundaries")?);
    }
    Ok(curves)
}

/// Lower an `IfcAnnotationFillArea` to a curve-bounded plane.
pub fn lower_annotation_fill_area_node(
    session: &mut LoweringSession<'_>,
    id: EntityId,
    frame: Transform,
) -> GeometryResult<NodeId> {
    let curves = boundaries(session, id)?;
    let plane = plane(session, id, &curves)?;
    let basis = KernelPlane {
        frame: frame.compose(&plane).to_geom_frame(id)?,
    };
    let basis = session.node_for(id, GeometryNode::Surface(Surface::Plane(basis)))?;
    // The boundaries in the plane's own parameters: the plane's frame undone.
    // It is rigid, so its inverse is its transpose.
    let [x, y, z] = plane.basis;
    let columns = [0, 1, 2].map(|i| [x[i], y[i], z[i]]);
    let mut parameters = Transform {
        basis: columns,
        origin: [0.0; 3],
    };
    parameters.origin = parameters.apply(plane.origin).map(|value| -value);
    let boundaries = curves
        .into_iter()
        .map(|curve| lower_curve_node(session, curve, parameters))
        .collect::<GeometryResult<Vec<_>>>()?;
    session.node_for(
        id,
        GeometryNode::SurfaceRelation(SurfaceRelation::CurveBounded {
            basis,
            boundaries,
            implicit_outer: false,
        }),
    )
}

/// The frame of the plane the boundaries lie in, metres: the identity for 2D
/// boundaries, with the xy axes for a horizontal plane, and facing up
/// otherwise.
fn plane(
    session: &LoweringSession<'_>,
    id: EntityId,
    curves: &[EntityId],
) -> GeometryResult<Transform> {
    let mut points = Vec::new();
    let mut flat = 0;
    for &curve in curves {
        match witnesses(session, id, curve, 0)? {
            Some(found) => points.extend(found),
            None => flat += 1,
        }
    }
    if flat == curves.len() {
        return Ok(Transform::identity());
    }
    let refuse = |detail: &str| GeometryError::Degenerate {
        entity: id,
        type_name: TYPE.to_owned(),
        detail: detail.to_owned(),
    };
    if flat != 0 {
        return Err(refuse("its boundaries mix 2D and 3D curves"));
    }
    let far_from = |of: &dyn Fn([f64; 3]) -> f64| {
        points
            .iter()
            .copied()
            .max_by(|a, b| of(*a).total_cmp(&of(*b)))
    };
    let origin = points[0];
    let along = far_from(&|p| length(sub(p, origin))).map(|p| sub(p, origin));
    let precision = model_precision_metres(session.model(), session.units())?;
    let Some(x) = along.and_then(unit) else {
        return Err(refuse("its boundary has no extent, so it lies in no plane"));
    };
    let across = |p: [f64; 3]| {
        let offset = sub(p, origin);
        sub(offset, scale(x, dot(offset, x)))
    };
    let widest = far_from(&|p| length(across(p))).map_or([0.0; 3], across);
    let Some(y) = unit(widest).filter(|_| length(widest) > precision) else {
        return Err(refuse(
            "its boundary lies on a line, so it encloses no area",
        ));
    };
    let mut z = cross(x, y);
    if points
        .iter()
        .any(|p| dot(sub(*p, origin), z).abs() > precision)
    {
        return Err(refuse(
            "its boundaries leave their plane by more than the model's Precision",
        ));
    }
    // A horizontal area keeps the coordinates it is written in.
    if z[0].abs().max(z[1].abs()) <= f64::EPSILON {
        return Ok(Transform {
            origin: [0.0, 0.0, origin[2]],
            ..Transform::identity()
        });
    }
    if z[2] < 0.0 {
        z = scale(z, -1.0);
    }
    Ok(Transform {
        basis: [x, cross(z, x), z],
        origin,
    })
}

/// Points of `curve`'s plane in metres that fix it, or `None` for a 2D curve.
fn witnesses(
    session: &LoweringSession<'_>,
    owner: EntityId,
    curve: EntityId,
    depth: usize,
) -> GeometryResult<Option<Vec<[f64; 3]>>> {
    if depth > MAX_DEPTH {
        return Err(GeometryError::ChainTooDeep {
            entity: owner,
            kind: "fill area boundary",
            limit: MAX_DEPTH,
        });
    }
    let metres = |p: [f64; 3]| p.map(|value| session.units().length(value));
    let entity = session.entity(owner, curve)?;
    let kind = entity.type_name.to_ascii_uppercase();
    match kind.as_str() {
        "IFCPOLYLINE" => {
            let points = Polyline::new(curve, entity).points(session.model())?;
            if points.iter().all(|p| p.dimension().is_ok_and(|d| d == 2)) {
                return Ok(None);
            }
            points
                .iter()
                .map(|p| p.coordinates_3d().map(metres))
                .collect::<GeometryResult<Vec<_>>>()
                .map(Some)
        }
        "IFCINDEXEDPOLYCURVE" => {
            match IndexedPolyCurve::new(curve, entity).points(session.model())? {
                CartesianPointList::TwoD(_) => Ok(None),
                CartesianPointList::ThreeD(list) => {
                    Ok(Some(list.coordinates()?.into_iter().map(metres).collect()))
                }
            }
        }
        "IFCCIRCLE" | "IFCELLIPSE" => {
            let position = session.slots(curve)?.req_ref(0, "Position")?;
            let placement = session.entity(curve, position)?;
            if placement.is_type("IFCAXIS2PLACEMENT2D") {
                return Ok(None);
            }
            let frame = axis_placement_transform(session.model(), position, placement)?
                .to_metres(session.units());
            let [x, y, _] = frame.basis;
            Ok(Some(vec![
                frame.origin,
                add(frame.origin, x),
                add(frame.origin, y),
            ]))
        }
        "IFCTRIMMEDCURVE" => {
            let basis = TrimmedCurve::new(curve, entity).basis_curve_ref()?;
            witnesses(session, curve, basis, depth + 1)
        }
        "IFCCOMPOSITECURVE" => {
            let mut points = Vec::new();
            let (mut flat, segments) = (0, CompositeCurve::new(curve, entity).segment_refs()?);
            for &segment in &segments {
                let view = CompositeCurveSegment::new(segment, session.entity(curve, segment)?);
                match witnesses(session, segment, view.parent_curve_ref()?, depth + 1)? {
                    Some(found) => points.extend(found),
                    None => flat += 1,
                }
            }
            if flat == segments.len() {
                Ok(None)
            } else if flat == 0 {
                Ok(Some(points))
            } else {
                Err(GeometryError::Degenerate {
                    entity: curve,
                    type_name: kind,
                    detail: "its segments mix 2D and 3D curves".to_owned(),
                })
            }
        }
        "IFCLINE" => {
            let slots = session.slots(curve)?;
            let point = slots.req_ref(0, "Pnt")?;
            let view =
                crate::resource::point::CartesianPoint::new(point, session.entity(curve, point)?);
            if view.dimension()? == 2 {
                return Ok(None);
            }
            // One point and a direction; the trims are on the line.
            let vector = slots.req_ref(1, "Dir")?;
            let direction = session.slots(vector)?.req_ref(0, "Orientation")?;
            let direction =
                crate::resource::direction::resolve_unit(session.model(), vector, direction)?;
            let point = metres(view.coordinates_3d()?);
            Ok(Some(vec![point, add(point, direction)]))
        }
        _ => {
            // A curve of another family is accepted in 2D, where the plane is
            // known without it.
            let two_d = session
                .slots(curve)?
                .opt(1)
                .and_then(ifc_model::Value::as_list)
                .and_then(|poles| poles.first()?.as_ref_id())
                .and_then(|pole| session.model().get(pole).map(|entity| (pole, entity)))
                .is_some_and(|(pole, entity)| {
                    entity.is_type("IFCCARTESIANPOINT")
                        && crate::resource::point::CartesianPoint::new(pole, entity)
                            .dimension()
                            .is_ok_and(|dimension| dimension == 2)
                });
            if two_d || kind == "IFCOFFSETCURVE2D" {
                Ok(None)
            } else {
                Err(session.unsupported(
                    curve,
                    &kind,
                    "a 3D boundary of a fill area whose plane this curve family does not state",
                ))
            }
        }
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn scale(a: [f64; 3], by: f64) -> [f64; 3] {
    a.map(|value| value * by)
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let length = length(a);
    (length.is_finite() && length > 0.0).then(|| a.map(|value| value / length))
}
