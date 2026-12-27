use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{FibonacciConfluence as State, FibonacciConfluenceValue};

#[pyclass]
pub struct FibonacciConfluence {
    inner: State,
    retracement: History<f64>,
    extension: History<f64>,
}

#[pymethods]
impl FibonacciConfluence {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            retracement: History::new(keep_history),
            extension: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64)> {
        let result = self.inner.append(high, low);
        let value = result.unwrap_or(FibonacciConfluenceValue {
            price: f64::NAN,
            strength: f64::NAN,
        });
        self.retracement.push(value.price);
        self.extension.push(value.strength);
        result.map(|value| (value.price, value.strength))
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

    fn compute<'py>(
        &self,
        py: Python<'py>,
    ) -> (Bound<'py, PyArray1<f64>>, Bound<'py, PyArray1<f64>>) {
        (
            PyArray1::from_vec(py, self.retracement.newest().to_vec()),
            PyArray1::from_vec(py, self.extension.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.price, value.strength))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.retracement.clear();
        self.extension.clear();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
