use crate::conversion::AlignedArray1;
use crate::conversion::Columns4;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::HeikinAshi as HeikinAshiState;

/// Python boundary for the canonical Rust Heikin-Ashi state.
#[pyclass]
pub struct HeikinAshi {
    inner: HeikinAshiState,
    open: History<f64>,
    high: History<f64>,
    low: History<f64>,
    close: History<f64>,
}

#[pymethods]
impl HeikinAshi {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: HeikinAshiState::new()
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            open: History::new(keep_history),
            high: History::new(keep_history),
            low: History::new(keep_history),
            close: History::new(keep_history),
        })
    }

    fn append(&mut self, open: f64, high: f64, low: f64, close: f64) -> (f64, f64, f64, f64) {
        let value = self.inner.append(open, high, low, close);
        self.open.push(value.open);
        self.high.push(value.high);
        self.low.push(value.low);
        self.close.push(value.close);
        (value.open, value.high, value.low, value.close)
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        open: AlignedArray1<f64>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (open, high, low, close) = (
            open.as_slice()?,
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
        );
        let inner = &mut self.inner;
        let open_output = &mut self.open.lend();
        let high_output = &mut self.high.lend();
        let low_output = &mut self.low.lend();
        let close_output = &mut self.close.lend();
        py.detach(|| {
            inner.extend_slices_into(
                open,
                high,
                low,
                close,
                open_output,
                high_output,
                low_output,
                close_output,
            )
        })
        .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns4<'py> {
        (
            PyArray1::from_vec(py, self.open.newest().to_vec()),
            PyArray1::from_vec(py, self.high.newest().to_vec()),
            PyArray1::from_vec(py, self.low.newest().to_vec()),
            PyArray1::from_vec(py, self.close.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.open, value.high, value.low, value.close))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.open.clear();
        self.high.clear();
        self.low.clear();
        self.close.clear();
    }

    fn __len__(&self) -> usize {
        self.open.len()
    }
}
