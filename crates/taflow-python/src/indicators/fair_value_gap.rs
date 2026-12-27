use crate::conversion::AlignedArray1;
use crate::conversion::Columns4;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::stream::FairValueGap;

#[pyclass]
pub struct FairValueGapOperator {
    inner: FairValueGap,
    signal: History<f64>,
    top: History<f64>,
    bottom: History<f64>,
    mitigated: History<f64>,
}

#[pymethods]
impl FairValueGapOperator {
    #[new]
    #[pyo3(signature = (max_zones=None, *, keep_history=None))]
    fn new(max_zones: Option<usize>, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        let state = match max_zones {
            Some(max_zones) => FairValueGap::with_max_zones(max_zones),
            None => Ok(FairValueGap::new()),
        };
        Ok(Self {
            inner: state.map_err(|error| PyValueError::new_err(error.to_string()))?,
            signal: History::new(keep_history),
            top: History::new(keep_history),
            bottom: History::new(keep_history),
            mitigated: History::new(keep_history),
        })
    }

    fn append(&mut self, open: f64, high: f64, low: f64, close: f64) -> (f64, f64, f64, f64) {
        let value = self
            .inner
            .append(open, high, low, close)
            .expect("FVG always emits an aligned value");
        self.signal.push(value.signal);
        self.top.push(value.top);
        self.bottom.push(value.bottom);
        self.mitigated.push(value.mitigated);
        (value.signal, value.top, value.bottom, value.mitigated)
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        open: AlignedArray1<f64>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (open, high, low, close) = (
            open.as_slice()?,
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
        );
        if open.len() != high.len() || high.len() != low.len() || low.len() != close.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        py.detach(|| {
            for (((&open, &high), &low), &close) in open.iter().zip(high).zip(low).zip(close) {
                self.append(open, high, low, close);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns4<'py> {
        (
            PyArray1::from_vec(py, self.signal.newest().to_vec()),
            PyArray1::from_vec(py, self.top.newest().to_vec()),
            PyArray1::from_vec(py, self.bottom.newest().to_vec()),
            PyArray1::from_vec(py, self.mitigated.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.signal, value.top, value.bottom, value.mitigated))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.signal.clear();
        self.top.clear();
        self.bottom.clear();
        self.mitigated.clear();
    }

    fn __len__(&self) -> usize {
        self.signal.len()
    }
}
