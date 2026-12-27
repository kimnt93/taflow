use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use crate::state_api::{push_option, py_value_error};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::RollingLinearRegressionIntercept as State;
use taflow::stream::StreamingIndicator;

#[pyclass]
pub struct RollingLinearRegressionIntercept {
    inner: State,
    outputs: History<f64>,
}

#[pymethods]
impl RollingLinearRegressionIntercept {
    #[new]
    #[pyo3(signature = (timeperiod=14, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(timeperiod).map_err(py_value_error)?,
            outputs: History::new(keep_history),
        })
    }
    fn append(&mut self, input: f64) -> Option<f64> {
        push_option(&mut self.outputs, self.inner.append(input))
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| {
            self.inner
                .extend_slice_into(input, &mut self.outputs.lend())
        });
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
