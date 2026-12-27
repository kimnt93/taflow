use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::KalmanHedgeRatio;

#[pyclass]
pub struct KalmanHedgeRatioOperator {
    inner: KalmanHedgeRatio,
    output: History<f64>,
}

#[pymethods]
impl KalmanHedgeRatioOperator {
    #[new]
    #[pyo3(signature = (delta=1e-4, observation_variance=1e-3, *, keep_history=None))]
    fn new(
        delta: f64,
        observation_variance: f64,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: KalmanHedgeRatio::new(delta, observation_variance)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            output: History::new(keep_history),
        })
    }

    fn append(&mut self, x: f64, y: f64) -> Option<f64> {
        let value = self.inner.append(x, y);
        self.output.push(value.unwrap_or(f64::NAN));
        value
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        x: AlignedArray1<f64>,
        y: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (x, y) = (x.as_slice()?, y.as_slice()?);
        if x.len() != y.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for (&x, &y) in x.iter().zip(y) {
                self.append(x, y);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.output.newest().to_vec())
    }

    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }

    #[getter]
    fn alpha(&self) -> Option<f64> {
        self.inner.alpha()
    }

    #[getter]
    fn innovation(&self) -> Option<f64> {
        self.inner.innovation()
    }

    #[getter]
    fn std(&self) -> Option<f64> {
        self.inner.std()
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.output.clear();
    }

    fn __len__(&self) -> usize {
        self.output.len()
    }
}
