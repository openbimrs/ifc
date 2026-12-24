//! Construction resources and inventories (#491), as record dicts.

use openbim_ifc_binding_core::record::to_records;
use pyo3::prelude::*;
use pyo3::types::PyList;

use crate::error::py_err;
use crate::model::NativeModel;
use crate::records;

#[pyfunction]
fn resources<'py>(py: Python<'py>, model: &NativeModel) -> PyResult<Bound<'py, PyList>> {
    let found = model.inner.resources().map_err(py_err)?;
    records::records_to_py(py, &to_records(&found))
}

#[pyfunction]
fn inventories<'py>(py: Python<'py>, model: &NativeModel) -> PyResult<Bound<'py, PyList>> {
    let found = model.inner.inventories().map_err(py_err)?;
    records::records_to_py(py, &to_records(&found))
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(resources, module)?)?;
    module.add_function(wrap_pyfunction!(inventories, module)?)?;
    Ok(())
}
