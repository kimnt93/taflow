use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::SchaffTrendCycle;

#[pyclass]
pub struct SchaffTrendCycleOperator {
    inner: SchaffTrendCycle,
    stc: History<f64>,
    macd: History<f64>,
    stoch: History<f64>,
}

#[pymethods]
impl SchaffTrendCycleOperator {
    #[new]
    #[pyo3(signature = (tclength=10, fast=12, slow=26, factor=0.5, *, keep_history=None))]
    fn new(
        tclength: usize,
        fast: usize,
        slow: usize,
        factor: f64,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: SchaffTrendCycle::new(tclength, fast, slow, factor)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            stc: History::new(keep_history),
            macd: History::new(keep_history),
            stoch: History::new(keep_history),
        })
    }

    fn append(&mut self, close: f64) -> (f64, f64, f64) {
        let value = self.inner.append(close);
        self.stc.push(value.stc);
        self.macd.push(value.macd);
        self.stoch.push(value.stoch);
        (value.stc, value.macd, value.stoch)
    }

    fn extend(&mut self, py: Python<'_>, close: AlignedArray1<f64>) -> PyResult<()> {
        let close = close.as_slice()?;
        let inner = &mut self.inner;
        let stc = &mut self.stc.lend();
        let macd = &mut self.macd.lend();
        let stoch = &mut self.stoch.lend();
        py.detach(|| inner.extend_slices_into(close, stc, macd, stoch));
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_vec(py, self.stc.newest().to_vec()),
            PyArray1::from_vec(py, self.macd.newest().to_vec()),
            PyArray1::from_vec(py, self.stoch.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.stc, value.macd, value.stoch))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.stc.clear();
        self.macd.clear();
        self.stoch.clear();
    }
    fn __len__(&self) -> usize {
        self.stc.len()
    }
}
