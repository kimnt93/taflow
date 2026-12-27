use crate::conversion::AlignedArray1;
use crate::conversion::Columns5;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::Ichimoku;

#[pyclass]
pub struct IchimokuOperator {
    inner: Ichimoku,
    tenkan_sen: History<f64>,
    kijun_sen: History<f64>,
    span_a: History<f64>,
    span_b: History<f64>,
    chikou_span: History<f64>,
}

#[pymethods]
impl IchimokuOperator {
    #[new]
    #[pyo3(signature = (tenkan=9, kijun=26, senkou=52, *, keep_history=None))]
    fn new(
        tenkan: usize,
        kijun: usize,
        senkou: usize,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Ichimoku::new(tenkan, kijun, senkou)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            tenkan_sen: History::new(keep_history),
            kijun_sen: History::new(keep_history),
            span_a: History::new(keep_history),
            span_b: History::new(keep_history),
            chikou_span: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64) -> (f64, f64, f64, f64, f64) {
        let value = self.inner.append(high, low, close);
        self.tenkan_sen.push(value.tenkan_sen);
        self.kijun_sen.push(value.kijun_sen);
        self.span_a.push(value.span_a);
        self.span_b.push(value.span_b);
        self.chikou_span.push(value.chikou_span);
        (
            value.tenkan_sen,
            value.kijun_sen,
            value.span_a,
            value.span_b,
            value.chikou_span,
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

    fn compute<'py>(&self, py: Python<'py>) -> Columns5<'py> {
        (
            PyArray1::from_vec(py, self.tenkan_sen.newest().to_vec()),
            PyArray1::from_vec(py, self.kijun_sen.newest().to_vec()),
            PyArray1::from_vec(py, self.span_a.newest().to_vec()),
            PyArray1::from_vec(py, self.span_b.newest().to_vec()),
            PyArray1::from_vec(py, self.chikou_span.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64, f64)> {
        self.inner.value().map(|value| {
            (
                value.tenkan_sen,
                value.kijun_sen,
                value.span_a,
                value.span_b,
                value.chikou_span,
            )
        })
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.tenkan_sen.clear();
        self.kijun_sen.clear();
        self.span_a.clear();
        self.span_b.clear();
        self.chikou_span.clear();
    }
    fn __len__(&self) -> usize {
        self.tenkan_sen.len()
    }
}
