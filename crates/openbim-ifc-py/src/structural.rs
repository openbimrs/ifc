//! Structural analysis models (#491), as record dicts.

use openbim_ifc_binding_core::ToRecord;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::error::py_err;
use crate::model::NativeModel;
use crate::records;

#[pyfunction]
fn structural_analysis<'py>(py: Python<'py>, model: &NativeModel) -> PyResult<Bound<'py, PyDict>> {
    let found = model.inner.structural_analysis().map_err(py_err)?;
    records::record_to_py(py, &found.to_record())
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(structural_analysis, module)?)?;
    Ok(())
}
