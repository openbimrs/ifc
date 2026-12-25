//! Schedules, working days and the critical path (#491), as record dicts.

use openbim_ifc_binding_core::record::to_records;
use openbim_ifc_binding_core::ToRecord;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

use crate::error::py_err;
use crate::model::NativeModel;
use crate::records;

#[pyfunction]
fn schedule<'py>(py: Python<'py>, model: &NativeModel) -> PyResult<Bound<'py, PyDict>> {
    let schedule = model.inner.schedule().map_err(py_err)?;
    records::record_to_py(py, &schedule.to_record())
}

#[pyfunction]
fn working_days<'py>(
    py: Python<'py>,
    model: &NativeModel,
    calendar: u64,
    start: &str,
    end: &str,
) -> PyResult<Bound<'py, PyList>> {
    let days = model.inner.working_days(calendar, start, end);
    records::records_to_py(py, &to_records(&days.map_err(py_err)?))
}

#[pyfunction]
fn offset_working_days(
    model: &NativeModel,
    calendar: u64,
    date: &str,
    days: i64,
) -> PyResult<String> {
    let found = model.inner.offset_working_days(calendar, date, days);
    found.map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (model, start, schedule))]
fn critical_path<'py>(
    py: Python<'py>,
    model: &NativeModel,
    start: &str,
    schedule: Option<u64>,
) -> PyResult<Bound<'py, PyDict>> {
    let inner = &model.inner;
    let plan = py.detach(|| inner.critical_path(start, schedule));
    records::record_to_py(py, &plan.map_err(py_err)?.to_record())
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(schedule, module)?)?;
    module.add_function(wrap_pyfunction!(working_days, module)?)?;
    module.add_function(wrap_pyfunction!(offset_working_days, module)?)?;
    module.add_function(wrap_pyfunction!(critical_path, module)?)
}
