use crate::conversion::AlignedArray1;
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::CumulativeProduct as CumulativeProductState;

#[pyclass]
pub struct CumulativeProduct {
    inner: CumulativeProductState,
    outputs: Vec<f64>,
}

#[pymethods]
impl CumulativeProduct {
    #[new]
    fn new() -> PyResult<Self> {
        Ok(Self {
            inner: CumulativeProductState::new()
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            outputs: Vec::new(),
        })
    }

    fn append(&mut self, input: f64) -> f64 {
        let value = self.inner.append(input);
        self.outputs.push(value);
        value
    }

    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| self.inner.extend_slice_into(input, &mut self.outputs));
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.outputs.clone())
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
