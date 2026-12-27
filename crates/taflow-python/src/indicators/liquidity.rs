use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow::indicators::Liquidity;

#[pyclass]
pub struct LiquidityOperator {
    inner: Liquidity,
    liquidity: History<f64>,
    level: History<f64>,
    swept: History<f64>,
}

#[pymethods]
impl LiquidityOperator {
    #[new]
    #[pyo3(signature = (swing_length=50, range_percent=0.01, *, keep_history=None))]
    fn new(
        swing_length: usize,
        range_percent: f64,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        Ok(Self {
            inner: Liquidity::new(swing_length, range_percent)
                .map_err(|error| PyValueError::new_err(error.to_string()))?,
            liquidity: History::new(keep_history),
            level: History::new(keep_history),
            swept: History::new(keep_history),
        })
    }

    fn append(&mut self, high: f64, low: f64) -> (f64, f64, f64) {
        let value = self.inner.append(high, low, f64::NAN);
        self.liquidity.push(value.liquidity);
        self.level.push(value.level);
        self.swept.push(value.swept);
        (value.liquidity, value.level, value.swept)
    }

    fn extend(
        &mut self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
    ) -> PyResult<()> {
        let (high, low) = (high.as_slice()?, low.as_slice()?);
        if high.len() != low.len() {
            return Err(PyValueError::new_err("inputs must have equal lengths"));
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
            PyArray1::from_vec(py, self.liquidity.newest().to_vec()),
            PyArray1::from_vec(py, self.level.newest().to_vec()),
            PyArray1::from_vec(py, self.swept.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(f64, f64, f64)> {
        self.inner
            .value()
            .map(|value| (value.liquidity, value.level, value.swept))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.liquidity.clear();
        self.level.clear();
        self.swept.clear();
    }
    fn __len__(&self) -> usize {
        self.liquidity.len()
    }
}
