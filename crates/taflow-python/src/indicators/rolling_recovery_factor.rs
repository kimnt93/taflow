use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::{EquityBasis, RollingRecoveryFactor as State};
#[pyclass]
pub struct RollingRecoveryFactor {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl RollingRecoveryFactor {
    #[new]
    #[pyo3(signature = (timeperiod=14, fraction=false, *, keep_history=None))]
    fn new(timeperiod: usize, fraction: bool, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        let basis = if fraction {
            EquityBasis::Fraction
        } else {
            EquityBasis::Absolute
        };
        Ok(Self {
            inner: State::new(timeperiod)
                .map_err(|e| PyValueError::new_err(e.to_string()))?
                .with_basis(basis),
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, input: f64) -> Option<f64> {
        let v = self.inner.append(input);
        self.output.push(v.unwrap_or(f64::NAN));
        v
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| {
            for &v in input {
                self.append(v);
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
        self.output.clear()
    }
    fn __len__(&self) -> usize {
        self.output.len()
    }
}
