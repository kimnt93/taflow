use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use crate::state_api::py_value_error;
use numpy::PyArray1;
use pyo3::prelude::*;

/// An index, or NaN for `usize::MAX`: the window holds a NaN.
#[derive(IntoPyObject)]
enum Index {
    Bar(usize),
    Missing(f64),
}

impl From<usize> for Index {
    fn from(index: usize) -> Self {
        match index {
            usize::MAX => Self::Missing(f64::NAN),
            bar => Self::Bar(bar),
        }
    }
}

#[pyclass]
pub struct RollingMinMaxIndex {
    inner: taflow::indicators::RollingMinMaxIndex,
    minimums: History<f64>,
    maximums: History<f64>,
}

#[pymethods]
impl RollingMinMaxIndex {
    #[new]
    #[pyo3(signature = (timeperiod=30, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: taflow::indicators::RollingMinMaxIndex::new(timeperiod)
                .map_err(py_value_error)?,
            minimums: History::new(keep_history),
            maximums: History::new(keep_history),
        })
    }

    fn append(&mut self, input: f64) -> Option<(Index, Index)> {
        self.inner.extend_slices_into(
            &[input],
            &mut self.minimums.lend(),
            &mut self.maximums.lend(),
        );
        self.value()
    }

    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        let (minimums, maximums) = (&mut self.minimums.lend(), &mut self.maximums.lend());
        py.detach(|| self.inner.extend_slices_into(input, minimums, maximums));
        Ok(())
    }

    fn compute(&self, py: Python<'_>) -> (Py<PyArray1<f64>>, Py<PyArray1<f64>>) {
        (
            to_py_array(py, self.minimums.newest().to_vec()),
            to_py_array(py, self.maximums.newest().to_vec()),
        )
    }

    fn __len__(&self) -> usize {
        self.minimums.len()
    }

    #[getter]
    fn value(&self) -> Option<(Index, Index)> {
        self.inner
            .value()
            .map(|value| (value.minimum.into(), value.maximum.into()))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.minimums.clear();
        self.maximums.clear();
    }
}
