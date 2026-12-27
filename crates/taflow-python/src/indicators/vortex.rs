use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::Vortex;

#[pyclass]
pub struct VortexOperator {
    inner: Vortex,
    vp: History<f64>,
    vn: History<f64>,
}

#[pymethods]
impl VortexOperator {
    #[new]
    #[pyo3(signature = (window=14, *, keep_history=None))]
    fn new(window: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: Vortex::new(window).map_err(|error| PyValueError::new_err(error.to_string()))?,
            vp: History::new(keep_history),
            vn: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64) -> (f64, f64) {
        let value = self.inner.append(high, low, close);
        self.vp.push(value.vp);
        self.vn.push(value.vn);
        (value.vp, value.vn)
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low, close) = (high.as_slice()?, low.as_slice()?, close.as_slice()?);
        if high.len() != low.len() || high.len() != close.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for ((&high, &low), &close) in high.iter().zip(low).zip(close) {
                self.append(high, low, close);
            }
        });
        Ok(())
    }

    fn compute<'py>(
        &self,
        py: Python<'py>,
    ) -> (Bound<'py, PyArray1<f64>>, Bound<'py, PyArray1<f64>>) {
        (
            PyArray1::from_vec(py, self.vp.newest().to_vec()),
            PyArray1::from_vec(py, self.vn.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64)> {
        self.inner.value().map(|value| (value.vp, value.vn))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.vp.clear();
        self.vn.clear();
    }
    fn __len__(&self) -> usize {
        self.vp.len()
    }
}
