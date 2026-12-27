use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::McClellanSummationIndex as State;
#[pyclass]
pub struct McClellanSummationIndex {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl McClellanSummationIndex {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?,
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, advancers: f64, decliners: f64) -> Option<f64> {
        let x = self.inner.append(advancers, decliners);
        self.output.push(x.unwrap_or(f64::NAN));
        x
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        advancers: AlignedArray1<f64>,
        decliners: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (advancers, decliners) = (advancers.as_slice()?, decliners.as_slice()?);
        if advancers.len() != decliners.len() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            for i in 0..advancers.len() {
                self.append(advancers[i], decliners[i]);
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
        self.inner.len()
    }
}
