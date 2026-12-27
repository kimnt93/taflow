use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{GoldenPocket as State, GoldenPocketValue};

#[pyclass]
pub struct GoldenPocket {
    inner: State,
    lower: History<f64>,
    midpoint: History<f64>,
    upper: History<f64>,
}

#[pymethods]
impl GoldenPocket {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            lower: History::new(keep_history),
            midpoint: History::new(keep_history),
            upper: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64, f64)> {
        let result = self.inner.append(high, low);
        let value = result.unwrap_or(GoldenPocketValue {
            low: f64::NAN,
            mid: f64::NAN,
            high: f64::NAN,
        });
        self.lower.push(value.low);
        self.midpoint.push(value.mid);
        self.upper.push(value.high);
        result.map(|value| (value.low, value.mid, value.high))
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
            PyArray1::from_vec(py, self.lower.newest().to_vec()),
            PyArray1::from_vec(py, self.midpoint.newest().to_vec()),
            PyArray1::from_vec(py, self.upper.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.low, value.mid, value.high))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.lower.clear();
        self.midpoint.clear();
        self.upper.clear();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
