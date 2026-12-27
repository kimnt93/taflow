use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::CloseToCloseSigma;

#[pyclass]
pub struct CloseToCloseSigmaOperator {
    inner: CloseToCloseSigma,
    output: History<f64>,
}

#[pymethods]
impl CloseToCloseSigmaOperator {
    #[new]
    #[pyo3(signature = (timeperiod=20, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: CloseToCloseSigma::new(timeperiod)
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
        py.detach(|| {
            for &close in close {
                self.append(close);
            }
        });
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
