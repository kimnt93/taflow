use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::EntryExit;

#[pyclass]
pub struct EntryExitOperator {
    inner: EntryExit,
    outputs: History<f64>,
}

#[pymethods]
impl EntryExitOperator {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: EntryExit::new(),
            outputs: History::new(keep_history),
        }
    }
    fn append(&mut self, entry: bool, exit: bool) -> f64 {
        let value = self.inner.append(entry, exit);
        self.outputs.push(value);
        value
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        entry: AlignedArray1<bool>,
        exit: AlignedArray1<bool>,
    ) -> PyResult<()> {
        let (entry, exit) = (entry.as_slice()?, exit.as_slice()?);
        if entry.len() != exit.len() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            entry.iter().zip(exit).for_each(|(&e, &x)| {
                self.append(e, x);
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
