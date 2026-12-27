use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::stream::Donchian;

#[pyclass]
pub struct DonchianOperator {
    inner: Donchian,
    upper: History<f64>,
    lower: History<f64>,
    middle: History<f64>,
}

#[pymethods]
impl DonchianOperator {
    #[new]
    #[pyo3(signature = (timeperiod, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: Donchian::new(timeperiod)
                .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?,
            upper: History::new(keep_history),
            lower: History::new(keep_history),
            middle: History::new(keep_history),
        })
    }
    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64, f64)> {
        let value = self.inner.append(high, low);
        if let Some(value) = value {
            self.upper.push(value.upper);
            self.lower.push(value.lower);
            self.middle.push(value.middle);
            Some((value.upper, value.lower, value.middle))
        } else {
            self.upper.push(f64::NAN);
            self.lower.push(f64::NAN);
            self.middle.push(f64::NAN);
            None
        }
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low) = (high.as_slice()?, low.as_slice()?);
        if high.len() != low.len() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "inputs must have equal lengths",
            ));
        }
        let inner = &mut self.inner;
        let upper = &mut self.upper.lend();
        let lower = &mut self.lower.lend();
        let middle = &mut self.middle.lend();
        py.detach(|| inner.extend_slices_into(high, low, upper, lower, middle))
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))
    }
    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_vec(py, self.upper.newest().to_vec()),
            PyArray1::from_vec(py, self.lower.newest().to_vec()),
            PyArray1::from_vec(py, self.middle.newest().to_vec()),
        )
    }
    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner.value().map(|v| (v.upper, v.lower, v.middle))
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.upper.clear();
        self.lower.clear();
        self.middle.clear();
    }
    fn __len__(&self) -> usize {
        self.upper.len()
    }
}
