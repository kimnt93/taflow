use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::BetterVolume as State;
#[pyclass]
pub struct BetterVolume {
    inner: State,
    output: History<f64>,
}
#[pymethods]
impl BetterVolume {
    #[new]
    #[pyo3(signature = (period=20, *, keep_history=None))]
    fn new(period: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(period)
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, h: f64, l: f64, c: f64, v: f64) -> Option<f64> {
        let x = self.inner.append(h, l, c, v);
        self.output.push(x.unwrap_or(f64::NAN));
        x
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        h: AlignedArray1<f64>,
        l: AlignedArray1<f64>,
        c: AlignedArray1<f64>,
        v: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (h, l, c, v) = (h.as_slice()?, l.as_slice()?, c.as_slice()?, v.as_slice()?);
        if [h.len(), l.len(), c.len(), v.len()]
            .windows(2)
            .any(|x| x[0] != x[1])
        {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "OHLCV inputs must have equal lengths",
            ));
        }
        py.detach(|| {
            for (((a, b), d), e) in h.iter().zip(l).zip(c).zip(v) {
                self.append(*a, *b, *d, *e);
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
