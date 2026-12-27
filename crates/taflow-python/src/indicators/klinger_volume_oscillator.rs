use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::{KlingerVolumeOscillator as State, KlingerVolumeOscillatorValue};

/// Python boundary for the canonical Rust Klinger Volume Oscillator state.
#[pyclass]
pub struct KlingerVolumeOscillator {
    inner: State,
    oscillator: History<f64>,
    signal: History<f64>,
}

#[pymethods]
impl KlingerVolumeOscillator {
    #[new]
    #[pyo3(signature = (fast=34, slow=55, signal=13, *, keep_history=None))]
    fn new(
        fast: usize,
        slow: usize,
        signal: usize,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(fast, slow, signal)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            oscillator: History::new(keep_history),
            signal: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64, volume: f64) -> Option<(f64, f64)> {
        let value = self.inner.append(high, low, close, volume);
        let (oscillator, signal) = self.inner.outputs();
        self.oscillator.push(oscillator);
        self.signal.push(signal);
        value.map(|value| (value.oscillator, value.signal))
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
        let (inner, oscillator, signal) = (
            &mut self.inner,
            &mut self.oscillator.lend(),
            &mut self.signal.lend(),
        );
        py.detach(|| {
            inner
                .extend_slice_into(high, low, close, volume, oscillator, signal)
                .map_err(|error| PyValueError::new_err(error.to_string()))
        })
    }

    fn compute<'py>(
        &self,
        py: Python<'py>,
    ) -> (Bound<'py, PyArray1<f64>>, Bound<'py, PyArray1<f64>>) {
        (
            PyArray1::from_vec(py, self.oscillator.newest().to_vec()),
            PyArray1::from_vec(py, self.signal.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64)> {
        self.inner
            .value()
            .map(|value: KlingerVolumeOscillatorValue| (value.oscillator, value.signal))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.oscillator.clear();
        self.signal.clear();
    }

    fn __len__(&self) -> usize {
        self.oscillator.len()
    }
}
