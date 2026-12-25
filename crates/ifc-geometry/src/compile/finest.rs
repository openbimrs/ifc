//! Meshing with the finest merge distance the geometry allows (#812).
//!
//! A backend reads two distances. The chord error is how far a triangle may
//! stray from a curved surface, and is what a caller's tolerance means. The
//! tolerance proper is how close two points must be to be one. With both a
//! millimetre, the outline of a sheet of 0.6 mm loses its short edges: a flat
//! one is refused, and one folded to an angle has half its volume without an
//! error.
//!
//! A micrometre throughout would refuse what the file itself leaves open: the
//! segments of a composite curve that miss each other by a hair. So a body is
//! compiled at a micrometre and, only if that is refused, at ten times as
//! much, up to the caller's tolerance: at the smallest distance that joins it.
//!
//! Curves are not compiled this way. Their segments are joined, but nothing
//! thin is lost, so they keep the caller's tolerance.

use axiolid_contracts::{Backend, BackendDescriptor, ExecutionOptions, GeomResult};
use axiolid_core::Tolerance;
use axiolid_mesh::TriMesh;
use axiolid_mesh_compile_contract::{CompileOutcome, MeshCompiler};
use axiolid_model::{GeometryGraph, NodeId};

/// The merge distances tried below the caller's tolerance, in metres.
const STEPS: [f64; 3] = [1e-6, 1e-5, 1e-4];

/// The result of `compile` with the smallest merge distance it accepts, its
/// chord error that of `options`; the refusal at the smallest when it accepts
/// none, as a larger one may refuse an outline for the edges it lost.
pub(super) fn finest<T>(
    options: &ExecutionOptions,
    compile: impl Fn(&ExecutionOptions) -> GeomResult<T>,
) -> GeomResult<T> {
    let tolerance = options.tolerance();
    let chord = options.chord_error().unwrap_or(tolerance.linear());
    let mut refusal = None;
    for step in STEPS.into_iter().filter(|step| *step < tolerance.linear()) {
        let finer = Tolerance::new(step, tolerance.angular())
            .ok()
            .and_then(|finer| {
                options
                    .clone()
                    .with_tolerance(finer)
                    .with_chord_error(chord)
            });
        let Some(finer) = finer else { continue };
        match compile(&finer) {
            Ok(found) => return Ok(found),
            Err(error) => refusal = refusal.or(Some(error)),
        }
    }
    compile(options).map_err(|error| refusal.unwrap_or(error))
}

/// `B`, compiling each root by [`finest`].
#[derive(Debug)]
pub(super) struct Finest<'a, B>(pub(super) &'a B);

impl<B: Backend> Backend for Finest<'_, B> {
    fn descriptor(&self) -> BackendDescriptor {
        self.0.descriptor()
    }
}

impl<B: MeshCompiler> MeshCompiler for Finest<'_, B> {
    fn compile_mesh(
        &self,
        graph: &GeometryGraph,
        root: NodeId,
        options: &ExecutionOptions,
    ) -> GeomResult<TriMesh> {
        finest(options, |options| self.0.compile_mesh(graph, root, options))
    }

    fn compile_mesh_reported(
        &self,
        graph: &GeometryGraph,
        root: NodeId,
        options: &ExecutionOptions,
    ) -> GeomResult<CompileOutcome> {
        finest(options, |options| {
            self.0.compile_mesh_reported(graph, root, options)
        })
    }
}
