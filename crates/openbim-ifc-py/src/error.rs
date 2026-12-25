//! `IfcError`: one exception type carrying the shared stable `code`.

use openbim_ifc_binding_core::BindingError;
use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;

create_exception!(
    _native,
    IfcError,
    PyException,
    "A failed IFC operation. `code` is stable across bindings: parse, write, missing-entity, invalid-value, out-of-range, unsupported-schema, io, unsupported-profile, feature-disabled, invalid-model, missing-reference, budget-exceeded, unsupported, wrong-entity-type, template-violation, missing-property, catalog-not-loaded (JavaScript only: this package embeds the catalog), unknown-attribute, derived-attribute, missing-attribute, still-referenced, type-mismatch, ambiguous-value, invalid-selector (with `span`, the byte range in the UTF-8 query), inverse-attribute, express-mismatch, invalid-express, history-empty, history-stale, patch-mismatch."
);

/// Raise `error` as an `IfcError` with `.code` set.
pub fn py_err(error: BindingError) -> PyErr {
    let err = IfcError::new_err(error.to_string());
    Python::attach(|py| {
        // Setting an attribute on a fresh exception instance cannot fail in
        // practice; if it did, the message alone is still correct.
        let _ = err.value(py).setattr("code", error.code());
        if let Some(span) = error.span() {
            let _ = err.value(py).setattr("span", span);
        }
    });
    err
}
