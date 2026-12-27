//! Python lifecycle for the Commodity Channel Index (CCI).

use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::CommodityChannelIndex as NativeCommodityChannelIndex;

use crate::conversion::to_py_array;

/// Persistent CCI with aligned HLC bulk input and scalar continuation.
#[pyclass]
pub struct CommodityChannelIndex {
    inner: NativeCommodityChannelIndex,
    outputs: History<f64>,
    timeperiod: usize,
}

#[pymethods]
impl CommodityChannelIndex {
    #[new]
    #[pyo3(signature = (timeperiod=14, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: NativeCommodityChannelIndex::new(timeperiod)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            outputs: History::new(keep_history),
            timeperiod,
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64) -> Option<f64> {
        let value = self.inner.append(high, low, close);
        self.outputs.push(value.unwrap_or(f64::NAN));
        value
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let high = high.as_slice()?;
        let low = low.as_slice()?;
        let close = close.as_slice()?;
        let outputs = &mut self.outputs.lend();
        let inner = &mut self.inner;
        py.detach(|| {
            let values = inner.extend_slice(high, low, close)?;
            outputs.extend(values.into_iter().map(|value| value.unwrap_or(f64::NAN)));
            Ok(())
        })
        .map_err(|error: taflow::error::TaError| PyValueError::new_err(error.to_string()))?;
        Ok(())
    }

    fn compute(&self, py: Python<'_>) -> Py<PyArray1<f64>> {
        to_py_array(py, self.outputs.newest().to_vec())
    }

    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }

    #[getter]
    fn timeperiod(&self) -> usize {
        self.timeperiod
    }

    fn __len__(&self) -> usize {
        self.outputs.len()
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.outputs.clear();
    }
}
