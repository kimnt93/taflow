use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::RollingCovariance as State;
#[pyclass]
pub struct RollingCovariance {
    inner: State,
    outputs: History<f64>,
}
#[pymethods]
impl RollingCovariance {
    #[new]
    #[pyo3(signature = (timeperiod, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(timeperiod).map_err(|e| PyValueError::new_err(e.to_string()))?,
            outputs: History::new(keep_history),
        })
    }
    fn append(&mut self, left: f64, right: f64) -> Option<f64> {
        let value = self.inner.append(left, right);
        self.outputs.push(value.unwrap_or(f64::NAN));
        value
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        left: AlignedArray1<f64>,
        right: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (left, right) = (left.as_slice()?, right.as_slice()?);
        if left.len() != right.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for (&left, &right) in left.iter().zip(right) {
                self.append(left, right);
            }
        });
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.outputs.newest().to_vec())
    }
    #[getter]
    fn value(&self) -> Option<f64> {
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
