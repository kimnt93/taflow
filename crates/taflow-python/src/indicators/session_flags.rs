use crate::conversion::AlignedArray1;
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::stream::session_changes;

/// Session identifiers in the type of their array, so that none is rounded.
#[derive(FromPyObject)]
pub enum SessionIds<'py> {
    #[pyo3(transparent)]
    Float(AlignedArray1<'py, f64>),
    #[pyo3(transparent)]
    Signed(AlignedArray1<'py, i64>),
    #[pyo3(transparent)]
    Unsigned(AlignedArray1<'py, u64>),
}

/// Build causal session-boundary flags from numeric session identifiers.
#[pyfunction]
pub fn session_flags_array<'py>(
    py: Python<'py>,
    session_id: SessionIds<'py>,
) -> PyResult<Bound<'py, PyArray1<bool>>> {
    let flags = match &session_id {
        SessionIds::Float(ids) => session_changes(ids.as_slice()?),
        SessionIds::Signed(ids) => session_changes(ids.as_slice()?),
        SessionIds::Unsigned(ids) => session_changes(ids.as_slice()?),
    };
    Ok(PyArray1::from_vec(py, flags))
}
