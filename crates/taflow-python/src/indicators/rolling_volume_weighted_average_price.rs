use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::RollingVolumeWeightedAveragePrice;

#[pyclass]
pub struct RollingVolumeWeightedAveragePriceOperator {
    inner: RollingVolumeWeightedAveragePrice,
    outputs: History<f64>,
}

#[pymethods]
impl RollingVolumeWeightedAveragePriceOperator {
    #[new]
    #[pyo3(signature = (timeperiod, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: RollingVolumeWeightedAveragePrice::new(timeperiod)
                .map_err(|e| PyValueError::new_err(e.to_string()))?,
            outputs: History::new(keep_history),
        })
    }
    fn append(&mut self, high: f64, low: f64, close: f64, volume: f64) -> Option<f64> {
        let value = self.inner.append(high, low, close, volume);
        self.outputs.push(value.unwrap_or(f64::NAN));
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
        let (h, l, c, v) = (
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
            volume.as_slice()?,
        );
        if h.len() != l.len() || h.len() != c.len() || h.len() != v.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for (((&h, &l), &c), &v) in h.iter().zip(l).zip(c).zip(v) {
                self.append(h, l, c, v);
            }
        });
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.outputs.newest().to_vec())
    }
    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.outputs.clear();
    }
    fn __len__(&self) -> usize {
        self.outputs.len()
    }
}
