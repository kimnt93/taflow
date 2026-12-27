use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{ProjectionBands as State, ProjectionCenter};
#[pyclass]
pub struct ProjectionBands {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl ProjectionBands {
    #[new]
    #[pyo3(signature = (period, of_bands=false, *, keep_history=None))]
    fn new(period: usize, of_bands: bool, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        let center = if of_bands {
            ProjectionCenter::Bands
        } else {
            ProjectionCenter::Mean
        };
        Ok(Self {
            inner: State::new(period)
                .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?
                .with_center(center),
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, x: f64) -> Option<f64> {
        let v = self.inner.append(x);
        self.output.push(v.unwrap_or(f64::NAN));
        v
    }
    fn extend(&mut self, py: Python<'_>, x: AlignedArray1<f64>) -> PyResult<()> {
        let x = x.as_slice()?;
        py.detach(|| {
            for &a in x {
                self.append(a);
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
