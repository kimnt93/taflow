use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::RollingTreynorRatio as State;
#[pyclass]
pub struct RollingTreynorRatio {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl RollingTreynorRatio {
    #[new]
    #[pyo3(signature = (timeperiod=14, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(timeperiod).map_err(|e| PyValueError::new_err(e.to_string()))?,
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, input: f64, benchmark: f64) -> Option<f64> {
        let v = self.inner.append(input, benchmark);
        self.output.push(v.unwrap_or(f64::NAN));
        v
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        input: AlignedArray1<f64>,
        benchmark: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (input, benchmark) = (input.as_slice()?, benchmark.as_slice()?);
        if input.len() != benchmark.len() {
            return Err(PyValueError::new_err(
                "input and benchmark must have equal lengths",
            ));
        }
        py.detach(|| {
            for (&x, &y) in input.iter().zip(benchmark) {
                self.append(x, y);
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
        self.output.clear()
    }
    fn __len__(&self) -> usize {
        self.output.len()
    }
}
