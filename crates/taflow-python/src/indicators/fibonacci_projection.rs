use crate::conversion::AlignedArray1;
use crate::conversion::Columns4;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{FibonacciProjection as State, FibonacciProjectionValue};

#[pyclass]
pub struct FibonacciProjection {
    inner: State,
    projection_618: History<f64>,
    projection_1000: History<f64>,
    projection_1618: History<f64>,
    projection_2618: History<f64>,
}

#[pymethods]
impl FibonacciProjection {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            projection_618: History::new(keep_history),
            projection_1000: History::new(keep_history),
            projection_1618: History::new(keep_history),
            projection_2618: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64, f64, f64)> {
        let result = self.inner.append(high, low);
        let value = result.unwrap_or(FibonacciProjectionValue {
            projection_618: f64::NAN,
            projection_1000: f64::NAN,
            projection_1618: f64::NAN,
            projection_2618: f64::NAN,
        });
        self.projection_618.push(value.projection_618);
        self.projection_1000.push(value.projection_1000);
        self.projection_1618.push(value.projection_1618);
        self.projection_2618.push(value.projection_2618);
        result.map(|value| {
            (
                value.projection_618,
                value.projection_1000,
                value.projection_1618,
                value.projection_2618,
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
            PyArray1::from_vec(py, self.projection_618.newest().to_vec()),
            PyArray1::from_vec(py, self.projection_1000.newest().to_vec()),
            PyArray1::from_vec(py, self.projection_1618.newest().to_vec()),
            PyArray1::from_vec(py, self.projection_2618.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64)> {
        self.inner.value().map(|value| {
            (
                value.projection_618,
                value.projection_1000,
                value.projection_1618,
                value.projection_2618,
            )
        })
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.projection_618.clear();
        self.projection_1000.clear();
        self.projection_1618.clear();
        self.projection_2618.clear();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
