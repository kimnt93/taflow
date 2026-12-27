use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::PlusDirectionalMovement as NativePlusDirectionalMovement;
#[pyclass]
pub struct PlusDirectionalMovement {
    inner: NativePlusDirectionalMovement,
    outputs: History<f64>,
}
#[pymethods]
impl PlusDirectionalMovement {
    #[new]
    #[pyo3(signature = (timeperiod=14, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: NativePlusDirectionalMovement::new(timeperiod)
                .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))?,
            outputs: History::new(keep_history),
        })
    }
    fn append(&mut self, h: f64, l: f64) -> Option<f64> {
        let v = self.inner.append(h, l);
        self.outputs.push(v.unwrap_or(f64::NAN));
        v
    }
    fn extend(
        &mut self,
        py: Python<'_>,
        h: AlignedArray1<f64>,
        l: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let h = h.as_slice()?;
        let l = l.as_slice()?;
        if h.len() != l.len() {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "inputs must have equal lengths",
            ));
        }
        let outputs = &mut self.outputs.lend();
        let inner = &mut self.inner;
        py.detach(|| {
            outputs.extend(
                h.iter()
                    .zip(l)
                    .map(|(&h, &l)| inner.append(h, l).unwrap_or(f64::NAN)),
            );
        });
        Ok(())
    }
    fn compute(&self, py: Python<'_>) -> Py<PyArray1<f64>> {
        to_py_array(py, self.outputs.newest().to_vec())
    }
    #[getter]
    fn value(&self) -> Option<f64> {
        self.inner.value()
    }
    fn reset(&mut self) {
        self.inner.reset();
        self.outputs.clear()
    }
    fn __len__(&self) -> usize {
        self.outputs.len()
    }
}
