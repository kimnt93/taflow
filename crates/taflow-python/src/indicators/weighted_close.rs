use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use crate::state_api::py_value_error;
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::WeightedClose as State;

#[pyclass]
pub struct WeightedClose {
    inner: State,
    outputs: History<f64>,
}

#[pymethods]
impl WeightedClose {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new().map_err(py_value_error)?,
            outputs: History::new(keep_history),
        })
    }
    fn append(&mut self, high: f64, low: f64, close: f64) -> f64 {
        let value = self.inner.append(high, low, close);
        self.outputs.push(value);
        value
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let high = high.as_slice()?;
        let low = low.as_slice()?;
        let close = close.as_slice()?;
        py.detach(|| {
            self.inner
                .extend_slices_into(high, low, close, &mut self.outputs.lend())
        })
        .map_err(py_value_error)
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
