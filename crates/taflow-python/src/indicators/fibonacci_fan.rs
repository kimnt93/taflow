use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{FibonacciFan as State, FibonacciFanValue};

#[pyclass]
pub struct FibonacciFan {
    inner: State,
    fan_382: History<f64>,
    fan_500: History<f64>,
    fan_618: History<f64>,
}

#[pymethods]
impl FibonacciFan {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            fan_382: History::new(keep_history),
            fan_500: History::new(keep_history),
            fan_618: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64, f64)> {
        let result = self.inner.append(high, low);
        let value = result.unwrap_or(FibonacciFanValue {
            fan_382: f64::NAN,
            fan_500: f64::NAN,
            fan_618: f64::NAN,
        });
        self.fan_382.push(value.fan_382);
        self.fan_500.push(value.fan_500);
        self.fan_618.push(value.fan_618);
        result.map(|value| (value.fan_382, value.fan_500, value.fan_618))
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
            PyArray1::from_vec(py, self.fan_382.newest().to_vec()),
            PyArray1::from_vec(py, self.fan_500.newest().to_vec()),
            PyArray1::from_vec(py, self.fan_618.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.fan_382, value.fan_500, value.fan_618))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.fan_382.clear();
        self.fan_500.clear();
        self.fan_618.clear();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
