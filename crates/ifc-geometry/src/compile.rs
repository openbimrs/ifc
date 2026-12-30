//! Mesh compilation: run the lowered DAG through a geometry backend.
//!
//! Gated behind the opt-in `compile` feature. ADR 0004 keeps this crate a
//! bridge, and compilation is the one narrow exception: it selects an
//! execution provider and a memory budget, which are application policy
//! rather than properties of the file. Nothing here is reachable in a
//! default build.
//!
//! The bridge still implements no geometry. It calls a compiler that
//! already exists and translates the refusal into IFC terms.
//!
//! # Bringing your own kernel
//!
//! Every entry point is generic over [`MeshCompiler`], so a caller may bring
//! CGAL, OCCT, a GPU tessellator, or a research prototype without forking
//! this crate. Two granularities are supported:
//!
//! * **Whole-kernel.** Implement [`MeshCompiler`] over your own engine and
//!   pass it to [`compile_product_mesh_with`]. Enable `compile` alone and
//!   none of the reference execution path is even linked.
//! * **Per-area.** Keep the reference compiler's traversal and swap only the
//!   area a kernel does well, e.g. `ReferenceMeshCompiler::new(MyBoolean)`
//!   to replace boolean evaluation while retaining everything else. That
//!   needs the `compile-reference-backend` feature for the traversal.
//!
//! Selection is the application's, never the file's: two backends given the
//! same model must agree on what the file means, so choosing between them is
//! a question of speed, robustness, or licence -- which is why this module
//! refuses to pick for you beyond the documented default.
//!
//! # Comparing backends
//!
//! Because the backend is a parameter, comparing two kernels over one corpus
//! is a loop. The `backend_compare` example ([source][backend-compare], #31)
//! is that loop, written as a caller would: it compiles a fixed corpus of
//! committed fixtures through the reference backend and through a small
//! [`MeshCompiler`] defined in the example itself, prints wall time and mesh
//! size per fixture keyed by `BackendId`, and checks that the two agree on
//! volume, area and bounding box, listing every divergence and every
//! refusal. Its own backend builds under `compile` alone. The timings carry
//! their method and are not a cross-kernel performance claim.
//!
//! ```text
//! cargo run --release -p ifc-geometry --features compile-reference-backend \
//!     --example backend_compare
//! ```
//!
//! [backend-compare]: https://github.com/openbimrs/ifc/tree/main/crates/ifc-geometry/examples/backend_compare

mod bounds;
mod directrix;
mod finest;
mod instances;
mod items;
#[cfg(any(feature = "measure", feature = "section"))]
mod joined;
mod layers;
#[cfg(feature = "measure")]
mod measure;
mod outline;
mod output;
#[cfg(feature = "section")]
mod section;
mod window;

#[cfg(feature = "compile-reference-backend")]
pub use directrix::compile_sweep_directrix;
pub use directrix::compile_sweep_directrix_with;
#[cfg(feature = "compile-reference-backend")]
pub use instances::compile_instanced_bodies;
pub use instances::{
    compile_instanced_bodies_with, BodyInstance, InstanceSource, InstancedBodies, InstancedBody,
};
#[cfg(feature = "compile-reference-backend")]
pub use items::{compile_product_item_meshes, compile_product_item_meshes_net};
pub use items::{
    compile_product_item_meshes_net_with, compile_product_item_meshes_with, ItemMesh, ItemNetMeshes,
};
#[cfg(feature = "compile-reference-backend")]
pub use layers::compile_product_layer_meshes;
pub use layers::{compile_product_layer_meshes_with, LayerMesh, LayerMeshes};
#[cfg(feature = "measure")]
pub use measure::{
    measure_product, measure_product_in_contexts, MeasureSource, Measured, NoVolume,
    ProductMeasures,
};
#[cfg(feature = "compile-reference-backend")]
pub use outline::compile_profile_outline;
pub use outline::{compile_profile_outline_with, SampledArc, SampledProfileOutline, SampledRing};
#[cfg(feature = "compile-reference-backend")]
pub use output::{compile_product_curves, compile_product_mesh_for, compile_product_polylines};
pub use output::{
    compile_product_curves_with, compile_product_mesh_for_with, compile_product_polylines_with,
    ChordDeviation, CompiledFillArea, CompiledPolyline, MeshClosure, NonCurveItem, Point3,
    PolylineCompiler, ProductPolylines, SkippedItem,
};
#[cfg(feature = "section")]
pub use section::{section_product, ProductSection, SectionPlane, SectionRegion};
pub use window::SeamWindowRefusal;

