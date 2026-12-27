use crate::conversion::AlignedArray1;
use crate::conversion::Columns5;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{DoubleBollingerBands as State, DoubleBollingerBandsValue};

#[pyclass]
pub struct DoubleBollingerBands {
    inner: State,
    upper_outer: History<f64>,
    upper_inner: History<f64>,
    middle: History<f64>,
    lower_inner: History<f64>,
    lower_outer: History<f64>,
}

#[pymethods]
impl DoubleBollingerBands {
    #[new]
    #[pyo3(signature = (period, inner_multiplier, outer_multiplier, *, keep_history=None))]
    fn new(
        period: usize,
        inner_multiplier: f64,
        outer_multiplier: f64,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(period, inner_multiplier, outer_multiplier)
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            upper_outer: History::new(keep_history),
            upper_inner: History::new(keep_history),
            middle: History::new(keep_history),
            lower_inner: History::new(keep_history),
            lower_outer: History::new(keep_history),
        })
    }

    fn append(&mut self, input: f64) -> Option<(f64, f64, f64, f64, f64)> {
        let result = self.inner.append(input);
        let value = result.unwrap_or(DoubleBollingerBandsValue {
            upper_outer: f64::NAN,
            upper_inner: f64::NAN,
            middle: f64::NAN,
            lower_inner: f64::NAN,
            lower_outer: f64::NAN,
        });
        self.upper_outer.push(value.upper_outer);
        self.upper_inner.push(value.upper_inner);
        self.middle.push(value.middle);
        self.lower_inner.push(value.lower_inner);
        self.lower_outer.push(value.lower_outer);
        result.map(|value| {
            (
                value.upper_outer,
                value.upper_inner,
                value.middle,
                value.lower_inner,
                value.lower_outer,
            )
        })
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

    fn compute<'py>(&self, py: Python<'py>) -> Columns5<'py> {
        (
            PyArray1::from_vec(py, self.upper_outer.newest().to_vec()),
            PyArray1::from_vec(py, self.upper_inner.newest().to_vec()),
            PyArray1::from_vec(py, self.middle.newest().to_vec()),
            PyArray1::from_vec(py, self.lower_inner.newest().to_vec()),
            PyArray1::from_vec(py, self.lower_outer.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64, f64)> {
        self.inner.value().map(|value| {
            (
                value.upper_outer,
                value.upper_inner,
                value.middle,
                value.lower_inner,
                value.lower_outer,
            )
        })
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.upper_outer.clear();
        self.upper_inner.clear();
        self.middle.clear();
        self.lower_inner.clear();
        self.lower_outer.clear();
    }
    fn __len__(&self) -> usize {
        self.middle.len()
    }
}
