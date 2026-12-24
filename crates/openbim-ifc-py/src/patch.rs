//! Patches between copies of a model (#708).

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use crate::error::py_err;
use crate::model::NativeModel;

/// The change from `base` to `model` as bytes, releasing the GIL.
#[pyfunction]
fn patch_from<'py>(
    py: Python<'py>,
    model: &NativeModel,
    base: &NativeModel,
    touched_only: bool,
) -> PyResult<Bound<'py, PyBytes>> {
    let (model, base) = (&model.inner, &base.inner);
    let bytes = py.detach(|| model.patch_from(base, touched_only));
    Ok(PyBytes::new(py, &bytes.map_err(py_err)?))
}

/// Apply a patch, releasing the GIL.
#[pyfunction]
fn apply_patch(py: Python<'_>, model: &mut NativeModel, patch: &[u8]) -> PyResult<()> {
    let model = &mut model.inner;
    py.detach(|| model.apply_patch(patch)).map_err(py_err)
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(patch_from, module)?)?;
    module.add_function(wrap_pyfunction!(apply_patch, module)?)
}
