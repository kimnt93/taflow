use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::RollingCoefficientOfDetermination as State;
#[pyclass]
pub struct RollingCoefficientOfDetermination {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl RollingCoefficientOfDetermination {
    #[new]
    #[pyo3(signature = (period, *, keep_history=None))]
    fn new(period: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(period)
                .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?,
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, x: f64, y: f64) -> Option<f64> {
        let v = self.inner.append(x, y);
        self.output.push(v.unwrap_or(f64::NAN));
        v
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        x: AlignedArray1<f64>,
        y: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (x, y) = (x.as_slice()?, y.as_slice()?);
        if x.len() != y.len() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "x and y must have equal lengths",
            ));
        }
        py.detach(|| {
            for (&a, &b) in x.iter().zip(y) {
                self.append(a, b);
            }
        });
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.output.newest().to_vec())
    }
    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.output.clear();
    }
    fn __len__(&self) -> usize {
        self.output.len()
    }
}
