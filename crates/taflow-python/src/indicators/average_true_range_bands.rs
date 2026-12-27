use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{AverageTrueRangeBands as State, AverageTrueRangeBandsValue};

#[pyclass]
pub struct AverageTrueRangeBands {
    inner: State,
    upper: History<f64>,
    middle: History<f64>,
    lower: History<f64>,
}

#[pymethods]
impl AverageTrueRangeBands {
    #[new]
    #[pyo3(signature = (period, multiplier, *, keep_history=None))]
    fn new(period: usize, multiplier: f64, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(period, multiplier)
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            upper: History::new(keep_history),
            middle: History::new(keep_history),
            lower: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64) -> Option<(f64, f64, f64)> {
        let result = self.inner.append(high, low, close);
        let value = result.unwrap_or(AverageTrueRangeBandsValue {
            upper: f64::NAN,
            middle: f64::NAN,
            lower: f64::NAN,
        });
        self.upper.push(value.upper);
        self.middle.push(value.middle);
        self.lower.push(value.lower);
        result.map(|value| (value.upper, value.middle, value.lower))
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low, close) = (high.as_slice()?, low.as_slice()?, close.as_slice()?);
        if [high.len(), low.len(), close.len()]
            .windows(2)
            .any(|lengths| lengths[0] != lengths[1])
        {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "high, low, and close must have equal lengths",
            ));
        }
        py.detach(|| {
            for index in 0..high.len() {
                self.append(high[index], low[index], close[index]);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_vec(py, self.upper.newest().to_vec()),
            PyArray1::from_vec(py, self.middle.newest().to_vec()),
            PyArray1::from_vec(py, self.lower.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.upper, value.middle, value.lower))
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.upper.clear();
        self.middle.clear();
        self.lower.clear();
    }
    fn __len__(&self) -> usize {
        self.upper.len()
    }
}
