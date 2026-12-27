use crate::conversion::AlignedArray1;
use crate::conversion::Columns4;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{FibonacciChannel as State, FibonacciChannelValue};

#[pyclass]
pub struct FibonacciChannel {
    inner: State,
    lower: History<f64>,
    retracement_382: History<f64>,
    retracement_618: History<f64>,
    upper: History<f64>,
}

#[pymethods]
impl FibonacciChannel {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            lower: History::new(keep_history),
            retracement_382: History::new(keep_history),
            retracement_618: History::new(keep_history),
            upper: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64, f64, f64)> {
        let result = self.inner.append(high, low);
        let value = result.unwrap_or(FibonacciChannelValue {
            base: f64::NAN,
            level_618: f64::NAN,
            level_1000: f64::NAN,
            level_1618: f64::NAN,
        });
        self.lower.push(value.base);
        self.retracement_382.push(value.level_618);
        self.retracement_618.push(value.level_1000);
        self.upper.push(value.level_1618);
        result.map(|value| {
            (
                value.base,
                value.level_618,
                value.level_1000,
                value.level_1618,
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

    fn compute<'py>(&self, py: Python<'py>) -> Columns4<'py> {
        (
            PyArray1::from_vec(py, self.lower.newest().to_vec()),
            PyArray1::from_vec(py, self.retracement_382.newest().to_vec()),
            PyArray1::from_vec(py, self.retracement_618.newest().to_vec()),
            PyArray1::from_vec(py, self.upper.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64)> {
        self.inner.value().map(|value| {
            (
                value.base,
                value.level_618,
                value.level_1000,
                value.level_1618,
            )
        })
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.lower.clear();
        self.retracement_382.clear();
        self.retracement_618.clear();
        self.upper.clear();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
