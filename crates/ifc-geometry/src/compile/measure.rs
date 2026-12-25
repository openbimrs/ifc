//! Volume, areas and bounds of a product's Body (#470).
//!
//! A takeoff the file does not state: IFC's own quantities (`IfcElementQuantity`)
//! are what an author wrote, these are what the geometry encloses. The
//! arithmetic is Axiolid's (ADR 0004); this module lowers the Body, picks the
//! better of its two representations and says which it was.
//!
//! # Exact or tessellated
//!
//! Volume and surface area are integrated over the exact B-rep when the exact
//! compiler builds one of the whole Body: extrusions, revolutions, primitives,
//! their booleans and clips. Otherwise they are the mesh's. The footprint and the
//! bounds always come from the mesh, as nothing projects an exact body.
//!
//! [`Measured::deviation`] is how far, in metres, the measured surface may lie
//! from the authored one. It bounds a distance and not the measure itself: as
//! a rule of thumb a volume is off by at most about the surface area times it.
//! A footprint has none where a boolean takes in a ball, a ring or several
//! round parts, for which certifying one takes seconds.
//!
//! # What a measure means
//!
//! - **Volume** is what the boundary encloses. Items of one Body that overlap
//!   are counted once each; a union would need a boolean the file does not
//!   ask for. A shape the file does not declare a solid has none;
//!   [`NoVolume::NotASolid`] says what it encloses if it happens to close.
//! - **Surface area** is that of all faces, those inside of overlapping items
//!   too.
//! - **Footprint** is the area of the shape seen from above in world
//!   coordinates, holes left out: the projection along Z of everything in the
//!   Body, overhangs included. It is not the area the product stands on.

use std::collections::HashMap;

use axiolid_contracts::ExecutionOptions;
use axiolid_core::{Aabb, PlaneFrame, Point3, Tolerance, Vec3};
use axiolid_curve::Curve2;
use axiolid_mesh::TriMesh;
use axiolid_mesh_compile::ReferenceExactCompiler;
use axiolid_mesh_compile_contract::{MeshClosure, MeshCompiler};
use axiolid_model::{GeometryNode, SolidOperation};
use axiolid_primitive::Primitive;
use axiolid_profile::Profile;
use ifc_model::{EntityId, Model};

use super::{attribute_net_refusal, bounds, default_backend, refused};
use crate::error::{GeometryError, GeometryResult};
use crate::input::context_selector::ContextSelector;
use crate::lower::{
    lower_product_net_with, lower_product_representation, LayerBody, LoweredGeometry,
    LoweringSession, RepresentationPurpose,
};
use crate::units;

/// What a volume or area was measured on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MeasureSource {
    /// The exact boundary representation.
    Exact,
    /// The compiled triangles.
    Tessellated,
}

/// A measure and how good it is.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Measured {
    /// The value, in square or cubic metres.
    pub value: f64,
    /// What it was measured on.
    pub source: MeasureSource,
    /// The certified distance in metres within which the authored surface
    /// lies of what was measured; `None` when none is certified.
    pub deviation: Option<f64>,
}

/// Why a Body has no volume.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum NoVolume {
    /// The file does not declare a solid: a surface model, or a face set
    /// whose `Closed` is false or, as many exporters leave it, unset.
    NotASolid {
        /// What its triangles enclose, when they happen to close: the volume
        /// if the caller knows better than the file.
        enclosed: Option<Measured>,
    },
    /// It is a solid whose compiled boundary does not close, or encloses
    /// nothing.
    NotClosed,
}

/// The measures of one product's Body, in metres.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ProductMeasures {
    /// The enclosed volume.
    pub volume: Result<Measured, NoVolume>,
    /// The area of its surface.
    pub surface_area: Measured,
    /// The area of its projection along world Z; see the module docs.
    pub footprint_area: Measured,
    /// Its axis-aligned bounds in world coordinates.
    pub bounds: Aabb,
    /// The openings subtracted, in ascending id; empty for a gross Body.
    pub openings: Vec<EntityId>,
}

