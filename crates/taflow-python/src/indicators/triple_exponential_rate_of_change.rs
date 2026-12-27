//! Python lifecycle for TRIX.

use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::TripleExponentialRateOfChange as NativeTripleExponentialRateOfChange;
use taflow::stream::StreamingIndicator;

#[pyclass]
pub struct TripleExponentialRateOfChange {
    inner: NativeTripleExponentialRateOfChange,
    outputs: History<f64>,
    timeperiod: usize,
}

#[pymethods]
impl TripleExponentialRateOfChange {
    #[new]
    #[pyo3(signature = (timeperiod=30, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: NativeTripleExponentialRateOfChange::new(timeperiod)
                .map_err(|e| PyValueError::new_err(e.to_string()))?,
            outputs: History::new(keep_history),
            timeperiod,
        })
    }
    fn append(&mut self, input: f64) -> Option<f64> {
        let value = self.inner.append(input);
        self.outputs.push(value.unwrap_or(f64::NAN));
        value
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        let outputs = &mut self.outputs.lend();
        let inner = &mut self.inner;
        py.detach(|| inner.extend_slice_into(input, outputs));
        Ok(())
    }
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
    fn reset(&mut self) {
        self.inner.reset();
        self.outputs.clear();
    }
}
