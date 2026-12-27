use crate::conversion::AlignedArray1;
use crate::conversion::Columns5;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{PivotPoints as State, PivotPointsValue};

#[pyclass]
pub struct PivotPoints {
    inner: State,
    levels: [History<f64>; 5],
}

#[pymethods]
impl PivotPoints {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> Self {
        Self {
            inner: State::new(),
            levels: std::array::from_fn(|_| History::new(keep_history)),
        }
    }
    fn append(
        &mut self,
        high: f64,
        low: f64,
        close: f64,
        anchor: bool,
    ) -> (f64, f64, f64, f64, f64) {
        let value = self.inner.append(high, low, close, anchor);
        let values = [
            value.pivot,
            value.resistance_one,
            value.support_one,
            value.support_two,
            value.resistance_two,
        ];
        for (index, item) in values.iter().enumerate() {
            self.levels[index].push(*item);
        }
        (values[0], values[1], values[2], values[3], values[4])
    }
    fn extend(
        &mut self,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
        anchor: AlignedArray1<bool>,
    ) -> PyResult<()> {
        let (high, low, close, anchor) = (
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
            anchor.as_slice()?,
        );
        // The core takes an array of vectors: move the five there and back.
        let mut loans = self.levels.each_mut().map(History::lend);
        let mut levels = loans.each_mut().map(|loan| std::mem::take(&mut **loan));
        let result = self
            .inner
            .extend_slice_into(high, low, close, anchor, &mut levels);
        for (loan, level) in loans.iter_mut().zip(levels) {
            **loan = level;
        }
        result.map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))
    }
    fn compute<'py>(&self, py: Python<'py>) -> Columns5<'py> {
        (
            PyArray1::from_vec(py, self.levels[0].newest().to_vec()),
            PyArray1::from_vec(py, self.levels[1].newest().to_vec()),
            PyArray1::from_vec(py, self.levels[2].newest().to_vec()),
            PyArray1::from_vec(py, self.levels[3].newest().to_vec()),
            PyArray1::from_vec(py, self.levels[4].newest().to_vec()),
        )
    }
    #[getter]
    fn value(&self) -> Option<(f64, f64, f64, f64, f64)> {
        self.inner.value().map(|value: PivotPointsValue| {
            (
                value.pivot,
                value.resistance_one,
                value.support_one,
                value.support_two,
                value.resistance_two,
            )
        })
    }
    fn reset(&mut self) {
        self.inner.reset();
        for level in &mut self.levels {
            level.clear();
        }
    }
    fn __len__(&self) -> usize {
        self.levels[0].len()
    }
}
