use crate::conversion::to_py_array;
use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use crate::state_api::py_value_error;
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// Upper, middle and lower output columns.
type Bands = (Py<PyArray1<f64>>, Py<PyArray1<f64>>, Py<PyArray1<f64>>);

#[pyclass]
pub struct AccelerationBands {
    inner: taflow::indicators::AccelerationBands,
    uppers: History<f64>,
    middles: History<f64>,
    lowers: History<f64>,
}

#[pymethods]
impl AccelerationBands {
    #[new]
    #[pyo3(signature = (timeperiod=20, *, keep_history=None))]
    fn new(timeperiod: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: taflow::indicators::AccelerationBands::new(timeperiod)
                .map_err(py_value_error)?,
            uppers: History::new(keep_history),
            middles: History::new(keep_history),
            lowers: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64, close: f64) -> Option<(f64, f64, f64)> {
        let value = self
            .inner
            .append(high, low, close)
            .map(|value| (value.upper, value.middle, value.lower));
        let (upper, middle, lower) = value.unwrap_or((f64::NAN, f64::NAN, f64::NAN));
        self.uppers.push(upper);
        self.middles.push(middle);
        self.lowers.push(lower);
        value
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let high = high.as_slice()?;
        let low = low.as_slice()?;
        let close = close.as_slice()?;
        if high.len() != low.len() || high.len() != close.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
        }
        let (uppers, middles, lowers) = (
            &mut self.uppers.lend(),
            &mut self.middles.lend(),
            &mut self.lowers.lend(),
        );
        py.detach(|| {
            self.inner
                .extend_slices_into(high, low, close, uppers, middles, lowers)
                .expect("lengths validated above")
        });
        Ok(())
    }

    fn compute(&self, py: Python<'_>) -> Bands {
        (
            to_py_array(py, self.uppers.newest().to_vec()),
            to_py_array(py, self.middles.newest().to_vec()),
            to_py_array(py, self.lowers.newest().to_vec()),
        )
    }

    fn __len__(&self) -> usize {
        self.uppers.len()
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.upper, value.middle, value.lower))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.uppers.clear();
        self.middles.clear();
        self.lowers.clear();
    }
}
