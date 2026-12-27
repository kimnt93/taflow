use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::TripleExponentialAverage as State;
use taflow::stream::StreamingIndicator;

/// Python boundary for the canonical Rust Tillson T3 state.
#[pyclass]
pub struct TripleExponentialAverage {
    inner: State,
    output: History<f64>,
}

#[pymethods]
impl TripleExponentialAverage {
    #[new]
    #[pyo3(signature = (timeperiod=5, volume_factor=0.7, *, keep_history=None))]
    fn new(
        timeperiod: usize,
        volume_factor: f64,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(timeperiod, volume_factor)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            output: History::new(keep_history),
        })
    }

    fn append(&mut self, input: f64) -> Option<f64> {
        let value = self.inner.append(input);
        self.output.push(value.unwrap_or(f64::NAN));
        value
    }

    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| self.inner.extend_slice_into(input, &mut self.output.lend()));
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