/// The tolerance every entry point takes and the mesh it returns,
/// re-exported so a caller that names no `axiolid-*` crate -- the
/// `openbim-ifc` facade and the language bindings above it (ADR 0004,
/// #328) -- can call them and read the result.
pub use axiolid_core::Tolerance;
pub use axiolid_mesh::TriMesh;

use axiolid_contracts::ExecutionOptions;
use axiolid_core::Aabb;
use axiolid_mesh_compile_contract::MeshCompiler;
use axiolid_model::NodeId;
use ifc_model::{EntityId, Model};

use finest::Finest;

use crate::error::{GeometryError, GeometryResult};
use crate::input::context_selector::ContextSelector;
use crate::lower::context::lower_product_representation_in;
use crate::lower::{
    lower_product_net_with, lower_product_representation, LayerBody, LoweringSession, NetLowering,
    NetOptions, RepresentationPurpose,
};
use crate::transform::Transform;
use crate::units;

#[cfg(feature = "compile-reference-backend")]
use axiolid_mesh_boolean_boolmesh::BoolmeshBoolean;
#[cfg(feature = "compile-reference-backend")]
use axiolid_mesh_compile::ReferenceMeshCompiler;

/// The backend used when a caller expresses no preference.
///
/// Named and returned rather than constructed inline so a caller can ask
/// what the default *is* -- to log it beside a benchmark, or to compare
/// against it -- without hard-coding the same type this module does.
#[cfg(feature = "compile-reference-backend")]
#[must_use]
pub fn default_backend() -> ReferenceMeshCompiler<BoolmeshBoolean> {
    ReferenceMeshCompiler::new(BoolmeshBoolean)
}

/// Compile one product's body representation into triangles.
///
/// Uses [`default_backend`]. Call [`compile_product_mesh_with`] to supply
/// your own.
///
/// Returns `Ok(None)` when the product has no body representation at all,
/// which is ordinary -- a spatial container or an annotation-only product is
/// not an error.
///
/// # Tolerance
///
/// Lowering converts every length to metres, and the backend reads tolerance
/// in the model's current length unit, so [`Tolerance::MILLIMETRE`] (1e-3) is
/// a millimetre here regardless of what the file declared. Deriving a
/// tolerance from the file's unit scale would double-apply the conversion.
///
/// It is how far the mesh may stray from a curved surface, not the size of the
/// smallest detail: points of an outline are one only within a micrometre, or
/// within as much more as it takes to join an outline the file leaves open.
///
/// # Errors
///
/// Returns [`GeometryError::CompilationRefused`] when the backend cannot
/// produce a mesh, and any lowering error the representation raises first.
#[cfg(feature = "compile-reference-backend")]
pub fn compile_product_mesh(
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<TriMesh>> {
    compile_product_mesh_with(&default_backend(), model, product, tolerance)
}

/// Compile one product's body representation with a caller-supplied backend.
///
/// The backend is borrowed, so one instance serves a whole run: building a
/// compiler per product would discard whatever caches or device handles an
/// implementation holds.
///
/// # Errors
///
/// Returns [`GeometryError::CompilationRefused`] when the backend cannot
/// produce a mesh, and any lowering error the representation raises first.
///
/// # Examples
///
/// Swapping only boolean evaluation, keeping the reference traversal:
///
/// ```no_run
/// # #[cfg(feature = "compile-reference-backend")] {
/// # use axiolid_core::Tolerance;
/// # use axiolid_mesh_boolean_boolmesh::BoolmeshBoolean;
/// # use axiolid_mesh_compile::ReferenceMeshCompiler;
/// # use ifc_geometry::compile::compile_product_mesh_with;
/// # use ifc_model::{EntityId, Model};
/// # fn run(model: &Model, product: EntityId) -> Result<(), Box<dyn std::error::Error>> {
/// let backend = ReferenceMeshCompiler::new(BoolmeshBoolean);
/// let mesh = compile_product_mesh_with(&backend, model, product, Tolerance::MILLIMETRE)?;
/// # let _ = mesh;
/// # Ok(())
/// # }
/// # }
/// ```
pub fn compile_product_mesh_with<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<TriMesh>> {
    let scale = units::resolve(model)?;
    let mut session = LoweringSession::new(model, &scale);
    let Some(root) =
        lower_product_representation(&mut session, product, RepresentationPurpose::Body)?
    else {
        return Ok(None);
    };
    let lowered = session.finish(root)?;

    let backend = &Finest(backend);
    let options = ExecutionOptions::new(tolerance);
    backend
        .compile_mesh(&lowered.graph, lowered.root, &options)
        .map(Some)
        .map_err(|error| refused(product, error, &lowered.provenance))
}

/// A compiled mesh and whether it bounds a solid.
///
/// IFC distinguishes solids (`IfcFacetedBrep`, `IfcExtrudedAreaSolid`,
/// `IfcPolygonalFaceSet` with `Closed`) from surface models
/// (`IfcShellBasedSurfaceModel`, `IfcFaceBasedSurfaceModel`), and a surface
/// model has an area but no volume -- even when its shells happen to close.
/// A bare `TriMesh` cannot say which one it is, so a caller summing a
/// divergence volume over every compiled product silently reports a volume
/// for surfaces. `closure` carries the backend's answer instead.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct CompiledMesh {
    /// The triangles.
    pub mesh: TriMesh,
    /// [`MeshClosure::Solid`] when the mesh bounds a volume the file
    /// declared, [`MeshClosure::Surface`] for a surface model, and
    /// [`MeshClosure::Unknown`] when the backend does not report it.
    pub closure: MeshClosure,
}

