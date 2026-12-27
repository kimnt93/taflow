use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::SmoothedTrendChannel as State;

#[pyclass]
pub struct SmoothedTrendChannel {
    inner: State,
    lower: History<f64>,
    upper: History<f64>,
}

#[pymethods]
impl SmoothedTrendChannel {
    #[new]
    #[pyo3(signature = (length=10, *, keep_history=None))]
    fn new(length: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(length).map_err(|e| PyValueError::new_err(e.to_string()))?,
            lower: History::new(keep_history),
            upper: History::new(keep_history),
        })
    }
    fn append(&mut self, high: f64, low: f64, close: f64) -> Option<(f64, f64)> {
        let value = self.inner.append(high, low, close);
        match value {
            Some((lower, upper)) => {
                self.lower.push(lower);
                self.upper.push(upper);
            }
            None => {
                self.lower.push(f64::NAN);
                self.upper.push(f64::NAN);
            }
        }
        value
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low, close) = (high.as_slice()?, low.as_slice()?, close.as_slice()?);
        let (inner, lower, upper) = (
            &mut self.inner,
            &mut self.lower.lend(),
            &mut self.upper.lend(),
        );
        py.detach(|| {
            inner
                .extend_slice_into(high, low, close, lower, upper)
                .map_err(|e| PyValueError::new_err(e.to_string()))
        })
    }
    fn compute<'py>(
        &self,
        py: Python<'py>,
    ) -> (Bound<'py, PyArray1<f64>>, Bound<'py, PyArray1<f64>>) {
        (
            PyArray1::from_vec(py, self.lower.newest().to_vec()),
            PyArray1::from_vec(py, self.upper.newest().to_vec()),
        )
    }
    #[getter]
    fn value(&self) -> Option<(f64, f64)> {
        self.inner.value()
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.lower.clear();
        self.upper.clear();
    }
    fn __len__(&self) -> usize {
        self.lower.len()
    }
}
