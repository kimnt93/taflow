use crate::conversion::AlignedArray1;
use crate::conversion::Columns5;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::{OrderBlock, OrderBlockExtent};

#[pyclass]
pub struct OrderBlockOperator {
    inner: OrderBlock,
    ob: History<f64>,
    top: History<f64>,
    bottom: History<f64>,
    ob_volume: History<f64>,
    mitigated: History<f64>,
}

#[pymethods]
impl OrderBlockOperator {
    #[new]
    #[pyo3(signature = (swing_length=50, internal_length=5, atr_period=200, threshold=2.0, is_candle=false, *, keep_history=None))]
    fn new(
        swing_length: usize,
        internal_length: usize,
        atr_period: usize,
        threshold: f64,
        is_candle: bool,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        let extent = if is_candle {
            OrderBlockExtent::Candle
        } else {
            OrderBlockExtent::Leg
        };
        Ok(Self {
            inner: OrderBlock::new(swing_length, internal_length, atr_period, threshold)
                .map_err(|error| PyValueError::new_err(error.to_string()))?
                .with_extent(extent),
            ob: History::new(keep_history),
            top: History::new(keep_history),
            bottom: History::new(keep_history),
            ob_volume: History::new(keep_history),
            mitigated: History::new(keep_history),
        })
    }

    fn append(
        &mut self,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
    ) -> (f64, f64, f64, f64, f64) {
        let value = self.inner.append(high, low, close, volume);
        self.ob.push(value.ob);
        self.top.push(value.top);
        self.bottom.push(value.bottom);
        self.ob_volume.push(value.ob_volume);
        self.mitigated.push(value.mitigated);
        (
            value.ob,
            value.top,
            value.bottom,
            value.ob_volume,
            value.mitigated,
        )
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
        if high.len() != low.len() || low.len() != close.len() || close.len() != volume.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for (((&high, &low), &close), &volume) in high.iter().zip(low).zip(close).zip(volume) {
                self.append(high, low, close, volume);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns5<'py> {
        (
            PyArray1::from_vec(py, self.ob.newest().to_vec()),
            PyArray1::from_vec(py, self.top.newest().to_vec()),
            PyArray1::from_vec(py, self.bottom.newest().to_vec()),
            PyArray1::from_vec(py, self.ob_volume.newest().to_vec()),
            PyArray1::from_vec(py, self.mitigated.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64, f64)> {
        self.inner.value().map(|value| {
            (
                value.ob,
                value.top,
                value.bottom,
                value.ob_volume,
                value.mitigated,
            )
        })
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.ob.clear();
        self.top.clear();
        self.bottom.clear();
        self.ob_volume.clear();
        self.mitigated.clear();
    }
    fn __len__(&self) -> usize {
        self.ob.len()
    }
}
