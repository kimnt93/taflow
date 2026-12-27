use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{BarsSince, BeforeFirst};

#[pyclass]
pub struct BarsSinceOperator {
    inner: BarsSince,
    nan_is_true: bool,
    outputs: History<f64>,
}

#[pymethods]
impl BarsSinceOperator {
    #[new]
    #[pyo3(signature = (nan_before_first=false, *, keep_history=None))]
    fn new(nan_before_first: bool, keep_history: Option<KeepHistory>) -> Self {
        let before_first = if nan_before_first {
            BeforeFirst::Nan
        } else {
            BeforeFirst::Zero
        };
        Self {
            inner: BarsSince::new().with_before_first(before_first),
            nan_is_true: !nan_before_first,
            outputs: History::new(keep_history),
        }
    }
    /// Takes a condition as Python's `bool` does. A NaN is true there, and not
    /// equal to itself.
    fn append(slf: &Bound<'_, Self>, condition: &Bound<'_, PyAny>) -> PyResult<()> {
        // Both questions may run Python code that uses this counter: borrow it between
        // and after them, never during one.
        let mut is_true = condition.is_truthy()?;
        if is_true && !slf.try_borrow_mut()?.nan_is_true {
            is_true = condition.eq(condition)?;
        }
        let mut state = slf.try_borrow_mut()?;
        let value = state.inner.append(is_true);
        state.outputs.push(value.unwrap_or(f64::NAN));
        Ok(())
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<bool>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| {
            self.inner
                .extend_slice_into(input, &mut self.outputs.lend())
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
