use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::CumulativeMaximum as CumulativeMaximumState;

#[pyclass]
pub struct CumulativeMaximum {
    inner: CumulativeMaximumState,
    outputs: History<f64>,
}

#[pymethods]
impl CumulativeMaximum {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: CumulativeMaximumState::new()
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            outputs: History::new(keep_history),
        })
    }

    fn append(&mut self, input: f64) -> f64 {
        let value = self.inner.append(input);
        self.outputs.push(value);
        value
    }

    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| {
            self.inner
                .extend_slice_into(input, &mut self.outputs.lend())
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
