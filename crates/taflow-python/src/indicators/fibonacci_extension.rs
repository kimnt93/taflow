use crate::conversion::AlignedArray1;
use crate::conversion::Columns5;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{FibonacciExtension as State, FibonacciExtensionValue};

#[pyclass]
pub struct FibonacciExtension {
    inner: State,
    extension_1272: History<f64>,
    extension_1414: History<f64>,
    extension_1618: History<f64>,
    extension_2000: History<f64>,
    extension_2618: History<f64>,
}

#[pymethods]
impl FibonacciExtension {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            extension_1272: History::new(keep_history),
            extension_1414: History::new(keep_history),
            extension_1618: History::new(keep_history),
            extension_2000: History::new(keep_history),
            extension_2618: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64, f64, f64, f64)> {
        let result = self.inner.append(high, low);
        let value = result.unwrap_or(FibonacciExtensionValue {
            extension_1272: f64::NAN,
            extension_1414: f64::NAN,
            extension_1618: f64::NAN,
            extension_2000: f64::NAN,
            extension_2618: f64::NAN,
        });
        self.extension_1272.push(value.extension_1272);
        self.extension_1414.push(value.extension_1414);
        self.extension_1618.push(value.extension_1618);
        self.extension_2000.push(value.extension_2000);
        self.extension_2618.push(value.extension_2618);
        result.map(|value| {
            (
                value.extension_1272,
                value.extension_1414,
                value.extension_1618,
                value.extension_2000,
                value.extension_2618,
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

    fn compute<'py>(&self, py: Python<'py>) -> Columns5<'py> {
        (
            PyArray1::from_vec(py, self.extension_1272.newest().to_vec()),
            PyArray1::from_vec(py, self.extension_1414.newest().to_vec()),
            PyArray1::from_vec(py, self.extension_1618.newest().to_vec()),
            PyArray1::from_vec(py, self.extension_2000.newest().to_vec()),
            PyArray1::from_vec(py, self.extension_2618.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64, f64)> {
        self.inner.value().map(|value| {
            (
                value.extension_1272,
                value.extension_1414,
                value.extension_1618,
                value.extension_2000,
                value.extension_2618,
            )
        })
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.extension_1272.clear();
        self.extension_1414.clear();
        self.extension_1618.clear();
        self.extension_2000.clear();
        self.extension_2618.clear();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
