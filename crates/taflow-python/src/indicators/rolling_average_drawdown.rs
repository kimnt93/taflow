use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::RollingAverageDrawdown as State;
#[pyclass]
pub struct RollingAverageDrawdown {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl RollingAverageDrawdown {
    #[new]
    #[pyo3(signature = (period, *, keep_history=None))]
    fn new(period: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(period).map_err(|e| PyValueError::new_err(e.to_string()))?,
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, x: f64) -> Option<f64> {
        let v = self.inner.append(x);
        self.output.push(v.unwrap_or(f64::NAN));
        v
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| {
            for &x in input {
                self.append(x);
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
