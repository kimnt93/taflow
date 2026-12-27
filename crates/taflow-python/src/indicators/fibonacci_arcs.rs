use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{FibonacciArcs as State, FibonacciArcsValue};

#[pyclass]
pub struct FibonacciArcs {
    inner: State,
    radius_382: History<f64>,
    radius_500: History<f64>,
    radius_618: History<f64>,
}

#[pymethods]
impl FibonacciArcs {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            radius_382: History::new(keep_history),
            radius_500: History::new(keep_history),
            radius_618: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64, f64)> {
        let result = self.inner.append(high, low);
        let value = result.unwrap_or(FibonacciArcsValue {
            arc_382: f64::NAN,
            arc_500: f64::NAN,
            arc_618: f64::NAN,
        });
        self.radius_382.push(value.arc_382);
        self.radius_500.push(value.arc_500);
        self.radius_618.push(value.arc_618);
        result.map(|value| (value.arc_382, value.arc_500, value.arc_618))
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

    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_vec(py, self.radius_382.newest().to_vec()),
            PyArray1::from_vec(py, self.radius_500.newest().to_vec()),
            PyArray1::from_vec(py, self.radius_618.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.arc_382, value.arc_500, value.arc_618))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.radius_382.clear();
        self.radius_500.clear();
        self.radius_618.clear();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
