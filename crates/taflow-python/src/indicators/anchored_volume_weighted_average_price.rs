use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::AnchoredVolumeWeightedAveragePrice as AnchoredVolumeWeightedAveragePriceState;

/// Python boundary for the canonical Rust anchored VWAP state.
#[pyclass]
pub struct AnchoredVolumeWeightedAveragePrice {
    inner: AnchoredVolumeWeightedAveragePriceState,
    average: History<f64>,
    upper: History<f64>,
    lower: History<f64>,
}

#[pymethods]
impl AnchoredVolumeWeightedAveragePrice {
    #[new]
    #[pyo3(signature = (standard_deviation_multiplier=1.0, *, keep_history=None))]
    fn new(
        standard_deviation_multiplier: f64,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: AnchoredVolumeWeightedAveragePriceState::new(standard_deviation_multiplier)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            average: History::new(keep_history),
            upper: History::new(keep_history),
            lower: History::new(keep_history),
        })
    }

    fn append(
        &mut self,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
        anchor: bool,
    ) -> (f64, f64, f64) {
        let value = self.inner.append(high, low, close, volume, anchor);
        self.average.push(value.volume_weighted_average_price);
        self.upper.push(value.upper_band);
        self.lower.push(value.lower_band);
        (
            value.volume_weighted_average_price,
            value.upper_band,
            value.lower_band,
        )
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
        volume: AlignedArray1<f64>,
        anchor: AlignedArray1<bool>,
    ) -> PyResult<()> {
        let (high, low, close, volume, anchor) = (
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
            volume.as_slice()?,
            anchor.as_slice()?,
        );
        let inner = &mut self.inner;
        let average = &mut self.average.lend();
        let upper = &mut self.upper.lend();
        let lower = &mut self.lower.lend();
        py.detach(|| {
            inner.extend_slices_into(high, low, close, volume, anchor, average, upper, lower)
        })
        .map_err(|error| PyValueError::new_err(error.to_string()))
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_vec(py, self.average.newest().to_vec()),
            PyArray1::from_vec(py, self.upper.newest().to_vec()),
            PyArray1::from_vec(py, self.lower.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner.value().map(|value| {
            (
                value.volume_weighted_average_price,
                value.upper_band,
                value.lower_band,
            )
        })
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.average.clear();
        self.upper.clear();
        self.lower.clear();
    }

    fn __len__(&self) -> usize {
        self.average.len()
    }
}
