//! Python lifecycle for the Exponential Moving Average (EMA).

use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::ExponentialMovingAverage as NativeExponentialMovingAverage;
use taflow::stream::StreamingIndicator;

use crate::conversion::to_py_array;

/// Persistent EMA with bulk initialization and O(1) scalar continuation.
#[pyclass]
pub struct ExponentialMovingAverage {
    inner: NativeExponentialMovingAverage,
    outputs: History<f64>,
    timeperiod: usize,
}

#[pymethods]
impl ExponentialMovingAverage {
    #[new]
    #[pyo3(signature = (timeperiod=30, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: NativeExponentialMovingAverage::new(timeperiod)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            outputs: History::new(keep_history),
            timeperiod,
        })
    }

    /// Processes one new value without revisiting prior observations.
    fn append(&mut self, input: f64) -> Option<f64> {
        let value = self.inner.append(input);
        self.outputs.push(value.unwrap_or(f64::NAN));
        value
    }

    /// Processes a contiguous chunk and retains both state and aligned output.
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        let outputs = &mut self.outputs.lend();
        let inner = &mut self.inner;
        py.detach(|| {
            inner.extend_slice_into(input, outputs);
        });
        Ok(())
    }

    /// Materializes all accumulated values without recomputing them.
    fn compute(&self, py: Python<'_>) -> Py<PyArray1<f64>> {
        to_py_array(py, self.outputs.newest().to_vec())
    }

    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }

    #[getter]
    fn timeperiod(&self) -> usize {
        self.timeperiod
    }

    fn __len__(&self) -> usize {
        self.outputs.len()
    }

    /// Clears values and recurrence state while retaining allocated storage.
    fn reset(&mut self) {
        self.inner.reset();
        self.outputs.clear();
    }
}
