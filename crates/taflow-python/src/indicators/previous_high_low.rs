use crate::conversion::AlignedArray1;
use crate::conversion::Columns4;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::PreviousHighLow;

#[pyclass]
pub struct PreviousHighLowOperator {
    inner: PreviousHighLow,
    prev_high: History<f64>,
    prev_low: History<f64>,
    broken_high: History<f64>,
    broken_low: History<f64>,
}

#[pymethods]
impl PreviousHighLowOperator {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: PreviousHighLow::new(),
            prev_high: History::new(keep_history),
            prev_low: History::new(keep_history),
            broken_high: History::new(keep_history),
            broken_low: History::new(keep_history),
        }
    }

    fn append(&mut self, new_session: bool, high: f64, low: f64) -> (f64, f64, f64, f64) {
        let value = self.inner.append(new_session, high, low);
        self.prev_high.push(value.prev_high);
        self.prev_low.push(value.prev_low);
        self.broken_high.push(value.broken_high);
        self.broken_low.push(value.broken_low);
        (
            value.prev_high,
            value.prev_low,
            value.broken_high,
            value.broken_low,
        )
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        new_session: AlignedArray1<bool>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (new_session, high, low) = (new_session.as_slice()?, high.as_slice()?, low.as_slice()?);
        if new_session.len() != high.len() || high.len() != low.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for ((&new_session, &high), &low) in new_session.iter().zip(high).zip(low) {
                self.append(new_session, high, low);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns4<'py> {
        (
            PyArray1::from_vec(py, self.prev_high.newest().to_vec()),
            PyArray1::from_vec(py, self.prev_low.newest().to_vec()),
            PyArray1::from_vec(py, self.broken_high.newest().to_vec()),
            PyArray1::from_vec(py, self.broken_low.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64)> {
        self.inner.value().map(|value| {
            (
                value.prev_high,
                value.prev_low,
                value.broken_high,
                value.broken_low,
            )
        })
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.prev_high.clear();
        self.prev_low.clear();
        self.broken_high.clear();
        self.broken_low.clear();
    }
    fn __len__(&self) -> usize {
        self.prev_high.len()
    }
}
