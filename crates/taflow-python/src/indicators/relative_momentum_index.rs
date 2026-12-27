use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::RelativeMomentumIndex as RelativeMomentumIndexState;
use taflow::stream::StreamingIndicator;

/// Python boundary for the canonical Rust Relative Momentum Index state.
#[pyclass]
pub struct RelativeMomentumIndex {
    inner: RelativeMomentumIndexState,
    output: History<f64>,
}

#[pymethods]
impl RelativeMomentumIndex {
    #[new]
    #[pyo3(signature = (timeperiod=14, momentum=5, *, keep_history=None))]
    fn new(
        timeperiod: usize,
        momentum: usize,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: RelativeMomentumIndexState::new(timeperiod, momentum)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            output: History::new(keep_history),
        })
    }

    fn append(&mut self, close: f64) -> Option<f64> {
        let value = self.inner.append(close);
        self.output.push(value.unwrap_or(f64::NAN));
        value
    }

    fn extend(&mut self, py: Python<'_>, close: AlignedArray1<f64>) -> PyResult<()> {
        let close = close.as_slice()?;
        let inner = &mut self.inner;
        let output = &mut self.output.lend();
        py.detach(|| inner.extend_slice_into(close, output));
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.output.newest().to_vec())
    }

    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.output.clear();
    }

    fn __len__(&self) -> usize {
        self.output.len()
    }
}
