//! PyO3 adapters for the incremental core API.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::history::History;

pub(crate) fn py_value_error(error: impl ToString) -> PyErr {
    PyValueError::new_err(error.to_string())
}

pub(crate) fn push_option(cache: &mut History<f64>, value: Option<f64>) -> Option<f64> {
    cache.push(value.unwrap_or(f64::NAN));
    value
}
