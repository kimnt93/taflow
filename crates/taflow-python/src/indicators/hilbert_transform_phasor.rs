use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{
    HilbertTransformPhasor as NativeHilbertTransformPhasor, HilbertTransformPhasorValue,
};

#[pyclass]
pub struct HilbertTransformPhasor {
    inner: NativeHilbertTransformPhasor,
    inphase: History<f64>,
    quadrature: History<f64>,
}

#[pymethods]
impl HilbertTransformPhasor {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: NativeHilbertTransformPhasor::new(),
            inphase: History::new(keep_history),
            quadrature: History::new(keep_history),
        }
    }
    fn append(&mut self, input: f64) -> Option<(f64, f64)> {
        let value = self.inner.append(input);
        let (inphase, quadrature) = value
            .map(|v| (v.inphase, v.quadrature))
            .unwrap_or((f64::NAN, f64::NAN));
        self.inphase.push(inphase);
        self.quadrature.push(quadrature);
        value.map(|v| (v.inphase, v.quadrature))
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        let inner = &mut self.inner;
        let inphase = &mut self.inphase.lend();
        let quadrature = &mut self.quadrature.lend();
        py.detach(|| inner.extend_slice_into(input, inphase, quadrature));
        Ok(())
    }
    fn compute(&self, py: Python<'_>) -> (Py<PyArray1<f64>>, Py<PyArray1<f64>>) {
        (
            to_py_array(py, self.inphase.newest().to_vec()),
            to_py_array(py, self.quadrature.newest().to_vec()),
        )
    }
    #[getter]
    fn value(&self) -> Option<(f64, f64)> {
        self.inner.value().map(
            |HilbertTransformPhasorValue {
                 inphase,
                 quadrature,
             }| (inphase, quadrature),
        )
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.inphase.clear();
        self.quadrature.clear();
    }
    fn __len__(&self) -> usize {
        self.inphase.len()
    }
}
