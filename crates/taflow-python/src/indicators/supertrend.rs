use crate::conversion::AlignedArray1;
use crate::conversion::Columns4;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::Supertrend;

#[pyclass]
pub struct SupertrendOperator {
    inner: Supertrend,
    trend: History<f64>,
    direction: History<f64>,
    long: History<f64>,
    short: History<f64>,
}

#[pymethods]
impl SupertrendOperator {
    #[new]
    #[pyo3(signature = (timeperiod=7, multiplier=3.0, *, keep_history=None))]
    fn new(
        timeperiod: usize,
        multiplier: f64,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Supertrend::new(timeperiod, multiplier)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            trend: History::new(keep_history),
            direction: History::new(keep_history),
            long: History::new(keep_history),
            short: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64) -> Option<(f64, f64, f64, f64)> {
        let value = self.inner.append(high, low, close);
        match value {
            Some(value) => {
                self.trend.push(value.trend);
                self.direction.push(value.direction);
                self.long.push(value.long);
                self.short.push(value.short);
                Some((value.trend, value.direction, value.long, value.short))
            }
            None => {
                self.trend.push(f64::NAN);
                self.direction.push(f64::NAN);
                self.long.push(f64::NAN);
                self.short.push(f64::NAN);
                None
            }
        }
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low, close) = (high.as_slice()?, low.as_slice()?, close.as_slice()?);
        if high.len() != low.len() || high.len() != close.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for ((&high, &low), &close) in high.iter().zip(low).zip(close) {
                self.append(high, low, close);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns4<'py> {
        (
            PyArray1::from_vec(py, self.trend.newest().to_vec()),
            PyArray1::from_vec(py, self.direction.newest().to_vec()),
            PyArray1::from_vec(py, self.long.newest().to_vec()),
            PyArray1::from_vec(py, self.short.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.trend, value.direction, value.long, value.short))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.trend.clear();
        self.direction.clear();
        self.long.clear();
        self.short.clear();
    }
    fn __len__(&self) -> usize {
        self.trend.len()
    }
}
