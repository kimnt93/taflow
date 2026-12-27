use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::stream::SwingHighLow;

#[pyclass]
pub struct SwingHighLowOperator {
    inner: SwingHighLow,
    signal: History<f64>,
    level: History<f64>,
    bars_since: History<f64>,
}

#[pymethods]
impl SwingHighLowOperator {
    #[new]
    #[pyo3(signature = (swing_length, *, keep_history=None))]
    fn new(swing_length: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: SwingHighLow::new(swing_length)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            signal: History::new(keep_history),
            level: History::new(keep_history),
            bars_since: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> Option<(f64, f64, f64)> {
        let value = self.inner.append(high, low);
        let output = value.map_or((f64::NAN, f64::NAN, f64::NAN), |value| {
            (value.signal, value.level, value.bars_since)
        });
        self.signal.push(output.0);
        self.level.push(output.1);
        self.bars_since.push(output.2);
        value.map(|_| output)
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low) = (high.as_slice()?, low.as_slice()?);
        if high.len() != low.len() {
            return Err(PyValueError::new_err(
                "high and low must have equal lengths",
            ));
        }
        py.detach(|| {
            for (&high, &low) in high.iter().zip(low) {
                self.append(high, low);
            }
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_vec(py, self.signal.newest().to_vec()),
            PyArray1::from_vec(py, self.level.newest().to_vec()),
            PyArray1::from_vec(py, self.bars_since.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.signal, value.level, value.bars_since))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.signal.clear();
        self.level.clear();
        self.bars_since.clear();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
