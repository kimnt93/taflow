use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{LinearRegressionChannel as State, LinearRegressionChannelValue};

#[pyclass]
pub struct LinearRegressionChannel {
    inner: State,
    upper: History<f64>,
    middle: History<f64>,
    lower: History<f64>,
}

#[pymethods]
impl LinearRegressionChannel {
    #[new]
    #[pyo3(signature = (period, multiplier, *, keep_history=None))]
    fn new(period: usize, multiplier: f64, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(period, multiplier)
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            upper: History::new(keep_history),
            middle: History::new(keep_history),
            lower: History::new(keep_history),
        })
    }
    fn append(&mut self, input: f64) -> Option<(f64, f64, f64)> {
        let result = self.inner.append(input);
        let value = result.unwrap_or(LinearRegressionChannelValue {
            upper: f64::NAN,
            middle: f64::NAN,
            lower: f64::NAN,
        });
        self.upper.push(value.upper);
        self.middle.push(value.middle);
        self.lower.push(value.lower);
        result.map(|value| (value.upper, value.middle, value.lower))
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| {
            for &value in input {
                self.append(value);
            }
        });
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_vec(py, self.upper.newest().to_vec()),
            PyArray1::from_vec(py, self.middle.newest().to_vec()),
            PyArray1::from_vec(py, self.lower.newest().to_vec()),
        )
    }
    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.upper, value.middle, value.lower))
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.upper.clear();
        self.middle.clear();
        self.lower.clear();
    }
    fn __len__(&self) -> usize {
        self.upper.len()
    }
}
