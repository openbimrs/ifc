//! Lower authored IFC open profiles without manufacturing area semantics.

use axiolid_core::{Interval, Vec2};
use axiolid_curve::linear::Polyline2;
use axiolid_curve::Curve2;
use axiolid_model::{
    CurveRelation, CurveSegment, GeometryNode, NodeId, OpenProfile, Transition, TrimSelector,
    TrimmingPreference,
};
use axiolid_profile::{Contour, ProfileSegment};
use ifc_model::{EntityId, Model};

use super::{composite, slot, OPEN_PROFILE};
use crate::error::{GeometryError, GeometryResult};
use crate::input::profile::{describe_profile, open_cross_vertices, ProfileParameters};
use crate::lower::session::LoweringSession;
use crate::slots::Slots;
use crate::transform::Transform;
use crate::units::UnitScale;

/// Append one authored open profile without implying area.
///
/// Admits `IfcArbitraryOpenProfileDef`, whose path is its `Curve`, and the
/// IFC4X3 `IfcOpenCrossProfileDef`, whose path is the polyline its widths and
/// slopes construct (see `input::profile::open_cross` for the convention).
///
/// Area-profile callers deliberately use [`super::lower_profile_node`] instead.
/// This separate entry point prevents an open path from becoming a swept-area
/// input merely because IFC derives both declarations from `IfcProfileDef`.
pub fn lower_open_profile_node(
    session: &mut LoweringSession<'_>,
    id: EntityId,
) -> GeometryResult<NodeId> {
    let frame = Transform::identity();
    if let Some(node) = session.memoized(id, OPEN_PROFILE, frame) {
        return Ok(node);
    }

    let type_name = session.type_name(id)?;
    let path = match type_name.as_str() {
        "IFCARBITRARYOPENPROFILEDEF" => {
            let path_ref = session.slots(id)?.req_ref(slot::OUTER_CURVE, "Curve")?;
            open_path_node(session, path_ref)?
        }
        // The chain has no curve entity of its own: the profile states it as
        // widths and slopes, so the path node is attributed to the profile.
        "IFCOPENCROSSPROFILEDEF" => {
            let path_curve = open_cross_curve2(session.model(), id, session.units())?;
            session.node_for(id, GeometryNode::Curve2(path_curve))?
        }
        _ => {
            return Err(session.unsupported(
                id,
                &type_name,
                "only IfcArbitraryOpenProfileDef and IfcOpenCrossProfileDef have \
                 authored open-path semantics",
            ))
        }
    };
    let node = session.node_for(id, GeometryNode::OpenProfile(OpenProfile::new(path)))?;
    session.memoize(id, OPEN_PROFILE, frame, node);
    Ok(node)
}

/// The exact open polyline an `IfcOpenCrossProfileDef` states.
///
/// The vertices are closed-form sums of the authored widths and slopes, one
/// per tag, so the polyline is the profile exactly. A chain whose last vertex
/// returns onto its first (all widths zero, for instance) is not an open path
/// and is refused, as for an arbitrary open profile.
fn open_cross_curve2(model: &Model, id: EntityId, units: &UnitScale) -> GeometryResult<Curve2> {
    let description = describe_profile(model, units, id)?;
    let ProfileParameters::OpenCross {
        horizontal_widths,
        widths,
        slopes,
        offset_point,
        ..
    } = &description.parameters
    else {
        return Err(GeometryError::Unsupported {
            entity: id,
            type_name: description.type_name,
            detail: "expected an IfcOpenCrossProfileDef description",
        });
    };
    let points: Vec<Vec2> = open_cross_vertices(*horizontal_widths, widths, slopes, *offset_point)
        .into_iter()
        .map(Vec2::from_array)
        .collect();
    if points.iter().any(|point| !point.is_finite()) {
        return Err(GeometryError::Degenerate {
            entity: id,
            type_name: description.type_name,
            detail: "open cross profile vertex is not finite".to_string(),
        });
    }
    if points[0] == *points.last().expect("at least one segment") {
        return Err(GeometryError::Degenerate {
            entity: id,
            type_name: description.type_name,
            detail: "open cross profile chain returns to its start point".to_string(),
        });
    }
    Ok(Curve2::Polyline(Polyline2 {
        points,
        closed: false,
    }))
}