/// Measure `product`'s Body, gross or net of its openings; `Ok(None)` when it
/// has none.
///
/// The mesh is compiled within `tolerance`.
///
/// # Errors
///
/// As [`compile_product_mesh`](super::compile_product_mesh) and, for a net
/// Body, [`compile_product_mesh_net`](super::compile_product_mesh_net);
/// [`GeometryError::Degenerate`] when the Body has no finite extent or its
/// projection cannot be formed.
pub fn measure_product(
    model: &Model,
    product: EntityId,
    body: LayerBody,
    tolerance: Tolerance,
) -> GeometryResult<Option<ProductMeasures>> {
    measure(model, product, body, None, tolerance)
}

/// [`measure_product`] on the Body in the contexts `contexts` asks for
/// (#457); `Ok(None)` when it has none in any of them.
///
/// # Errors
///
/// As [`measure_product`].
pub fn measure_product_in_contexts(
    model: &Model,
    product: EntityId,
    body: LayerBody,
    contexts: &ContextSelector,
    tolerance: Tolerance,
) -> GeometryResult<Option<ProductMeasures>> {
    measure(model, product, body, Some(contexts), tolerance)
}

fn measure(
    model: &Model,
    product: EntityId,
    body: LayerBody,
    contexts: Option<&ContextSelector>,
    tolerance: Tolerance,
) -> GeometryResult<Option<ProductMeasures>> {
    let scale = units::resolve(model)?;
    let mut session = LoweringSession::new(model, &scale);
    if let Some(contexts) = contexts {
        session = session.with_contexts(contexts);
    }
    let (root, net) = match body {
        LayerBody::Net(options) => {
            let Some(net) = lower_product_net_with(&mut session, product, options)? else {
                return Ok(None);
            };
            (net.root, Some(net))
        }
        LayerBody::Gross => {
            let purpose = RepresentationPurpose::Body;
            let Some(root) = lower_product_representation(&mut session, product, purpose)? else {
                return Ok(None);
            };
            (root, None)
        }
    };
    let lowered = session.finish(root)?;
    let options = ExecutionOptions::new(tolerance);
    let backend = default_backend();
    let compiled = if is_costly_to_bound(&lowered) {
        backend
            .compile_mesh_reported(&lowered.graph, lowered.root, &options)
            .map(|outcome| (outcome, None))
    } else {
        backend
            .compile_mesh_with_deviation(&lowered.graph, lowered.root, &options)
            .map(|(outcome, report)| (outcome, report.bound))
    };
    let (outcome, bound) = compiled.map_err(|error| match &net {
        Some(net) => attribute_net_refusal(&backend, &lowered, net, &options, product, error),
        None => refused(product, error, &lowered.provenance),
    })?;

    let degenerate = |detail: String| GeometryError::Degenerate {
        entity: product,
        type_name: model
            .get(product)
            .map_or_else(String::new, |entity| entity.type_name.to_string()),
        detail,
    };
    let mesh = &outcome.mesh;
    let bounds = bounds::triangles(mesh);
    if bounds.is_empty() || !bounds.is_finite() {
        return Err(degenerate("body has no finite extent to measure".into()));
    }
    let tessellated = |value| Measured {
        value,
        source: MeasureSource::Tessellated,
        deviation: bound,
    };
    let footprint_area = footprint(mesh, tolerance)
        .map_err(|error| degenerate(format!("body cannot be projected: {error:?}")))?
        .map(tessellated)
        .ok_or_else(|| degenerate("body is too finely faceted to be projected".to_owned()))?;

    let solid = outcome.closure == MeshClosure::Solid;
    let exact = solid
        .then(|| {
            let (body, report) = ReferenceExactCompiler::new()
                .compile_exact_with_report(&lowered.graph, lowered.root, &options)
                .ok()?;
            let measured = axiolid_measure::exact_properties(&body, tolerance).ok()?;
            // Zero where no boolean ran.
            let deviation = Some(report.linear().max(report.rounding_floor()));
            Some((measured, deviation))
        })
        .flatten();
    // Either way round: the orientation of a boundary is the exporter's.
    let enclosed = axiolid_measure::cycle_volume_properties(&joined(mesh), Tolerance::ZERO)
        .ok()
        .map(|found| tessellated(found.signed_volume.abs()));
    // Two ways to one volume. When they are further apart than the triangles
    // stray from the boundary, the exact one is not to be trusted: a wrong
    // boolean once doubled a volume without an error (axiolid/kernel#137).
    let exact = exact.filter(|(measured, _)| {
        enclosed.as_ref().is_none_or(|mesh| {
            // Without a certified distance, the one asked for.
            let within = mesh.deviation.unwrap_or(tolerance.linear());
            agree(
                measured.signed_volume.abs(),
                mesh.value,
                within,
                area(&outcome.mesh),
            )
        })
    });
    let (volume, surface_area) = match exact {
        Some((measured, deviation)) => {
            let exactly = |value: f64| Measured {
                value,
                source: MeasureSource::Exact,
                deviation,
            };
            (
                Ok(exactly(measured.signed_volume.abs())),
                exactly(measured.area),
            )
        }
        None => (
            match (enclosed, solid) {
                (Some(volume), true) => Ok(volume),
                (None, true) => Err(NoVolume::NotClosed),
                (enclosed, false) => Err(NoVolume::NotASolid { enclosed }),
            },
            tessellated(area(mesh)),
        ),
    };
    Ok(Some(ProductMeasures {
        volume,
        surface_area,
        footprint_area,
        bounds,
        openings: net.map_or_else(Vec::new, |net| net.openings()),
    }))
}

