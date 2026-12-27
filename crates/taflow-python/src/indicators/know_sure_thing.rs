use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::KnowSureThing;

#[pyclass]
pub struct KnowSureThingOperator {
    inner: KnowSureThing,
    kst: History<f64>,
    signal: History<f64>,
}

#[pymethods]
impl KnowSureThingOperator {
    #[new]
    #[pyo3(signature = (roc1=10, roc2=15, roc3=20, roc4=30, sma1=10, sma2=10, sma3=10, sma4=15, signal=9, *, keep_history=None))]
    #[allow(clippy::too_many_arguments, reason = "the argument list is public API")]
    fn new(
        roc1: usize,
        roc2: usize,
        roc3: usize,
        roc4: usize,
        sma1: usize,
        sma2: usize,
        sma3: usize,
        sma4: usize,
        signal: usize,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: KnowSureThing::new(roc1, roc2, roc3, roc4, sma1, sma2, sma3, sma4, signal)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            kst: History::new(keep_history),
            signal: History::new(keep_history),
        })
    }

    fn append(&mut self, close: f64) -> (f64, f64) {
        let value = self.inner.append(close);
        self.kst.push(value.kst);
        self.signal.push(value.signal);
        (value.kst, value.signal)
    }

    fn extend(&mut self, py: Python<'_>, close: AlignedArray1<f64>) -> PyResult<()> {
        let close = close.as_slice()?;
        let inner = &mut self.inner;
        let kst = &mut self.kst.lend();
        let signal = &mut self.signal.lend();
        py.detach(|| inner.extend_slices_into(close, kst, signal));
        Ok(())
    }

    fn compute<'py>(
        &self,
        py: Python<'py>,
    ) -> (Bound<'py, PyArray1<f64>>, Bound<'py, PyArray1<f64>>) {
        (
            PyArray1::from_vec(py, self.kst.newest().to_vec()),
            PyArray1::from_vec(py, self.signal.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64)> {
        self.inner.value().map(|value| (value.kst, value.signal))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.kst.clear();
        self.signal.clear();
    }
    fn __len__(&self) -> usize {
        self.kst.len()
    }
}
