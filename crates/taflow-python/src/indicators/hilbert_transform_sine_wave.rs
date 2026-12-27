use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{
    HilbertTransformSineWave as NativeHilbertTransformSineWave, HilbertTransformSineWaveValue,
};

#[pyclass]
pub struct HilbertTransformSineWave {
    inner: NativeHilbertTransformSineWave,
    sine: History<f64>,
    leadsine: History<f64>,
}

#[pymethods]
impl HilbertTransformSineWave {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: NativeHilbertTransformSineWave::new(),
            sine: History::new(keep_history),
            leadsine: History::new(keep_history),
        }
    }
    fn append(&mut self, input: f64) -> Option<(f64, f64)> {
        let value = self.inner.append(input);
        let (sine, leadsine) = value
            .map(|v| (v.sine, v.leadsine))
            .unwrap_or((f64::NAN, f64::NAN));
        self.sine.push(sine);
        self.leadsine.push(leadsine);
        value.map(|v| (v.sine, v.leadsine))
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
    fn compute(&self, py: Python<'_>) -> (Py<PyArray1<f64>>, Py<PyArray1<f64>>) {
        (
            to_py_array(py, self.sine.newest().to_vec()),
            to_py_array(py, self.leadsine.newest().to_vec()),
        )
    }
    #[getter]
    fn value(&self) -> Option<(f64, f64)> {
        self.inner
            .value()
            .map(|HilbertTransformSineWaveValue { sine, leadsine }| (sine, leadsine))
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.sine.clear();
        self.leadsine.clear();
    }
    fn __len__(&self) -> usize {
        self.sine.len()
    }
}
