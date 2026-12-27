use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use crate::state_api::py_value_error;
use numpy::PyArray1;
use pyo3::prelude::*;

#[pyclass]
pub struct RollingMinMax {
    inner: taflow::indicators::RollingMinMax,
    minimums: History<f64>,
    maximums: History<f64>,
}

#[pymethods]
impl RollingMinMax {
    #[new]
    #[pyo3(signature = (timeperiod=30, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: taflow::indicators::RollingMinMax::new(timeperiod).map_err(py_value_error)?,
            minimums: History::new(keep_history),
            maximums: History::new(keep_history),
        })
    }

    fn append(&mut self, input: f64) -> Option<(f64, f64)> {
        let value = self
            .inner
            .append(input)
            .map(|value| (value.minimum, value.maximum));
        let (minimum, maximum) = value.unwrap_or((f64::NAN, f64::NAN));
        self.minimums.push(minimum);
        self.maximums.push(maximum);
        value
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
    fn value(&self) -> Option<(f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.minimum, value.maximum))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.minimums.clear();
        self.maximums.clear();
    }
}
