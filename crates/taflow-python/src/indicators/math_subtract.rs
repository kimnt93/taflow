use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::MathSubtract as State;
#[pyclass]
pub struct MathSubtract {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl MathSubtract {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new().unwrap(),
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, left: f64, right: f64) -> f64 {
        let v = self.inner.append(left, right);
        self.output.push(v);
        v
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        left: AlignedArray1<f64>,
        right: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let l = left.as_slice()?;
        let r = right.as_slice()?;
        if l.len() != r.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| self.inner.extend_slices_into(l, r, &mut self.output.lend()))
            .map_err(|e| PyValueError::new_err(e.to_string()))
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
        self.output.clear()
    }
    fn __len__(&self) -> usize {
        self.output.len()
    }
}
