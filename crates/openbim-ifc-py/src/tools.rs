//! The tools that take a whole model (#801), by name.

use openbim_ifc_binding_core::{ToRecord, ToolInput};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

use crate::convert::plain_from_py;
use crate::error::py_err;
use crate::model::NativeModel;
use crate::records;

/// The report as a record dict, and the bytes of its files in its order.
type Answer<'py> = (Bound<'py, PyDict>, Vec<Bound<'py, PyBytes>>);

/// Run a tool with its arguments from a dict of plain values.
#[pyfunction]
#[pyo3(signature = (model, name, arguments, data = None, other = None))]
fn run_tool<'py>(
    py: Python<'py>,
    model: &mut NativeModel,
    name: &str,
    arguments: &Bound<'py, PyDict>,
    data: Option<&[u8]>,
    other: Option<PyRef<'_, NativeModel>>,
) -> PyResult<Answer<'py>> {
    let mut parsed = Vec::with_capacity(arguments.len());
    for (name, value) in arguments {
        let value = plain_from_py(&value).map_err(py_err)?;
        parsed.push((name.extract::<String>()?, value));
    }
    let other = other.as_ref().map(|other| &other.inner);
    let input = ToolInput { data, other };
    let outcome = model.inner.run_tool(name, parsed, input).map_err(py_err)?;
    let files = outcome.files.iter();
    let files = files.map(|file| PyBytes::new(py, &file.data)).collect();
    let report = records::record_to_py(py, &outcome.report.to_record())?;
    Ok((report, files))
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(run_tool, module)?)?;
    Ok(())
}
