use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::stream::VolumePriceTrend;

#[pyclass]
pub struct VolumePriceTrendOperator {
    inner: VolumePriceTrend,
    values: History<f64>,
}

#[pymethods]
impl VolumePriceTrendOperator {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: VolumePriceTrend::new(),
            values: History::new(keep_history),
        }
    }
    fn append(&mut self, close: f64, volume: f64) -> Option<f64> {
        let value = self.inner.append(close, volume);
        self.values.push(value.unwrap_or(f64::NAN));
        value
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        close: AlignedArray1<f64>,
        volume: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (close, volume) = (close.as_slice()?, volume.as_slice()?);
        if close.len() != volume.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for (&close, &volume) in close.iter().zip(volume) {
                self.append(close, volume);
            }
        });
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.values.newest().to_vec())
    }
    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.values.clear();
    }
    fn __len__(&self) -> usize {
        self.values.len()
    }
}
