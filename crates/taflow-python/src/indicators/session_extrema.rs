use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::SessionExtrema;

#[pyclass]
pub struct SessionExtremaOperator {
    inner: SessionExtrema,
    highs: History<f64>,
    lows: History<f64>,
}

#[pymethods]
impl SessionExtremaOperator {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: SessionExtrema::new(),
            highs: History::new(keep_history),
            lows: History::new(keep_history),
        }
    }

    fn append(&mut self, new_session: bool, high: f64, low: f64) -> (f64, f64) {
        let value = self.inner.append(new_session, high, low);
        self.highs.push(value.high);
        self.lows.push(value.low);
        (value.high, value.low)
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

    fn compute<'py>(
        &self,
        py: Python<'py>,
    ) -> (Bound<'py, PyArray1<f64>>, Bound<'py, PyArray1<f64>>) {
        (
            PyArray1::from_vec(py, self.highs.newest().to_vec()),
            PyArray1::from_vec(py, self.lows.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64)> {
        self.inner.value().map(|value| (value.high, value.low))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.highs.clear();
        self.lows.clear();
    }
    fn __len__(&self) -> usize {
        self.highs.len()
    }
}
