use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::EqualHighsLows;

#[pyclass]
pub struct EqualHighsLowsOperator {
    inner: EqualHighsLows,
    eqh: History<f64>,
    eql: History<f64>,
    level: History<f64>,
}

#[pymethods]
impl EqualHighsLowsOperator {
    #[new]
    #[pyo3(signature = (eq_len=3, atr_period=200, eq_threshold=0.1, *, keep_history=None))]
    fn new(
        eq_len: usize,
        atr_period: usize,
        eq_threshold: f64,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: EqualHighsLows::new(eq_len, atr_period, eq_threshold)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            eqh: History::new(keep_history),
            eql: History::new(keep_history),
            level: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64) -> (f64, f64, f64) {
        let value = self.inner.append(high, low, close);
        self.eqh.push(value.eqh);
        self.eql.push(value.eql);
        self.level.push(value.level);
        (value.eqh, value.eql, value.level)
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low, close) = (high.as_slice()?, low.as_slice()?, close.as_slice()?);
        if high.len() != low.len() || low.len() != close.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for ((&high, &low), &close) in high.iter().zip(low).zip(close) {
                self.append(high, low, close);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_vec(py, self.eqh.newest().to_vec()),
            PyArray1::from_vec(py, self.eql.newest().to_vec()),
            PyArray1::from_vec(py, self.level.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.eqh, value.eql, value.level))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.eqh.clear();
        self.eql.clear();
        self.level.clear();
    }
    fn __len__(&self) -> usize {
        self.eqh.len()
    }
}
