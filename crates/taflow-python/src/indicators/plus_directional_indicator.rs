use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use crate::state_api::py_value_error;
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::PlusDirectionalIndicator as NativePlusDirectionalIndicator;
#[pyclass]
pub struct PlusDirectionalIndicator {
    inner: NativePlusDirectionalIndicator,
    outputs: History<f64>,
}
#[pymethods]
impl PlusDirectionalIndicator {
    #[new]
    #[pyo3(signature = (timeperiod=14, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: NativePlusDirectionalIndicator::new(timeperiod)
                .map_err(|e| PyValueError::new_err(e.to_string()))?,
            outputs: History::new(keep_history),
        })
    }
    fn append(&mut self, high: f64, low: f64, close: f64) -> Option<f64> {
        let v = self.inner.append(high, low, close);
        self.outputs.push(v.unwrap_or(f64::NAN));
        v
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let h = high.as_slice()?;
        let l = low.as_slice()?;
        let c = close.as_slice()?;
        if h.len() != l.len() || h.len() != c.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        let outputs = &mut self.outputs.lend();
        let inner = &mut self.inner;
        py.detach(|| inner.try_extend_slices_into(h, l, c, outputs))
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
