use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::{FractalDimension, RescaledRangeOf};

#[pyclass]
pub struct FractalDimensionOperator {
    inner: FractalDimension,
    outputs: History<f64>,
}

#[pymethods]
impl FractalDimensionOperator {
    #[new]
    #[pyo3(signature = (timeperiod, of_returns=false, *, keep_history=None))]
    fn new(
        timeperiod: usize,
        of_returns: bool,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        let rescaled_range_of = if of_returns {
            RescaledRangeOf::Returns
        } else {
            RescaledRangeOf::Prices
        };
        Ok(Self {
            inner: FractalDimension::new(timeperiod)
                .map_err(|error| PyValueError::new_err(error.to_string()))?
                .with_rescaled_range_of(rescaled_range_of),
            outputs: History::new(keep_history),
        })
    }

    fn append(&mut self, input: f64) -> Option<f64> {
        let value = self.inner.append(input);
        self.outputs.push(value.unwrap_or(f64::NAN));
        value
    }

    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| {
            for &input in input {
                self.append(input);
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
