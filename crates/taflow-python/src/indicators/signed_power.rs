use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use crate::state_api::py_value_error;
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::SignedPower;

/// Native persistent adapter for pointwise signed power.
#[pyclass]
pub struct SignedPowerOperator {
    inner: SignedPower,
    outputs: History<f64>,
}

#[pymethods]
impl SignedPowerOperator {
    #[new]
    #[pyo3(signature = (exponent, *, keep_history=None))]
    fn new(exponent: f64, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: SignedPower::try_new(exponent).map_err(py_value_error)?,
            outputs: History::new(keep_history),
        })
    }

    fn append(&mut self, input: f64) -> f64 {
        let value = self.inner.append(input);
        self.outputs.push(value);
        value
    }

    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| {
            for &value in input {
                self.append(value);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.outputs.newest().to_vec())
    }

    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.outputs.clear();
    }
    fn __len__(&self) -> usize {
        self.outputs.len()
    }
}