impl CompiledMesh {
    /// The mesh, only when it bounds a declared solid.
    ///
    /// Use this, not `mesh`, before measuring a volume or feeding a boolean.
    ///
    /// # Errors
    ///
    /// [`GeometryError::NotASolid`] naming `product` for a surface model, and
    /// for a backend that does not report closure: an unknown closure is not
    /// evidence of a solid.
    pub fn solid_mesh(&self, product: EntityId) -> GeometryResult<&TriMesh> {
        match self.closure {
            MeshClosure::Solid => Ok(&self.mesh),
            closure => Err(GeometryError::NotASolid {
                entity: product,
                closure,
            }),
        }
    }
}

/// Compile one product's body and report whether it bounds a solid.
///
/// Uses [`default_backend`]; [`compile_product_mesh_reported_with`] takes
/// your own. Same triangles as [`compile_product_mesh`], plus the closure a
/// volume reader needs (axiolid/kernel#161).
///
/// # Errors
///
/// As [`compile_product_mesh`].
#[cfg(feature = "compile-reference-backend")]
pub fn compile_product_mesh_reported(
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<CompiledMesh>> {
    compile_product_mesh_reported_with(&default_backend(), model, product, tolerance)
}

/// Compile one product's body with a caller-supplied backend and report
/// whether it bounds a solid.
///
/// A backend that does not override `MeshCompiler::compile_mesh_reported`
/// reports [`MeshClosure::Unknown`], which [`CompiledMesh::solid_mesh`]
/// refuses. That is deliberate: a volume needs evidence, not a default.
///
/// # Errors
///
/// As [`compile_product_mesh_with`].
pub fn compile_product_mesh_reported_with<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<CompiledMesh>> {
    let scale = units::resolve(model)?;
    let mut session = LoweringSession::new(model, &scale);
    let Some(root) =
        lower_product_representation(&mut session, product, RepresentationPurpose::Body)?
    else {
        return Ok(None);
    };
    let lowered = session.finish(root)?;

    let backend = &Finest(backend);
    let options = ExecutionOptions::new(tolerance);
    backend
        .compile_mesh_reported(&lowered.graph, lowered.root, &options)
        .map(|outcome| {
            Some(CompiledMesh {
                closure: outcome.closure,
                mesh: outcome.mesh,
            })
        })
        .map_err(|error| refused(product, error, &lowered.provenance))
}

/// A product's NET mesh and the openings removed to produce it.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct NetMesh {
    /// The Body with every voiding opening subtracted.
    pub mesh: TriMesh,
    /// The openings subtracted, in ascending id. Empty when none void it.
    pub openings: Vec<EntityId>,
    /// The openings the Body already carries, in ascending id. Always empty
    /// unless [`compile_product_mesh_net_with_options`] was asked to take
    /// them as applied.
    pub taken_as_applied: Vec<EntityId>,
    /// Whether `mesh` bounds a solid. A net body is [`MeshClosure::Solid`]
    /// whenever a subtraction ran, since a boolean refuses a surface operand;
    /// a host with no openings keeps whatever its gross body reported.
    pub closure: MeshClosure,
}

