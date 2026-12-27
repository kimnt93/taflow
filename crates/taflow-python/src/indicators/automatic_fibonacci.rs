use crate::conversion::AlignedArray1;
use crate::conversion::Columns7;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{AutomaticFibonacci as State, AutomaticFibonacciValue};

#[pyclass]
pub struct AutomaticFibonacci {
    inner: State,
    level_000: History<f64>,
    level_236: History<f64>,
    level_382: History<f64>,
    level_500: History<f64>,
    level_618: History<f64>,
    level_786: History<f64>,
    level_100: History<f64>,
}

#[pymethods]
impl AutomaticFibonacci {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            level_000: History::new(keep_history),
            level_236: History::new(keep_history),
            level_382: History::new(keep_history),
            level_500: History::new(keep_history),
            level_618: History::new(keep_history),
            level_786: History::new(keep_history),
            level_100: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64, f64, f64, f64, f64, f64)> {
        let result = self.inner.append(high, low);
        let value = result.unwrap_or(AutomaticFibonacciValue {
            level_000: f64::NAN,
            level_236: f64::NAN,
            level_382: f64::NAN,
            level_500: f64::NAN,
            level_618: f64::NAN,
            level_786: f64::NAN,
            level_100: f64::NAN,
        });
        self.level_000.push(value.level_000);
        self.level_236.push(value.level_236);
        self.level_382.push(value.level_382);
        self.level_500.push(value.level_500);
        self.level_618.push(value.level_618);
        self.level_786.push(value.level_786);
        self.level_100.push(value.level_100);
        result.map(|value| {
            (
                value.level_000,
                value.level_236,
                value.level_382,
                value.level_500,
                value.level_618,
                value.level_786,
                value.level_100,
            )
        })
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let high = high.as_slice()?;
        let low = low.as_slice()?;
        if high.len() != low.len() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "high and low inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            for index in 0..high.len() {
                self.append(high[index], low[index]);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns7<'py> {
        (
            PyArray1::from_vec(py, self.level_000.newest().to_vec()),
            PyArray1::from_vec(py, self.level_236.newest().to_vec()),
            PyArray1::from_vec(py, self.level_382.newest().to_vec()),
            PyArray1::from_vec(py, self.level_500.newest().to_vec()),
            PyArray1::from_vec(py, self.level_618.newest().to_vec()),
            PyArray1::from_vec(py, self.level_786.newest().to_vec()),
            PyArray1::from_vec(py, self.level_100.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64, f64, f64, f64)> {
        self.inner.value().map(|value| {
            (
                value.level_000,
                value.level_236,
                value.level_382,
                value.level_500,
                value.level_618,
                value.level_786,
                value.level_100,
            )
        })
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.level_000.clear();
        self.level_236.clear();
        self.level_382.clear();
        self.level_500.clear();
        self.level_618.clear();
        self.level_786.clear();
        self.level_100.clear();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
