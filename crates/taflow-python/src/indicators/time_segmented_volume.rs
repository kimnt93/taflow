use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::TimeSegmentedVolume as State;
#[pyclass]
pub struct TimeSegmentedVolume {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl TimeSegmentedVolume {
    #[new]
    #[pyo3(signature = (period=18, *, keep_history=None))]
    fn new(period: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(period)
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, c: f64, v: f64) -> Option<f64> {
        let x = self.inner.append(c, v);
        self.output.push(x.unwrap_or(f64::NAN));
        x
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        c: AlignedArray1<f64>,
        v: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (c, v) = (c.as_slice()?, v.as_slice()?);
        if c.len() != v.len() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "close and volume must have equal lengths",
            ));
        }
        py.detach(|| {
            for (&a, &b) in c.iter().zip(v) {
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