/// Compile one product's Body with every voiding opening subtracted (#44).
///
/// Uses [`default_backend`]; [`compile_product_mesh_net_with`] takes your own.
/// [`compile_product_mesh`] stays the gross body: quantity takeoff wants
/// gross, clearance and ratio checks want net, so neither replaces the other.
///
/// # Errors
///
/// [`GeometryError::OpeningNotSubtracted`] naming the opening when one cannot
/// be removed. The gross body is never returned in place of the net one.
#[cfg(feature = "compile-reference-backend")]
pub fn compile_product_mesh_net(
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<NetMesh>> {
    compile_product_mesh_net_with(&default_backend(), model, product, tolerance)
}

/// Compile one product's net Body with a caller-supplied backend.
///
/// # Cost
///
/// The success path compiles the net graph once; the backend's own cache
/// shares the host and opening meshes across the chain. Only a refusal pays
/// more: the host is compiled alone, then the chain one subtraction at a
/// time, to name the opening at fault. That is a
/// diagnostic pass on a path that has already failed, so it trades time for a
/// precise error rather than slowing every successful call.
///
/// # Errors
///
/// A refusal the host's gross body alone would raise stays
/// [`GeometryError::CompilationRefused`] on the host. A refusal that only an
/// opening explains is [`GeometryError::OpeningNotSubtracted`] naming it.
pub fn compile_product_mesh_net_with<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<NetMesh>> {
    compile_product_mesh_net_with_options(backend, model, product, NetOptions::default(), tolerance)
}

/// [`compile_product_mesh_net_with`] with explicit [`NetOptions`]: what to do
/// with an opening that has only a `Reference` representation (#351).
///
/// # Errors
///
/// As [`compile_product_mesh_net_with`].
pub fn compile_product_mesh_net_with_options<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    options: NetOptions,
    tolerance: Tolerance,
) -> GeometryResult<Option<NetMesh>> {
    net_mesh(backend, model, product, options, None, tolerance)
}

/// The surfaces and solids of one product's representation in the contexts
/// `contexts` asks for (#457), gross or net of its openings.
///
/// With [`LayerBody::Gross`] as [`compile_product_mesh_for_with`]; with
/// [`LayerBody::Net`], which is of the Body whatever `purpose` says, as
/// [`compile_product_mesh_net_with_options`], an opening without a Body in
/// those contexts being taken by the default choice. `Ok(None)` when the
/// product has no such representation in any of them.
///
/// # Errors
///
/// As those functions.
pub fn compile_product_mesh_in_contexts_with<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    purpose: RepresentationPurpose,
    body: LayerBody,
    contexts: &ContextSelector,
    tolerance: Tolerance,
) -> GeometryResult<Option<NetMesh>> {
    match body {
        LayerBody::Net(options) => {
            net_mesh(backend, model, product, options, Some(contexts), tolerance)
        }
        LayerBody::Gross => {
            let gross =
                output::purpose_mesh(backend, model, product, purpose, Some(contexts), tolerance)?;
            Ok(gross.map(|gross| NetMesh {
                mesh: gross.mesh,
                openings: Vec::new(),
                taken_as_applied: Vec::new(),
                closure: gross.closure,
            }))
        }
    }
}

