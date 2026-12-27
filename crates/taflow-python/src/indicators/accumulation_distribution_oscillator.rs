use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::AccumulationDistributionOscillator as State;

#[pyclass]
pub struct AccumulationDistributionOscillator {
    inner: State,
    outputs: History<f64>,
}

#[pymethods]
impl AccumulationDistributionOscillator {
    #[new]
    #[pyo3(signature = (fastperiod=3, slowperiod=10, *, keep_history=None))]
    fn new(
        fastperiod: usize,
        slowperiod: usize,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(fastperiod, slowperiod)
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
        let (high, low, close, volume) = (
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
            volume.as_slice()?,
        );
        if [low.len(), close.len(), volume.len()]
            .iter()
            .any(|&len| len != high.len())
        {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            self.inner
                .extend_slices_into(high, low, close, volume, &mut self.outputs.lend())
        })
        .map_err(|error| PyValueError::new_err(error.to_string()))?;
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.outputs.newest().to_vec())
    }
    fn __len__(&self) -> usize {
        self.outputs.len()
    }
    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.outputs.clear();
    }
}