/// The authored path as one node: a polyline or a B-spline as it is, a
/// trimmed curve as the trim of its basis, and a composite as the chain of
/// its pieces (#452).
fn open_path_node(session: &mut LoweringSession<'_>, id: EntityId) -> GeometryResult<NodeId> {
    let segments = open_path(session.model(), id, session.units())?.segments;
    if let [only] = segments.as_slice() {
        if matches!(only.curve, Curve2::Polyline(_) | Curve2::BSpline(_)) && only.same_sense {
            return session.node_for(id, GeometryNode::Curve2(only.curve.clone()));
        }
    }
    let mut pieces = Vec::with_capacity(segments.len());
    for segment in segments {
        let basis = session.node_for(id, GeometryNode::Curve2(segment.curve))?;
        let (from, to) = if segment.same_sense {
            (segment.domain.start, segment.domain.end)
        } else {
            (segment.domain.end, segment.domain.start)
        };
        pieces.push(session.node_for(
            id,
            GeometryNode::CurveRelation(CurveRelation::Trimmed {
                basis,
                start: vec![TrimSelector::Parameter(from)],
                end: vec![TrimSelector::Parameter(to)],
                sense_agreement: segment.same_sense,
                preference: TrimmingPreference::Parameter,
            }),
        )?);
    }
    if let [only] = pieces.as_slice() {
        return Ok(*only);
    }
    let segments = pieces
        .into_iter()
        .map(|curve| CurveSegment {
            curve,
            same_sense: true,
            transition: Transition::Continuous,
        })
        .collect();
    session.node_for(
        id,
        GeometryNode::CurveRelation(CurveRelation::Composite { segments }),
    )
}

/// The pieces of an open path, of an open profile or a centre line, in order:
/// one for a whole `IfcPolyline`.
pub(super) fn open_path(model: &Model, id: EntityId, units: &UnitScale) -> GeometryResult<Contour> {
    let polyline = model
        .get(id)
        .is_none_or(|entity| entity.is_type("IFCPOLYLINE"));
    if polyline {
        open_polyline_path(model, id, units)
    } else {
        composite::open_segments(model, id, units).map(Contour::new)
    }
}

/// Read an open polyline path, of an open profile or a centre line.
///
/// Deliberately not `curve_to_contour`: that reader closes the ring by wrapping
/// the last point back to the first and demands three distinct points. A centre
/// line is open, so closing it would add a segment the source never stated and
/// turn a two-point straight bar into a degenerate zero-area triangle.
fn open_polyline_path(model: &Model, id: EntityId, units: &UnitScale) -> GeometryResult<Contour> {
    let entity = model.get(id).ok_or(GeometryError::MissingEntity {
        referrer: id,
        missing: id,
    })?;
    if !entity.is_type("IFCPOLYLINE") {
        return Err(GeometryError::Unsupported {
            entity: id,
            type_name: entity.type_name.to_ascii_uppercase(),
            detail: "expected an IfcPolyline",
        });
    }

    let slots = Slots::new(id, entity);
    let mut points = Vec::new();
    for point_id in slots.req_ref_list(0, "Points")? {
        let point = model.get(point_id).ok_or(GeometryError::MissingEntity {
            referrer: id,
            missing: point_id,
        })?;
        let coordinates = Slots::new(point_id, point).req_f64_list(0, "Coordinates")?;
        if coordinates.len() < 2 {
            return Err(GeometryError::Degenerate {
                entity: point_id,
                type_name: point.type_name.to_string(),
                detail: "open profile path point is not at least 2D".to_string(),
            });
        }
        points.push(Vec2::new(
            units.length(coordinates[0]),
            units.length(coordinates[1]),
        ));
    }
    if points.len() < 2 {
        return Err(slots.degenerate("open profile path has fewer than 2 points"));
    }
    // Axiolid's neutral OpenProfile contract rejects exact closure. A near-gap
    // remains authored-open; introducing a tolerance here would invent topology.
    if points[0] == *points.last().expect("length checked") {
        return Err(slots.degenerate("open profile path is geometrically closed"));
    }

    // One polyline segment carries the whole open path. Splitting it into
    // per-edge lines here would only add joins the kernel must re-derive.
    let last = (points.len() - 1) as f64;
    Ok(Contour::new(vec![ProfileSegment {
        curve: Curve2::Polyline(Polyline2 {
            points,
            closed: false,
        }),
        domain: Interval::new(0.0, last),
        same_sense: true,
    }]))
}
