use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use crate::state_api::py_value_error;
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{OpeningRange as State, OpeningRangeValue};

/// High, low and breakout output columns.
type OpeningRangeColumns<'py> = (
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<i32>>,
);

#[pyclass]
pub struct OpeningRange {
    inner: State,
    high: History<f64>,
    low: History<f64>,
    breakout: History<i32>,
}

#[pymethods]
impl OpeningRange {
    #[new]
    #[pyo3(signature = (bars=30, *, keep_history=None))]
    fn new(bars: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::try_new(bars).map_err(py_value_error)?,
            high: History::new(keep_history),
            low: History::new(keep_history),
            breakout: History::new(keep_history),
        })
    }
    fn append(&mut self, high: f64, low: f64, close: f64, anchor: bool) -> (f64, f64, i32) {
        let value = self.inner.append(high, low, close, anchor);
        self.high.push(value.high);
        self.low.push(value.low);
        self.breakout.push(value.breakout);
        (value.high, value.low, value.breakout)
    }
    fn extend(
        &mut self,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
        anchor: AlignedArray1<bool>,
    ) -> PyResult<()> {
        let (high, low, close, anchor) = (
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
            anchor.as_slice()?,
        );
        let (inner, output_high, output_low, breakout) = (
            &mut self.inner,
            &mut self.high.lend(),
            &mut self.low.lend(),
            &mut self.breakout.lend(),
        );
        inner
            .extend_slice_into(high, low, close, anchor, output_high, output_low, breakout)
            .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))
    }
    fn compute<'py>(&self, py: Python<'py>) -> OpeningRangeColumns<'py> {
        (
            PyArray1::from_vec(py, self.high.newest().to_vec()),
            PyArray1::from_vec(py, self.low.newest().to_vec()),
            PyArray1::from_vec(py, self.breakout.newest().to_vec()),
        )
    }
    #[getter]
    fn value(&self) -> Option<(f64, f64, i32)> {
        self.inner
            .value()
            .map(|value: OpeningRangeValue| (value.high, value.low, value.breakout))
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.high.clear();
        self.low.clear();
        self.breakout.clear();
    }
    fn __len__(&self) -> usize {
        self.high.len()
    }
}
