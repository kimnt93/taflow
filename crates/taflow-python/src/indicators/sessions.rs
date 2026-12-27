use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::Sessions;

#[pyclass]
pub struct SessionsOperator {
    inner: Sessions,
    active: History<f64>,
    session_high: History<f64>,
    session_low: History<f64>,
}

#[pymethods]
impl SessionsOperator {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: Sessions::new(),
            active: History::new(keep_history),
            session_high: History::new(keep_history),
            session_low: History::new(keep_history),
        }
    }

    fn append(&mut self, new_session: bool, high: f64, low: f64) -> (f64, f64, f64) {
        let value = self.inner.append(new_session, high, low);
        self.active.push(value.active);
        self.session_high.push(value.session_high);
        self.session_low.push(value.session_low);
        (value.active, value.session_high, value.session_low)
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

    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_vec(py, self.active.newest().to_vec()),
            PyArray1::from_vec(py, self.session_high.newest().to_vec()),
            PyArray1::from_vec(py, self.session_low.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.active, value.session_high, value.session_low))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.active.clear();
        self.session_high.clear();
        self.session_low.clear();
    }
    fn __len__(&self) -> usize {
        self.active.len()
    }
}
