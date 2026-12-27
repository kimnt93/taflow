use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::DetrendedPriceOscillator;

#[pyclass]
pub struct DetrendedPriceOscillatorOperator {
    inner: DetrendedPriceOscillator,
    values: History<f64>,
}

#[pymethods]
impl DetrendedPriceOscillatorOperator {
    #[new]
    #[pyo3(signature = (period=20, *, keep_history=None))]
    fn new(period: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: DetrendedPriceOscillator::new(period)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            values: History::new(keep_history),
        })
    }

    fn append(&mut self, close: f64) -> Option<f64> {
        let value = self.inner.append(close);
        self.values.push(value.unwrap_or(f64::NAN));
        value
    }

    fn extend(&mut self, py: Python<'_>, close: AlignedArray1<f64>) -> PyResult<()> {
        let close = close.as_slice()?;
        py.detach(|| {
            for &close in close {
                self.append(close);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.values.newest().to_vec())
    }

    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.values.clear();
    }
    fn __len__(&self) -> usize {
        self.values.len()
    }
}
