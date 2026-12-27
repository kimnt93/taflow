use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::CandleUpDownSideGapThreeMethods as NativeCandleUpDownSideGapThreeMethods;
#[pyclass]
/// Stateful CandleUpDownSideGapThreeMethods candlestick recognizer.
/// Inputs are OHLC bars; output is the aligned integer pattern score.
pub struct CandleUpDownSideGapThreeMethods {
    inner: NativeCandleUpDownSideGapThreeMethods,
    outputs: History<i32>,
}
#[pymethods]
impl CandleUpDownSideGapThreeMethods {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: NativeCandleUpDownSideGapThreeMethods::new(),
            outputs: History::new(keep_history),
        }
    }
    fn append(&mut self, open: f64, high: f64, low: f64, close: f64) -> Option<i32> {
        let v = self.inner.append(open, high, low, close);
        self.outputs.push(v.unwrap_or(0));
        v
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        open: AlignedArray1<f64>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (o, h, l, c) = (
            open.as_slice()?,
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
        );
        if o.len() != h.len() || o.len() != l.len() || o.len() != c.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        let outputs = &mut self.outputs.lend();
        py.detach(|| self.inner.extend_slices_into(o, h, l, c, outputs))
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<i32>> {
        PyArray1::from_vec(py, self.outputs.newest().to_vec())
    }
    #[getter]
    fn value(&self) -> Option<i32> {
        self.inner.value()
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.outputs.clear();
    }
    fn __len__(&self) -> usize {
        self.outputs.len()
    }
}
