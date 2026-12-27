use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::RollingMidprice as State;

#[pyclass]
pub struct RollingMidprice {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl RollingMidprice {
    #[new]
    #[pyo3(signature = (timeperiod=14, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(timeperiod).map_err(|e| PyValueError::new_err(e.to_string()))?,
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, high: f64, low: f64) -> Option<f64> {
        let value = self.inner.append(high, low);
        self.output.push(value.unwrap_or(f64::NAN));
        value
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low) = (high.as_slice()?, low.as_slice()?);
        py.detach(|| {
            self.inner
                .extend_slices_into(high, low, &mut self.output.lend())
                .map_err(|e| PyValueError::new_err(e.to_string()))
        })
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
        self.output.clear();
    }
    fn __len__(&self) -> usize {
        self.output.len()
    }
}
