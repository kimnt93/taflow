use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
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
    minimums: Vec<f64>,
    maximums: Vec<f64>,
}

#[pymethods]
impl RollingMinMaxIndex {
    #[new]
    #[pyo3(signature = (timeperiod=30))]
    fn new(timeperiod: usize) -> PyResult<Self> {
        Ok(Self {
            inner: taflow::indicators::RollingMinMaxIndex::new(timeperiod)
                .map_err(py_value_error)?,
            minimums: Vec::new(),
            maximums: Vec::new(),
        })
    }

    fn append(&mut self, input: f64) -> Option<(Index, Index)> {
        self.inner
            .extend_slices_into(&[input], &mut self.minimums, &mut self.maximums);
        self.value()
    }

    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        let (minimums, maximums) = (&mut self.minimums, &mut self.maximums);
        py.detach(|| self.inner.extend_slices_into(input, minimums, maximums));
        Ok(())
    }

    fn compute(&self, py: Python<'_>) -> (Py<PyArray1<f64>>, Py<PyArray1<f64>>) {
        (
            to_py_array(py, self.minimums.clone()),
            to_py_array(py, self.maximums.clone()),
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
