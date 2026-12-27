use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::MathDegrees as State;
#[pyclass]
pub struct MathDegrees {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl MathDegrees {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new().unwrap(),
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, input: f64) -> f64 {
        let v = self.inner.append(input).unwrap();
        self.output.push(v);
        v
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let i = input.as_slice()?;
        py.detach(|| self.inner.extend_slice_into(i, &mut self.output.lend()));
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
        self.output.clear()
    }
    fn __len__(&self) -> usize {
        self.output.len()
    }
}
