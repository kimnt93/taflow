use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{
    HilbertTransformPhasor as NativeHilbertTransformPhasor, HilbertTransformPhasorValue,
};

#[pyclass]
pub struct HilbertTransformPhasor {
    inner: NativeHilbertTransformPhasor,
    inphase: Vec<f64>,
    quadrature: Vec<f64>,
}

#[pymethods]
impl HilbertTransformPhasor {
    #[new]
    fn new() -> Self {
        Self {
            inner: NativeHilbertTransformPhasor::new(),
            inphase: Vec::new(),
            quadrature: Vec::new(),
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
        let inphase = &mut self.inphase;
        let quadrature = &mut self.quadrature;
        py.detach(|| inner.extend_slice_into(input, inphase, quadrature));
        Ok(())
    }
    fn compute(&self, py: Python<'_>) -> (Py<PyArray1<f64>>, Py<PyArray1<f64>>) {
        (
            to_py_array(py, self.inphase.clone()),
            to_py_array(py, self.quadrature.clone()),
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
}
