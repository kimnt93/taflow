use crate::conversion::AlignedArray1;
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::RoofingFilter as State;
#[pyclass]
pub struct RoofingFilter {
    inner: State,
    output: Vec<f64>,
}
#[pymethods]
impl RoofingFilter {
    #[new]
    fn new(low_period: usize, high_period: usize) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(low_period, high_period)
                .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?,
            output: Vec::new(),
        })
    }
    fn append(&mut self, x: f64) -> Option<f64> {
        let v = self.inner.append(x);
        self.output.push(v.unwrap_or(f64::NAN));
        v
    }
    fn extend(&mut self, py: Python<'_>, x: AlignedArray1<f64>) -> PyResult<()> {
        let x = x.as_slice()?;
        py.detach(|| {
            for &a in x {
                self.append(a);
            }
        });
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.output.clone())
    }
    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.output.clear();
    }
    fn __len__(&self) -> usize {
        self.output.len()
    }
}
