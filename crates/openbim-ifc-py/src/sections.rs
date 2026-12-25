//! Bodies cut by a plane (#818).

use openbim_ifc_binding_core::record::to_records;
use openbim_ifc_binding_core::SectionPlane;
use pyo3::prelude::*;
use pyo3::types::PyList;

use crate::error::py_err;
use crate::model::NativeModel;
use crate::records;

/// Sections per product, gross or `net` of openings, releasing the GIL while
/// they compile: record dicts.
#[pyfunction]
#[pyo3(signature = (model, origin, normal, x_axis, ids = None, net = false))]
fn product_sections<'py>(
    py: Python<'py>,
    model: &NativeModel,
    origin: [f64; 3],
    normal: [f64; 3],
    x_axis: [f64; 3],
    ids: Option<Vec<u64>>,
    net: bool,
) -> PyResult<Bound<'py, PyList>> {
    let plane = SectionPlane {
        origin,
        normal,
        x_axis,
    };
    let inner = &model.inner;
    let sections = py.detach(|| inner.product_sections(&plane, ids.as_deref(), net));
    records::records_to_py(py, &to_records(&sections.map_err(py_err)?))
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(product_sections, module)?)?;
    Ok(())
}
