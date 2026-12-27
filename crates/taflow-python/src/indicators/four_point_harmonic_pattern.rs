use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::FourPointHarmonicPattern as State;

#[pyclass]
pub struct FourPointHarmonicPattern {
    inner: State,
    output: History<f64>,
}

#[pymethods]
impl FourPointHarmonicPattern {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            output: History::new(keep_history),
        })
    }

    fn append(&mut self, open: f64, high: f64, low: f64, close: f64) -> Option<f64> {
        let value = self.inner.append(open, high, low, close);
        self.output.push(value.unwrap_or(f64::NAN));
        value
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        open: AlignedArray1<f64>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let open = open.as_slice()?;
        let high = high.as_slice()?;
        let low = low.as_slice()?;
        let close = close.as_slice()?;
        let length = open.len();
        if high.len() != length || low.len() != length || close.len() != length {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "OHLC inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            for index in 0..length {
                self.append(open[index], high[index], low[index], close[index]);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.output.newest().to_vec())
    }

    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.output.clear();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
