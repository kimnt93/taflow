use crate::conversion::AlignedArray1;
use crate::conversion::Columns4;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::Squeeze;

#[pyclass]
pub struct SqueezeOperator {
    inner: Squeeze,
    squeeze: History<f64>,
    on: History<f64>,
    off: History<f64>,
    no: History<f64>,
}

#[pymethods]
impl SqueezeOperator {
    #[new]
    #[pyo3(signature = (bb_length=20, bb_std=2.0, kc_length=20, kc_scalar=1.5, mom_length=12, mom_smooth=6, *, keep_history=None))]
    fn new(
        bb_length: usize,
        bb_std: f64,
        kc_length: usize,
        kc_scalar: f64,
        mom_length: usize,
        mom_smooth: usize,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Squeeze::new(
                bb_length, bb_std, kc_length, kc_scalar, mom_length, mom_smooth,
            )
            .map_err(|error| PyValueError::new_err(error.to_string()))?,
            squeeze: History::new(keep_history),
            on: History::new(keep_history),
            off: History::new(keep_history),
            no: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64) -> (f64, f64, f64, f64) {
        let value = self.inner.append(high, low, close);
        self.squeeze.push(value.squeeze);
        self.on.push(value.on);
        self.off.push(value.off);
        self.no.push(value.no);
        (value.squeeze, value.on, value.off, value.no)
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
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for ((&high, &low), &close) in high.iter().zip(low).zip(close) {
                self.append(high, low, close);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns4<'py> {
        (
            PyArray1::from_vec(py, self.squeeze.newest().to_vec()),
            PyArray1::from_vec(py, self.on.newest().to_vec()),
            PyArray1::from_vec(py, self.off.newest().to_vec()),
            PyArray1::from_vec(py, self.no.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.squeeze, value.on, value.off, value.no))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.squeeze.clear();
        self.on.clear();
        self.off.clear();
        self.no.clear();
    }
    fn __len__(&self) -> usize {
        self.squeeze.len()
    }
}
