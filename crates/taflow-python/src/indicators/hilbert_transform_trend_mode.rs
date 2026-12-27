use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::HilbertTransformTrendMode as NativeHilbertTransformTrendMode;

#[pyclass]
pub struct HilbertTransformTrendMode {
    inner: NativeHilbertTransformTrendMode,
    outputs: History<i32>,
}
#[pymethods]
impl HilbertTransformTrendMode {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: NativeHilbertTransformTrendMode::new(),
            outputs: History::new(keep_history),
        }
    }
    fn append(&mut self, input: f64) -> Option<i32> {
        let value = self.inner.append(input);
        self.outputs.push(value.unwrap_or(0));
        value
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| {
            for &input in input {
                self.append(input);
            }
        });
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<i32>> {
        PyArray1::from_vec(py, self.outputs.newest().to_vec())
    }
    #[getter]
    fn value(&self) -> Option<i32> {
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
