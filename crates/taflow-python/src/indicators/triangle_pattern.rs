use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::TrianglePattern as State;
#[pyclass]
pub struct TrianglePattern {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl TrianglePattern {
    #[new]
    #[pyo3(signature = (*, keep_history=None))]
    fn new(keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new()
                .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?,
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, a: f64, b: f64, c: f64, d: f64) -> Option<f64> {
        let x = self.inner.append(a, b, c, d);
        self.output.push(x.unwrap_or(f64::NAN));
        x
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        a: AlignedArray1<f64>,
        b: AlignedArray1<f64>,
        c: AlignedArray1<f64>,
        d: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (a, b, c, d) = (a.as_slice()?, b.as_slice()?, c.as_slice()?, d.as_slice()?);
        if [a.len(), b.len(), c.len(), d.len()]
            .windows(2)
            .any(|x| x[0] != x[1])
        {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "OHLC inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            for i in 0..a.len() {
                self.append(a[i], b[i], c[i], d[i]);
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
