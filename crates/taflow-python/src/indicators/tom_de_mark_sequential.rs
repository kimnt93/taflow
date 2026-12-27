use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{TomDeMarkSequential as State, TomDeMarkSequentialValue};

/// Python boundary for the canonical Rust DeMark setup state.
#[pyclass]
pub struct TomDeMarkSequential {
    inner: State,
    buy: History<i32>,
    sell: History<i32>,
}

#[pymethods]
impl TomDeMarkSequential {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: State::new(),
            buy: History::new(keep_history),
            sell: History::new(keep_history),
        }
    }

    fn append(&mut self, close: f64) -> Option<(i32, i32)> {
        let value = self.inner.append(close);
        let output = self.inner.outputs();
        self.buy.push(output.buy);
        self.sell.push(output.sell);
        value.map(|value| (value.buy, value.sell))
    }

    fn extend(&mut self, close: AlignedArray1<f64>) -> PyResult<()> {
        self.inner.extend_slice_into(
            close.as_slice()?,
            &mut self.buy.lend(),
            &mut self.sell.lend(),
        );
        Ok(())
    }

    fn compute<'py>(
        &self,
        py: Python<'py>,
    ) -> (Bound<'py, PyArray1<i32>>, Bound<'py, PyArray1<i32>>) {
        (
            PyArray1::from_vec(py, self.buy.newest().to_vec()),
            PyArray1::from_vec(py, self.sell.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(i32, i32)> {
        self.inner
            .value()
            .map(|value: TomDeMarkSequentialValue| (value.buy, value.sell))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.buy.clear();
        self.sell.clear();
    }

    fn __len__(&self) -> usize {
        self.buy.len()
    }
}
