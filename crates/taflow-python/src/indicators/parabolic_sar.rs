use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use crate::state_api::{push_option, py_value_error};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

#[pyclass]
pub struct ParabolicSar {
    inner: taflow::indicators::ParabolicSar,
    outputs: History<f64>,
}

#[pymethods]
impl ParabolicSar {
    #[new]
    #[pyo3(signature = (acceleration=0.02, maximum=0.2, *, keep_history=None))]
    fn new(acceleration: f64, maximum: f64, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: taflow::indicators::ParabolicSar::try_new(acceleration, maximum)
                .map_err(py_value_error)?,
            outputs: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> Option<f64> {
        push_option(&mut self.outputs, self.inner.append(high, low))
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let high = high.as_slice()?;
        let low = low.as_slice()?;
        if high.len() != low.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            self.inner
                .try_extend_slice_into(high, low, &mut self.outputs.lend())
        })
        .map_err(py_value_error)
    }

    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }

    fn compute(&self, py: Python<'_>) -> Py<PyArray1<f64>> {
        to_py_array(py, self.outputs.newest().to_vec())
    }

    fn __len__(&self) -> usize {
        self.outputs.len()
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.outputs.clear();
    }
}
