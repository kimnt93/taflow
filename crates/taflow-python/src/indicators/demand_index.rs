use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::DemandIndex as State;
#[pyclass]
pub struct DemandIndex {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl DemandIndex {
    #[new]
    #[pyo3(signature = (timeperiod=10, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(timeperiod).map_err(|e| PyValueError::new_err(e.to_string()))?,
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, high: f64, low: f64, close: f64, volume: f64) -> Option<f64> {
        let v = self.inner.append(high, low, close, volume);
        self.output.push(v.unwrap_or(f64::NAN));
        v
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
            return Err(PyValueError::new_err(
                "OHLCV inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            for (((h, l), c), v) in high.iter().zip(low).zip(close).zip(volume) {
                self.append(*h, *l, *c, *v);
            }
        });
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.output.newest().to_vec())
    }
    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.output.clear()
    }
    fn __len__(&self) -> usize {
        self.output.len()
    }
}