fn net_mesh<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    options: NetOptions,
    contexts: Option<&ContextSelector>,
    tolerance: Tolerance,
) -> GeometryResult<Option<NetMesh>> {
    let scale = units::resolve(model)?;
    let mut session = LoweringSession::new(model, &scale);
    if let Some(contexts) = contexts {
        session = session.with_contexts(contexts);
    }
    let Some(net) = lower_product_net_with(&mut session, product, options)? else {
        return Ok(None);
    };
    let openings = net.openings();
    let taken_as_applied = net.taken_as_applied.iter().map(|a| a.opening).collect();
    let lowered = session.finish(net.root)?;
    let backend = &Finest(backend);
    let options = ExecutionOptions::new(tolerance);

    match backend.compile_mesh_reported(&lowered.graph, lowered.root, &options) {
        Ok(outcome) => Ok(Some(NetMesh {
            closure: outcome.closure,
            mesh: outcome.mesh,
            openings,
            taken_as_applied,
        })),
        Err(error) => Err(attribute_net_refusal(
            backend, &lowered, &net, &options, product, error,
        )),
    }
}

/// Find the part of a net graph the backend cannot compile, and name it.
///
/// Order matters: a broken host would fail every step, so it is checked
/// first; then the chain is walked to the first step the kernel refuses. If
/// every step compiles alone, the refusal is reported on the host,
/// unattributed, rather than guessed.
fn attribute_net_refusal<B: MeshCompiler>(
    backend: &B,
    lowered: &crate::lower::LoweredGeometry,
    net: &NetLowering,
    options: &ExecutionOptions,
    product: EntityId,
    original: axiolid_contracts::GeomError,
) -> GeometryError {
    let (graph, provenance) = (&lowered.graph, &lowered.provenance);
    if let Err(error) = backend.compile_mesh(graph, net.gross, options) {
        return refused(product, error, provenance);
    }
    let blame = |opening: EntityId, error| GeometryError::OpeningNotSubtracted {
        host: product,
        opening,
        cause: Box::new(refused(opening, error, provenance)),
    };
    // Step k's graph holds the host, bodies 1..=k and subtractions 1..=k, so
    // the first failing step is the first opening whose body OR whose cut the
    // backend refuses. No separate per-body pass is needed.
    for step in &net.subtractions {
        if let Err(error) = backend.compile_mesh(graph, step.result, options) {
            return blame(step.opening, error);
        }
    }
    refused(product, original, provenance)
}

/// How a product's bounds were obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BoundsSource {
    /// Read off the exact lowered geometry without tessellating, so the box
    /// is the shape's: every leaf was a mesh, an authored bounding box, a
    /// CSG primitive, or an extrusion or revolution of a profile made of
    /// lines, circles and ellipses, alone or in a union.
    Exact,
    /// Taken from the compiled mesh. Exact for planar geometry; for curved
    /// geometry the mesh's vertices lie on the surface and chords cut
    /// inside it, so the box can fall short of the true surface by up to
    /// the compile tolerance.
    Tessellated,
}

/// A product's axis-aligned bounds in metres, in world coordinates or, from
/// [`product_local_bounds`], in the product's own frame.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ProductBounds {
    /// The box, after placement.
    pub aabb: Aabb,
    /// Whether it came from the exact graph or a compiled mesh.
    pub source: BoundsSource,
}

