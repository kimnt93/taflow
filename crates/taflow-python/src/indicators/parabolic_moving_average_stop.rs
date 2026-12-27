use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::{ParabolicMovingAverageStop as State, ParabolicMovingAverageStopValue};

/// Python boundary for the canonical Rust PMAX state.
#[pyclass]
pub struct ParabolicMovingAverageStop {
    inner: State,
    stops: History<f64>,
    trends: History<i32>,
}

#[pymethods]
impl ParabolicMovingAverageStop {
    #[new]
    #[pyo3(signature = (length=10, multiplier=3.0, *, keep_history=None))]
    fn new(length: usize, multiplier: f64, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(length, multiplier)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            stops: History::new(keep_history),
            trends: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64) -> Option<(f64, i32)> {
        let value = self.inner.append(high, low, close);
        if let Some(value) = value {
            self.stops.push(value.stop);
            self.trends.push(value.trend);
            Some((value.stop, value.trend))
        } else {
            self.stops.push(f64::NAN);
            self.trends.push(0);
            None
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
        let (inner, stops, trends) = (
            &mut self.inner,
            &mut self.stops.lend(),
            &mut self.trends.lend(),
        );
        py.detach(|| {
            inner
                .extend_slice_into(high, low, close, stops, trends)
                .map_err(|error| PyValueError::new_err(error.to_string()))
        })
    }

    fn compute<'py>(
        &self,
        py: Python<'py>,
    ) -> (Bound<'py, PyArray1<f64>>, Bound<'py, PyArray1<i32>>) {
        (
            PyArray1::from_vec(py, self.stops.newest().to_vec()),
            PyArray1::from_vec(py, self.trends.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, i32)> {
        self.inner
            .value()
            .map(|value: ParabolicMovingAverageStopValue| (value.stop, value.trend))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.stops.clear();
        self.trends.clear();
    }

    fn __len__(&self) -> usize {
        self.stops.len()
    }
}