/// Whether an exact volume is one the triangles allow: they lie within their
/// deviation of the boundary, so the volumes differ by a layer of that
/// thickness over the surface at most. Twice that leaves room for the surface
/// being curved, and a millionth for rounding.
fn agree(exact: f64, mesh: f64, deviation: f64, area: f64) -> bool {
    (exact - mesh).abs() <= 2.0 * deviation * area + 1e-6 * mesh
}

/// Whether bounding the mesh's distance takes seconds: in a boolean it is
/// bounded face by curved face, hundreds of times as long as the mesh takes
/// (axiolid/kernel#563). One round hole takes a fraction of a second. The
/// volume of such a body is exact without the bound; its footprint then has
/// no certified distance.
fn is_costly_to_bound(lowered: &LoweredGeometry) -> bool {
    use GeometryNode::{Primitive as Shape, SolidOperation as Operation};
    let graph = &lowered.graph;
    let round = |profile| match graph.get(profile) {
        Some(GeometryNode::Profile(profile)) => is_round(profile),
        _ => false,
    };
    let (mut boolean, mut curved) = (false, 0);
    for (_, node) in graph.reachable(&[lowered.root]) {
        curved += match node {
            Operation(SolidOperation::Boolean { .. }) => {
                boolean = true;
                0
            }
            Shape(Primitive::Sphere { .. } | Primitive::Torus { .. })
            | Operation(
                SolidOperation::Revolution { .. }
                | SolidOperation::TaperedRevolution { .. }
                | SolidOperation::SweptDisk { .. }
                | SolidOperation::FixedReferenceSweep { .. }
                | SolidOperation::SurfaceCurveSweep { .. },
            ) => 2,
            Shape(Primitive::Cylinder { .. } | Primitive::Cone { .. }) => 1,
            Operation(
                SolidOperation::Extrusion { profile, .. }
                | SolidOperation::TaperedExtrusion {
                    start_profile: profile,
                    ..
                },
            ) if round(*profile) => 1,
            _ => 0,
        };
    }
    boolean && curved > 1
}

fn is_round(profile: &Profile) -> bool {
    match profile {
        Profile::Circle(_) | Profile::Ellipse(_) => true,
        Profile::Contour(contour) => std::iter::once(&contour.outer)
            .chain(&contour.holes)
            .flat_map(|contour| &contour.segments)
            .any(|segment| !matches!(segment.curve, Curve2::Line(_) | Curve2::Polyline(_))),
        Profile::Derived { basis, .. } => is_round(basis),
        Profile::Composite(profiles) => profiles.iter().any(is_round),
        _ => false,
    }
}

