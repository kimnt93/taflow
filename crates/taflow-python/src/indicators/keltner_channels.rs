use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::stream::KeltnerChannels;

#[pyclass]
pub struct KeltnerChannelsOperator {
    inner: KeltnerChannels,
    upper: History<f64>,
    middle: History<f64>,
    lower: History<f64>,
}

#[pymethods]
impl KeltnerChannelsOperator {
    #[new]
    #[pyo3(signature = (timeperiod, multiplier, *, keep_history=None))]
    fn new(
        timeperiod: usize,
        multiplier: f64,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: KeltnerChannels::new(timeperiod, multiplier)
                .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?,
            upper: History::new(keep_history),
            middle: History::new(keep_history),
            lower: History::new(keep_history),
        })
    }
    fn append(&mut self, high: f64, low: f64, close: f64) -> Option<(f64, f64, f64)> {
        let value = self.inner.append(high, low, close);
        if let Some(value) = value {
            self.upper.push(value.upper);
            self.middle.push(value.middle);
            self.lower.push(value.lower);
            Some((value.upper, value.middle, value.lower))
        } else {
            self.upper.push(f64::NAN);
            self.middle.push(f64::NAN);
            self.lower.push(f64::NAN);
            None
        }
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low, close) = (high.as_slice()?, low.as_slice()?, close.as_slice()?);
        if high.len() != low.len() || high.len() != close.len() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            high.iter().zip(low).zip(close).for_each(|((&h, &l), &c)| {
                self.append(h, l, c);
            })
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
        self.inner.value().map(|v| (v.upper, v.middle, v.lower))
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
