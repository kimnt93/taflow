use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::ForceIndex;

#[pyclass]
pub struct ForceIndexOperator {
    inner: ForceIndex,
    outputs: History<f64>,
}

#[pymethods]
impl ForceIndexOperator {
    #[new]
    #[pyo3(signature = (period, *, keep_history=None))]
    fn new(period: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: ForceIndex::new(period)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            outputs: History::new(keep_history),
        })
    }
    fn append(&mut self, close: f64, volume: f64) -> Option<f64> {
        let value = self.inner.append(close, volume);
        self.outputs.push(value.unwrap_or(f64::NAN));
        value
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        close: AlignedArray1<f64>,
        volume: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (c, v) = (close.as_slice()?, volume.as_slice()?);
        if c.len() != v.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for (&c, &v) in c.iter().zip(v) {
                self.append(c, v);
            }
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
        self.inner.len()
    }
}
