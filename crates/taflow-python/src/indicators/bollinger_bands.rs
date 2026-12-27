use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::BollingerBands as State;
use taflow::stream::StreamingIndicator;
use taflow::MaType;

#[pyclass]
pub struct BollingerBands {
    inner: State,
    upper: History<f64>,
    middle: History<f64>,
    lower: History<f64>,
}

#[pymethods]
impl BollingerBands {
    #[new]
    #[pyo3(signature = (timeperiod=5, nbdevup=2.0, nbdevdn=2.0, matype=0, *, keep_history=None))]
    fn new(
        timeperiod: usize,
        nbdevup: f64,
        nbdevdn: f64,
        matype: i32,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(
                timeperiod,
                nbdevup,
                nbdevdn,
                MaType::try_from(matype).map_err(|e| PyValueError::new_err(e.to_string()))?,
            )
            .map_err(|e| PyValueError::new_err(e.to_string()))?,
            upper: History::new(keep_history),
            middle: History::new(keep_history),
            lower: History::new(keep_history),
        })
    }

    fn append(&mut self, input: f64) -> Option<(f64, f64, f64)> {
        let value = self
            .inner
            .append(input)
            .map(|value| (value.upper, value.middle, value.lower));
        let output = value.unwrap_or((f64::NAN, f64::NAN, f64::NAN));
        self.upper.push(output.0);
        self.middle.push(output.1);
        self.lower.push(output.2);
        value
    }

    fn extend(&mut self, py: Python<'_>, input: AlignedArray1<f64>) -> PyResult<()> {
        let input = input.as_slice()?;
        py.detach(|| {
            self.inner.extend_slices_into(
                input,
                &mut self.upper.lend(),
                &mut self.middle.lend(),
                &mut self.lower.lend(),
            )
        });
        Ok(())
    }

    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        (
            PyArray1::from_slice(py, self.upper.newest()),
            PyArray1::from_slice(py, self.middle.newest()),
            PyArray1::from_slice(py, self.lower.newest()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.upper, value.middle, value.lower))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.upper.clear();
        self.middle.clear();
        self.lower.clear();
    }

    fn __len__(&self) -> usize {
        self.upper.len()
    }
}