/// `mesh` with every vertex of the same coordinates once. Exporters repeat a
/// vertex for each face to give it that face's normal, and no edge of such a
/// mesh is shared; no point moves here, so neither does the volume.
fn joined(mesh: &TriMesh) -> TriMesh {
    let mut joined = mesh.clone();
    joined.positions.clear();
    let mut places: HashMap<[u64; 3], u32> = HashMap::with_capacity(mesh.positions.len());
    let index: Vec<u32> = mesh
        .positions
        .iter()
        .map(|p| {
            // `+ 0.0` turns a negative zero into zero.
            let key = [p.x, p.y, p.z].map(|value| (value + 0.0).to_bits());
            *places.entry(key).or_insert_with(|| {
                joined.positions.push(*p);
                u32::try_from(joined.positions.len() - 1).unwrap_or(u32::MAX)
            })
        })
        .collect();
    for corner in &mut joined.indices {
        *corner = index[*corner as usize];
    }
    joined
}

/// The summed area of the triangles. `axiolid_measure::surface_properties`
/// refuses a mesh with a triangle of no area, which adds nothing here.
fn area(mesh: &TriMesh) -> f64 {
    let (triangles, _) = mesh.indices.as_chunks::<3>();
    triangles
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|index| mesh.positions[index as usize]);
            (b - a).cross(c - a).length() / 2.0
        })
        .sum()
}

/// The area `mesh` covers seen along Z; `None` when its triangles are too small
/// for the projection to take them all in.
fn footprint(
    mesh: &TriMesh,
    tolerance: Tolerance,
) -> Result<Option<f64>, axiolid_project::ProjectionError> {
    // About a vertex: a national grid's coordinates leave the overlay no
    // digits for the shape.
    let base = mesh.positions.first().copied().unwrap_or(Point3::ZERO);
    let mut local = mesh.clone();
    for position in &mut local.positions {
        *position = Point3::ZERO + (*position - base);
    }
    let plan = PlaneFrame::new(Point3::ZERO, Vec3::X, Vec3::Y, Tolerance::MILLIMETRE)
        .expect("the world axes are orthonormal");
    // Three things go wrong at the tolerance asked for. A triangle seen nearly
    // edge-on has corners nearer than it, and the whole mesh is refused for
    // it, as a horizontal pipe is (axiolid/kernel#564). A triangle of less
    // than its square is left out, which loses the whole of a small, finely
    // faceted part. And edges of the outline shorter than it are merged, which
    // cuts the corners of a fine circle. All pass at a finer one; how fine
    // depends on the narrowest triangle, so the first that takes in everything
    // counts.
    let mut refusal = None;
    for finer in [1e-3, 1e-4, 1e-5, 1e-6] {
        let Ok(fine) = Tolerance::new(tolerance.linear() * finer, tolerance.angular()) else {
            continue;
        };
        match axiolid_project::project_mesh(&local, plan, fine) {
            Ok(found) => {
                let area = axiolid_overlay::total_area(&found.polygons);
                let lost = left_out(&local, fine);
                // Rounding gives a triangle seen exactly edge-on some area.
                if lost <= 1e-4 * area || lost <= f64::EPSILON {
                    return Ok(Some(area));
                }
            }
            Err(error) => refusal = Some(error),
        }
    }
    refusal.map_or(Ok(None), Err)
}

/// The plan area of the triangles `axiolid_project::project_mesh` leaves out
/// for being smaller than the tolerance squared; it only counts them.
fn left_out(mesh: &TriMesh, tolerance: Tolerance) -> f64 {
    let (triangles, _) = mesh.indices.as_chunks::<3>();
    triangles
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|index| mesh.positions[index as usize]);
            (b - a).cross(c - a).z.abs() / 2.0
        })
        .filter(|area| *area <= tolerance.linear().powi(2))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exact_volume_the_triangles_rule_out_is_not_used() {
        // The half ring of axiolid/kernel#137, a surface of about 60.
        assert!(agree(6.0319, 6.0307, 1e-4, 60.0));
        assert!(!agree(12.8177, 6.0307, 1e-4, 60.0));
    }
}
