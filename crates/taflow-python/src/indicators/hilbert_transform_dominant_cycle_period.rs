use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::HilbertTransformDominantCyclePeriod as NativeHilbertTransformDominantCyclePeriod;

#[pyclass]
pub struct HilbertTransformDominantCyclePeriod {
    inner: NativeHilbertTransformDominantCyclePeriod,
    outputs: History<f64>,
}

#[pymethods]
impl HilbertTransformDominantCyclePeriod {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: NativeHilbertTransformDominantCyclePeriod::new(),
            outputs: History::new(keep_history),
        }
    }
    fn append(&mut self, input: f64) -> Option<f64> {
        let value = self.inner.append(input);
        self.outputs.push(value.unwrap_or(f64::NAN));
        value
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        let outputs = &mut self.outputs.lend();
        let inner = &mut self.inner;
        py.detach(|| inner.extend_slice_into(input, outputs));
        Ok(())
    }
    fn compute(&self, py: Python<'_>) -> Py<PyArray1<f64>> {
        to_py_array(py, self.outputs.newest().to_vec())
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