/// The world-space axis-aligned bounding box of one product's body.
///
/// Uses [`default_backend`] for the tessellated fallback; see
/// [`product_bounds_with`].
///
/// # Errors
///
/// As [`product_bounds_with`].
#[cfg(feature = "compile-reference-backend")]
pub fn product_bounds(
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<ProductBounds>> {
    product_bounds_with(&default_backend(), model, product, tolerance)
}

/// The world-space axis-aligned bounding box of one product's body.
///
/// The body is resolved and placed exactly as [`compile_product_mesh_with`]
/// does, and returns `Ok(None)` in the same case: a product with no body
/// representation. When every leaf is a mesh, an authored bounding box, a CSG
/// primitive, or an extrusion or revolution of a profile made of lines,
/// circles and ellipses, the box is read off the lowered graph without
/// tessellating ([`BoundsSource::Exact`]); a union is as large as its
/// operands. Otherwise -- a cut, a steel section, a B-spline, a sweep along a
/// curve -- the body is compiled with `backend` and the mesh's bounds are
/// used ([`BoundsSource::Tessellated`]).
///
/// The result feeds a spatial index such as `axiolid_spatial::Bvh` directly;
/// this crate computes the leaf boxes and leaves the index to Axiolid.
///
/// # Errors
///
/// Any lowering error, [`GeometryError::CompilationRefused`] when the
/// fallback cannot compile, and [`GeometryError::Degenerate`] when the body
/// has no finite extent (an empty or non-finite mesh): an empty box is not
/// a bound.
pub fn product_bounds_with<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<ProductBounds>> {
    bounds_of(backend, model, product, tolerance, |session| {
        lower_product_representation(session, product, RepresentationPurpose::Body)
    })
}

/// The bounding box of one product's body along the axes of the product's
/// own frame.
///
/// Uses [`default_backend`] for the tessellated fallback; see
/// [`product_local_bounds_with`].
///
/// # Errors
///
/// As [`product_bounds_with`].
#[cfg(feature = "compile-reference-backend")]
pub fn product_local_bounds(
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<ProductBounds>> {
    product_local_bounds_with(&default_backend(), model, product, tolerance)
}

/// The bounding box of one product's body along the axes of the product's
/// own frame: its length, width and height however it stands in the model.
///
/// As [`product_bounds_with`], without the product's `ObjectPlacement` and
/// the context's `WorldCoordinateSystem`.
///
/// # Errors
///
/// As [`product_bounds_with`].
pub fn product_local_bounds_with<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
) -> GeometryResult<Option<ProductBounds>> {
    let body = RepresentationPurpose::Body;
    bounds_of(backend, model, product, tolerance, |session| {
        lower_product_representation_in(session, product, body, Transform::identity())
    })
}

/// The bounds of the body `lower` lowers for `product`.
fn bounds_of<B: MeshCompiler>(
    backend: &B,
    model: &Model,
    product: EntityId,
    tolerance: Tolerance,
    lower: impl FnOnce(&mut LoweringSession<'_>) -> GeometryResult<Option<NodeId>>,
) -> GeometryResult<Option<ProductBounds>> {
    let scale = units::resolve(model)?;
    let mut session = LoweringSession::new(model, &scale);
    let Some(root) = lower(&mut session)? else {
        return Ok(None);
    };
    let lowered = session.finish(root)?;
    let (aabb, source) = match bounds::exact(&lowered.graph, lowered.root) {
        Some(aabb) => (aabb, BoundsSource::Exact),
        None => {
            let options = ExecutionOptions::new(tolerance);
            let mesh = Finest(backend)
                .compile_mesh(&lowered.graph, lowered.root, &options)
                .map_err(|error| refused(product, error, &lowered.provenance))?;
            (bounds::triangles(&mesh), BoundsSource::Tessellated)
        }
    };
    if aabb.is_empty() || !aabb.is_finite() {
        return Err(GeometryError::Degenerate {
            entity: product,
            type_name: model
                .get(product)
                .map_or_else(String::new, |entity| entity.type_name.to_string()),
            detail: "body has no finite extent to bound".into(),
        });
    }
    Ok(Some(ProductBounds { aabb, source }))
}

/// The backend's refusal of `entity`'s graph, in IFC terms: a refusal of a
/// seam-snapping window, or of a run's order once snapped or once its
/// basis's end is resolved (#433), names the runs (#429) or else the
/// stations (#423) lowered with one (`provenance`), anything else is
/// [`GeometryError::CompilationRefused`].
fn refused(
    entity: EntityId,
    error: axiolid_contracts::GeomError,
    provenance: &crate::lower::ProvenanceMap,
) -> GeometryError {
    if let Some(refusal) = SeamWindowRefusal::of(&error) {
        let stations: Vec<EntityId> = provenance.seam_windows().collect();
        let runs: Vec<EntityId> = provenance.seam_window_runs().collect();
        if !runs.is_empty() {
            return GeometryError::RunSeamWindowRefused {
                product: entity,
                runs,
                stations,
                refusal,
            };
        }
        // Only a run's stations have an order to refuse.
        let of_a_run = matches!(
            refusal,
            SeamWindowRefusal::NotIncreasing | SeamWindowRefusal::PastBasisEnd
        );
        if !stations.is_empty() && !of_a_run {
            return GeometryError::StationSeamWindowRefused {
                product: entity,
                stations,
                refusal,
            };
        }
    }
    GeometryError::CompilationRefused {
        entity,
        reason: format!("{error:?}"),
    }
}
