use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{ExtremeBeforeFirst, HighestSince};

#[pyclass]
pub struct HighestSinceOperator {
    inner: HighestSince,
    outputs: History<f64>,
}

#[pymethods]
impl HighestSinceOperator {
    #[new]
    #[pyo3(signature = (nan_before_first=false, *, keep_history=None))]
    fn new(nan_before_first: bool, keep_history: Option<KeepHistory>) -> Self {
        let before_first = if nan_before_first {
            ExtremeBeforeFirst::Nan
        } else {
            ExtremeBeforeFirst::Start
        };
        Self {
            inner: HighestSince::new().with_before_first(before_first),
            outputs: History::new(keep_history),
        }
    }
    fn append(&mut self, condition: bool, input: f64) -> Option<f64> {
        let value = self.inner.append(condition, input);
        self.outputs.push(value.unwrap_or(f64::NAN));
        value
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        condition: AlignedArray1<bool>,
        input: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (condition, input) = (condition.as_slice()?, input.as_slice()?);
        if condition.len() != input.len() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            condition.iter().zip(input).for_each(|(&c, &x)| {
                self.append(c, x);
            })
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
