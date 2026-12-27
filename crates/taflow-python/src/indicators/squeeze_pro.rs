use crate::conversion::AlignedArray1;
use crate::conversion::Columns6;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::SqueezePro;

#[pyclass]
pub struct SqueezeProOperator {
    inner: SqueezePro,
    squeeze: History<f64>,
    on_wide: History<f64>,
    on_normal: History<f64>,
    on_narrow: History<f64>,
    off: History<f64>,
    no: History<f64>,
}

#[pymethods]
impl SqueezeProOperator {
    #[new]
    #[pyo3(signature = (bb_length=20, bb_std=2.0, kc_length=20, kc_scalar_wide=2.0, kc_scalar_normal=1.5, kc_scalar_narrow=1.0, mom_length=12, mom_smooth=6, *, keep_history=None))]
    #[allow(clippy::too_many_arguments, reason = "the argument list is public API")]
    fn new(
        bb_length: usize,
        bb_std: f64,
        kc_length: usize,
        kc_scalar_wide: f64,
        kc_scalar_normal: f64,
        kc_scalar_narrow: f64,
        mom_length: usize,
        mom_smooth: usize,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: SqueezePro::new(
                bb_length,
                bb_std,
                kc_length,
                kc_scalar_wide,
                kc_scalar_normal,
                kc_scalar_narrow,
                mom_length,
                mom_smooth,
            )
            .map_err(|error| PyValueError::new_err(error.to_string()))?,
            squeeze: History::new(keep_history),
            on_wide: History::new(keep_history),
            on_normal: History::new(keep_history),
            on_narrow: History::new(keep_history),
            off: History::new(keep_history),
            no: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64) -> (f64, f64, f64, f64, f64, f64) {
        let value = self.inner.append(high, low, close);
        self.squeeze.push(value.squeeze);
        self.on_wide.push(value.on_wide);
        self.on_normal.push(value.on_normal);
        self.on_narrow.push(value.on_narrow);
        self.off.push(value.off);
        self.no.push(value.no);
        (
            value.squeeze,
            value.on_wide,
            value.on_normal,
            value.on_narrow,
            value.off,
            value.no,
        )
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

    fn compute<'py>(&self, py: Python<'py>) -> Columns6<'py> {
        (
            PyArray1::from_vec(py, self.squeeze.newest().to_vec()),
            PyArray1::from_vec(py, self.on_wide.newest().to_vec()),
            PyArray1::from_vec(py, self.on_normal.newest().to_vec()),
            PyArray1::from_vec(py, self.on_narrow.newest().to_vec()),
            PyArray1::from_vec(py, self.off.newest().to_vec()),
            PyArray1::from_vec(py, self.no.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64, f64, f64)> {
        self.inner.value().map(|value| {
            (
                value.squeeze,
                value.on_wide,
                value.on_normal,
                value.on_narrow,
                value.off,
                value.no,
            )
        })
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.squeeze.clear();
        self.on_wide.clear();
        self.on_normal.clear();
        self.on_narrow.clear();
        self.off.clear();
        self.no.clear();
    }
    fn __len__(&self) -> usize {
        self.squeeze.len()
    }
}
