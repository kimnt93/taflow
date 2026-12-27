use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::ChaikinMoneyFlow;

#[pyclass]
pub struct ChaikinMoneyFlowOperator {
    inner: ChaikinMoneyFlow,
    values: History<f64>,
}

#[pymethods]
impl ChaikinMoneyFlowOperator {
    #[new]
    #[pyo3(signature = (period=20, *, keep_history=None))]
    fn new(period: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: ChaikinMoneyFlow::new(period)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            values: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64, volume: f64) -> Option<f64> {
        let value = self.inner.append(high, low, close, volume);
        self.values.push(value.unwrap_or(f64::NAN));
        value
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
        volume: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low, close, volume) = (
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
            volume.as_slice()?,
        );
        if high.len() != low.len() || high.len() != close.len() || high.len() != volume.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for (((&h, &l), &c), &v) in high.iter().zip(low).zip(close).zip(volume) {
                self.append(h, l, c, v);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.values.newest().to_vec())
    }

    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.values.clear();
    }
    fn __len__(&self) -> usize {
        self.values.len()
    }
}
