use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::Aroon as State;

#[pyclass]
pub struct Aroon {
    inner: State,
    downs: History<f64>,
    ups: History<f64>,
}

#[pymethods]
impl Aroon {
    #[new]
    #[pyo3(signature = (timeperiod=14, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(timeperiod).map_err(|e| PyValueError::new_err(e.to_string()))?,
            downs: History::new(keep_history),
            ups: History::new(keep_history),
        })
    }
    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64)> {
        let value = self.inner.append(high, low).map(|v| (v.down, v.up));
        let (down, up) = value.unwrap_or((f64::NAN, f64::NAN));
        self.downs.push(down);
        self.ups.push(up);
        value
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low) = (high.as_slice()?, low.as_slice()?);
        py.detach(|| {
            self.inner
                .extend_slices_into(high, low, &mut self.downs.lend(), &mut self.ups.lend())
        })
        .map_err(|error| PyValueError::new_err(error.to_string()))
    }
    fn compute<'py>(
        &self,
        py: Python<'py>,
    ) -> (Bound<'py, PyArray1<f64>>, Bound<'py, PyArray1<f64>>) {
        (
            PyArray1::from_vec(py, self.downs.newest().to_vec()),
            PyArray1::from_vec(py, self.ups.newest().to_vec()),
        )
    }
    fn __len__(&self) -> usize {
        self.downs.len()
    }
    #[getter]
    fn value(&self) -> Option<(f64, f64)> {
        self.inner.value().map(|v| (v.down, v.up))
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.downs.clear();
        self.ups.clear();
    }
}
