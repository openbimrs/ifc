//! Geometry records as dicts, their arrays beside them as native-endian bytes
//! and a graph's payload as text or bytes.

use openbim_ifc_binding_core::{
    ProductCurves, ProductGeometry, ProductLayers, ProductMesh, ToRecord,
};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString};

use crate::records;

/// A native-endian array of 4-byte numbers.
fn bytes<'py, T: Copy>(
    py: Python<'py>,
    values: &[T],
    to_bytes: impl Fn(T) -> [u8; 4],
) -> Bound<'py, PyBytes> {
    let raw: Vec<u8> = values.iter().flat_map(|value| to_bytes(*value)).collect();
    PyBytes::new(py, &raw)
}

fn each<'py, T: ToRecord>(
    py: Python<'py>,
    products: &[T],
    fill: impl Fn(&T, &Bound<'py, PyDict>) -> PyResult<()>,
) -> PyResult<Bound<'py, PyList>> {
    let list = PyList::empty(py);
    for product in products {
        let dict = records::record_to_py(py, &product.to_record())?;
        fill(product, &dict)?;
        list.append(dict)?;
    }
    Ok(list)
}

/// With `payload` a `str` (JSON), `bytes` (CBOR) or `None`.
pub(crate) fn graphs_to_py<'py>(
    py: Python<'py>,
    graphs: &[ProductGeometry],
) -> PyResult<Bound<'py, PyList>> {
    each(py, graphs, |graph, dict| {
        match (graph.json(), graph.payload.as_deref()) {
            (Some(text), _) => dict.set_item("payload", PyString::new(py, text)),
            (None, Some(raw)) => dict.set_item("payload", PyBytes::new(py, raw)),
            (None, None) => dict.set_item("payload", py.None()),
        }
    })
}

/// With `positions` (`f32`) and `indices` (`u32`).
pub(crate) fn meshes_to_py<'py>(
    py: Python<'py>,
    meshes: &[ProductMesh],
) -> PyResult<Bound<'py, PyList>> {
    each(py, meshes, |mesh, dict| {
        dict.set_item("positions", bytes(py, &mesh.positions, f32::to_ne_bytes))?;
        dict.set_item("indices", bytes(py, &mesh.indices, u32::to_ne_bytes))
    })
}

/// With `positions` (`f32`) and `indices` (`u32`), one of each per product.
pub(crate) fn layers_to_py<'py>(
    py: Python<'py>,
    products: &[ProductLayers],
) -> PyResult<Bound<'py, PyList>> {
    each(py, products, |product, dict| {
        dict.set_item("positions", bytes(py, &product.positions, f32::to_ne_bytes))?;
        dict.set_item("indices", bytes(py, &product.indices, u32::to_ne_bytes))
    })
}

/// With `positions` (`f32`).
pub(crate) fn curves_to_py<'py>(
    py: Python<'py>,
    curves: &[ProductCurves],
) -> PyResult<Bound<'py, PyList>> {
    each(py, curves, |product, dict| {
        dict.set_item("positions", bytes(py, &product.positions, f32::to_ne_bytes))
    })
}
