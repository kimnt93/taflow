use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{SessionRange as State, SessionRangeValue};

#[pyclass]
pub struct SessionRange {
    inner: State,
    asia: History<f64>,
    europe: History<f64>,
    united_states: History<f64>,
}

#[pymethods]
impl SessionRange {
    #[new]
    #[pyo3(signature = (utc_offset_minutes=0, *, keep_history=None))]
    fn new(utc_offset_minutes: i32, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(utc_offset_minutes)
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            asia: History::new(keep_history),
            europe: History::new(keep_history),
            united_states: History::new(keep_history),
        })
    }

    fn append(
        &mut self,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
        timestamp: i64,
    ) -> Option<(f64, f64, f64)> {
        let result = self.inner.append(open, high, low, close, volume, timestamp);
        let aligned = result.unwrap_or(SessionRangeValue {
            asia: f64::NAN,
            europe: f64::NAN,
            united_states: f64::NAN,
        });
        self.asia.push(aligned.asia);
        self.europe.push(aligned.europe);
        self.united_states.push(aligned.united_states);
        result.map(|value| (value.asia, value.europe, value.united_states))
    }

    #[allow(clippy::too_many_arguments, reason = "the argument list is public API")]
    fn extend(
        &mut self,
        py: Python<'_>,
        open: AlignedArray1<f64>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
        volume: AlignedArray1<f64>,
        timestamp: AlignedArray1<i64>,
    ) -> PyResult<()> {
        let (open, high, low, close, volume, timestamp) = (
            open.as_slice()?,
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
            volume.as_slice()?,
            timestamp.as_slice()?,
        );
        if [
            open.len(),
            high.len(),
            low.len(),
            close.len(),
            volume.len(),
            timestamp.len(),
        ]
        .windows(2)
        .any(|lengths| lengths[0] != lengths[1])
        {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "OHLCV and timestamp must have equal lengths",
            ));
        }
        py.detach(|| {
            for index in 0..open.len() {
                self.append(
                    open[index],
                    high[index],
                    low[index],
                    close[index],
                    volume[index],
                    timestamp[index],
                );
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_vec(py, self.asia.newest().to_vec()),
            PyArray1::from_vec(py, self.europe.newest().to_vec()),
            PyArray1::from_vec(py, self.united_states.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.asia, value.europe, value.united_states))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.asia.clear();
        self.europe.clear();
        self.united_states.clear();
    }

    fn __len__(&self) -> usize {
        self.asia.len()
    }
}
