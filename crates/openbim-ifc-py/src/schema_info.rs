//! What the declared release says about a type (#491), as record dicts.

use openbim_ifc_binding_core::ToRecord;
use pyo3::prelude::*;
use pyo3::types::PyDict;

use crate::error::py_err;
use crate::model::NativeModel;
use crate::records;

#[pyfunction]
fn entity_info<'py>(
    py: Python<'py>,
    model: &NativeModel,
    type_name: &str,
) -> PyResult<Bound<'py, PyDict>> {
    let found = model.inner.entity_info(type_name).map_err(py_err)?;
    records::record_to_py(py, &found.to_record())
}

#[pyfunction]
fn type_info<'py>(
    py: Python<'py>,
    model: &NativeModel,
    type_name: &str,
) -> PyResult<Bound<'py, PyDict>> {
    let found = model.inner.type_info(type_name).map_err(py_err)?;
    records::record_to_py(py, &found.to_record())
}

#[pyfunction]
#[pyo3(signature = (model, id, max_depth = None))]
fn referenced_entities(
    model: &NativeModel,
    id: u64,
    max_depth: Option<usize>,
) -> PyResult<Vec<u64>> {
    model
        .inner
        .referenced_entities(id, max_depth)
        .map_err(py_err)
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(entity_info, module)?)?;
    module.add_function(wrap_pyfunction!(type_info, module)?)?;
    module.add_function(wrap_pyfunction!(referenced_entities, module)?)?;
    Ok(())
}
