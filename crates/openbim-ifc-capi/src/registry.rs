//! The model handle registry.
//!
//! Handles are globally unique, non-zero `u64` tokens drawn from a counter
//! that never reuses a value, so a stale handle can never alias a newer
//! model. Each model sits behind its own mutex: calls on different models
//! run in parallel, calls on one model are serialized.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use openbim_ifc_binding_core::{
    BindingError, IfcModel, ProductCurves, ProductGeometry, ProductLayers, ProductMesh, ToolOutcome,
};

/// One live model plus the last error raised against it.
#[derive(Debug, Default)]
pub(crate) struct Entry {
    pub(crate) model: IfcModel,
    pub(crate) last_error: Option<BindingError>,
}

type Shared = Arc<Mutex<Entry>>;

static NEXT: AtomicU64 = AtomicU64::new(1);
static MODELS: LazyLock<Mutex<HashMap<u64, Shared>>> = LazyLock::new(Default::default);
/// Compiled mesh sets (#328): immutable once built, so shared without a
/// per-set lock. Their handles come from the same counter as models', so
/// a model handle is never a live mesh-set handle.
static MESHES: LazyLock<Mutex<HashMap<u64, Arc<Vec<ProductMesh>>>>> =
    LazyLock::new(Default::default);

/// Compiled polyline sets (#458), as the mesh sets: immutable, handles
/// from the same counter.
static CURVES: LazyLock<Mutex<HashMap<u64, Arc<Vec<ProductCurves>>>>> =
    LazyLock::new(Default::default);

/// Compiled layer sets (#700), as the mesh sets: immutable, handles from the
/// same counter.
static LAYERS: LazyLock<Mutex<HashMap<u64, Arc<Vec<ProductLayers>>>>> =
    LazyLock::new(Default::default);

/// Encoded graph sets (#367), as the mesh sets: immutable, handles from the
/// same counter.
static GRAPHS: LazyLock<Mutex<HashMap<u64, Arc<Vec<ProductGeometry>>>>> =
    LazyLock::new(Default::default);

/// What tools did (#801), as the mesh sets: immutable, handles from the same
/// counter.
static OUTCOMES: LazyLock<Mutex<HashMap<u64, Arc<ToolOutcome>>>> = LazyLock::new(Default::default);

/// Lock, recovering from poison: a panic is already reported to the caller
/// as `Panic`, and every mutation here is a single assignment, so the data
/// behind a poisoned lock is still consistent.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Register a model, returning its new handle.
pub(crate) fn insert(model: IfcModel) -> u64 {
    // `fetch_add` from 1 wraps only after 2^64 models, which is not reachable.
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    let entry = Arc::new(Mutex::new(Entry {
        model,
        last_error: None,
    }));
    lock(&MODELS).insert(handle, entry);
    handle
}

/// The model behind `handle`, if it is live.
pub(crate) fn get(handle: u64) -> Option<Shared> {
    lock(&MODELS).get(&handle).cloned()
}

/// Remove `handle`; `false` if it was not live.
pub(crate) fn remove(handle: u64) -> bool {
    lock(&MODELS).remove(&handle).is_some()
}

/// How many models are live, for leak checks in tests and hosts.
pub(crate) fn live() -> usize {
    lock(&MODELS).len()
}

/// Register a compiled mesh set, returning its new handle.
pub(crate) fn insert_meshes(meshes: Vec<ProductMesh>) -> u64 {
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    lock(&MESHES).insert(handle, Arc::new(meshes));
    handle
}

/// The mesh set behind `handle`, if it is live.
pub(crate) fn meshes(handle: u64) -> Option<Arc<Vec<ProductMesh>>> {
    lock(&MESHES).get(&handle).cloned()
}

/// Remove mesh set `handle`; `false` if it was not live.
pub(crate) fn remove_meshes(handle: u64) -> bool {
    lock(&MESHES).remove(&handle).is_some()
}

/// Register a compiled polyline set, returning its new handle.
pub(crate) fn insert_curves(curves: Vec<ProductCurves>) -> u64 {
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    lock(&CURVES).insert(handle, Arc::new(curves));
    handle
}

/// The polyline set behind `handle`, if it is live.
pub(crate) fn curves(handle: u64) -> Option<Arc<Vec<ProductCurves>>> {
    lock(&CURVES).get(&handle).cloned()
}

/// Remove polyline set `handle`; `false` if it was not live.
pub(crate) fn remove_curves(handle: u64) -> bool {
    lock(&CURVES).remove(&handle).is_some()
}

/// Register a compiled layer set, returning its new handle.
pub(crate) fn insert_layers(layers: Vec<ProductLayers>) -> u64 {
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    lock(&LAYERS).insert(handle, Arc::new(layers));
    handle
}

/// The layer set behind `handle`, if it is live.
pub(crate) fn layers(handle: u64) -> Option<Arc<Vec<ProductLayers>>> {
    lock(&LAYERS).get(&handle).cloned()
}

/// Remove layer set `handle`; `false` if it was not live.
pub(crate) fn remove_layers(handle: u64) -> bool {
    lock(&LAYERS).remove(&handle).is_some()
}

/// Register an encoded graph set, returning its new handle.
pub(crate) fn insert_graphs(graphs: Vec<ProductGeometry>) -> u64 {
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    lock(&GRAPHS).insert(handle, Arc::new(graphs));
    handle
}

/// The graph set behind `handle`, if it is live.
pub(crate) fn graphs(handle: u64) -> Option<Arc<Vec<ProductGeometry>>> {
    lock(&GRAPHS).get(&handle).cloned()
}

/// Remove graph set `handle`; `false` if it was not live.
pub(crate) fn remove_graphs(handle: u64) -> bool {
    lock(&GRAPHS).remove(&handle).is_some()
}

/// Register what a tool did, returning its new handle.
pub(crate) fn insert_outcome(outcome: ToolOutcome) -> u64 {
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    lock(&OUTCOMES).insert(handle, Arc::new(outcome));
    handle
}

/// The outcome behind `handle`, if it is live.
pub(crate) fn outcome(handle: u64) -> Option<Arc<ToolOutcome>> {
    lock(&OUTCOMES).get(&handle).cloned()
}

/// Remove outcome `handle`; `false` if it was not live.
pub(crate) fn remove_outcome(handle: u64) -> bool {
    lock(&OUTCOMES).remove(&handle).is_some()
}
