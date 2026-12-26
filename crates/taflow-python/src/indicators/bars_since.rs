use crate::conversion::AlignedArray1;
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{BarsSince, BeforeFirst};

#[pyclass]
pub struct BarsSinceOperator {
    inner: BarsSince,
    nan_is_true: bool,
    outputs: Vec<f64>,
}

#[pymethods]
impl BarsSinceOperator {
    #[new]
    #[pyo3(signature = (nan_before_first=false))]
    fn new(nan_before_first: bool) -> Self {
        let before_first = if nan_before_first {
            BeforeFirst::Nan
        } else {
            BeforeFirst::Zero
        };
        Self {
            inner: BarsSince::new().with_before_first(before_first),
            nan_is_true: !nan_before_first,
            outputs: Vec::new(),
        }
    }
    /// Takes a condition as Python's `bool` does. A NaN is true there, and not
    /// equal to itself.
    fn append(&mut self, condition: &Bound<'_, PyAny>) -> PyResult<()> {
        let is_true = condition.is_truthy()? && (self.nan_is_true || condition.eq(condition)?);
        let value = self.inner.append(is_true);
        self.outputs.push(value.unwrap_or(f64::NAN));
        Ok(())
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<bool>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| self.inner.extend_slice_into(input, &mut self.outputs));
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.outputs.clone())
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
