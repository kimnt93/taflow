use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::OrnsteinUhlenbeckHalfLife;

#[pyclass]
pub struct OrnsteinUhlenbeckHalfLifeOperator {
    inner: OrnsteinUhlenbeckHalfLife,
    output: History<f64>,
}

#[pymethods]
impl OrnsteinUhlenbeckHalfLifeOperator {
    #[new]
    #[pyo3(signature = (timeperiod=20, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: OrnsteinUhlenbeckHalfLife::new(timeperiod)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            output: History::new(keep_history),
        })
    }

    fn append(&mut self, price: f64) -> Option<f64> {
        let value = self.inner.append(price);
        self.output.push(value.unwrap_or(f64::NAN));
        value
    }

    fn extend(&mut self, py: Python<'_>, price: AlignedArray1<f64>) -> PyResult<()> {
        let price = price.as_slice()?;
        py.detach(|| {
            for &price in price {
                self.append(price);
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
        self.output.len()
    }
}
