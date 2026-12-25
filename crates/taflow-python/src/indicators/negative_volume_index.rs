use crate::conversion::AlignedArray1;
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::stream::NegativeVolumeIndex;
#[pyclass]
pub struct NegativeVolumeIndexOperator {
    inner: NegativeVolumeIndex,
    values: Vec<f64>,
}
#[pymethods]
impl NegativeVolumeIndexOperator {
    #[new]
    fn new() -> Self {
        Self {
            inner: NegativeVolumeIndex::new(),
            values: Vec::new(),
        }
    }
    fn append(&mut self, close: f64, volume: f64) -> f64 {
        let value = self.inner.append(close, volume);
        self.values.push(value);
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
            return Err(pyo3::exceptions::PyValueError::new_err(
                "inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            for (&c, &v) in close.iter().zip(volume) {
                self.append(c, v);
            }
        });
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.values.clone())
    }
    #[getter]
    fn value(&self) -> f64 {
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
