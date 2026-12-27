use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::stream::RollingInformationRatio;
#[pyclass]
pub struct RollingInformationRatioOperator {
    inner: RollingInformationRatio,
    outputs: History<f64>,
}
#[pymethods]
impl RollingInformationRatioOperator {
    #[new]
    #[pyo3(signature = (timeperiod, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: RollingInformationRatio::new(timeperiod)
                .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?,
            outputs: History::new(keep_history),
        })
    }
    fn append(&mut self, input: f64, benchmark: f64) -> Option<f64> {
        let v = self.inner.append(input, benchmark);
        self.outputs.push(v.unwrap_or(f64::NAN));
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
            return Err(pyo3::exceptions::PyValueError::new_err(
                "inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            input.iter().zip(benchmark).for_each(|(&x, &b)| {
                self.append(x, b);
            })
        });
        Ok(())
    }
    fn compute<'py>(&self, py: Python<'py>) -> Bound<'py, PyArray1<f64>> {
        PyArray1::from_vec(py, self.outputs.newest().to_vec())
    }
    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.outputs.clear();
    }
    fn __len__(&self) -> usize {
        self.outputs.len()
    }
}
