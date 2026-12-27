use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::PercentagePriceOscillator as State;
use taflow::stream::StreamingIndicator;
use taflow::MaType;

#[pyclass]
pub struct PercentagePriceOscillator {
    inner: State,
    output: History<f64>,
}

#[pymethods]
impl PercentagePriceOscillator {
    #[new]
    #[pyo3(signature = (fastperiod=12, slowperiod=26, matype=0, *, keep_history=None))]
    fn new(
        fastperiod: usize,
        slowperiod: usize,
        matype: i32,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(
                fastperiod,
                slowperiod,
                MaType::try_from(matype).map_err(|e| PyValueError::new_err(e.to_string()))?,
            )
            .map_err(|e| PyValueError::new_err(e.to_string()))?,
            output: History::new(keep_history),
        })
    }
    fn append(&mut self, input: f64) -> Option<f64> {
        let value = self.inner.append(input);
        self.output.push(value.unwrap_or(f64::NAN));
        value
    }
    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| self.inner.extend_slice_into(input, &mut self.output.lend()));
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
