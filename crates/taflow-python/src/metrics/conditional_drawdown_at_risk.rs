use crate::conversion::AlignedArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow_metrics::{
    metrics::ConditionalDrawdownAtRisk as State, primitives::PeakTolerance, NanPolicy,
};

fn value_error(error: impl ToString) -> PyErr {
    PyValueError::new_err(error.to_string())
}
/// Native state backing `taflow.metrics.ConditionalDrawdownAtRisk`.
#[pyclass(module = "taflow._native.metrics")]
pub(crate) struct ConditionalDrawdownAtRisk {
    pub(super) inner: State,
}

#[pymethods]
impl ConditionalDrawdownAtRisk {
    #[new]
    #[pyo3(signature = (confidence=0.95, nan_policy="omit", rounding_tolerance=false))]
    fn new(confidence: f64, nan_policy: &str, rounding_tolerance: bool) -> PyResult<Self> {
        let tolerance = if rounding_tolerance {
            PeakTolerance::Rounding
        } else {
            PeakTolerance::Zero
        };
        Ok(Self {
            inner: State::new(
                confidence,
                NanPolicy::try_from(nan_policy).map_err(value_error)?,
            )
            .map_err(value_error)?
            .with_peak_tolerance(tolerance),
        })
    }

    #[pyo3(name = "from_returns")]
    fn load_returns(&mut self, py: Python<'_>, returns: AlignedArray1<'_, f64>) -> PyResult<()> {
        let returns = returns.as_slice()?;
        py.detach(|| self.inner.from_returns(returns))
            .map(|_| ())
            .map_err(value_error)
    }

    #[pyo3(name = "from_log_returns")]
    fn load_log_returns(&mut self, py: Python<'_>, values: AlignedArray1<'_, f64>) -> PyResult<()> {
        let values = values.as_slice()?;
        py.detach(|| self.inner.from_log_returns(values))
            .map(|_| ())
            .map_err(value_error)
    }

    #[pyo3(name = "from_equity")]
    fn load_equity(&mut self, py: Python<'_>, values: AlignedArray1<'_, f64>) -> PyResult<()> {
        let values = values.as_slice()?;
        py.detach(|| self.inner.from_equity(values))
            .map(|_| ())
            .map_err(value_error)
    }

    #[pyo3(name = "from_pnl")]
    fn load_pnl(
        &mut self,
        py: Python<'_>,
        values: AlignedArray1<'_, f64>,
        initial_capital: f64,
    ) -> PyResult<()> {
        let values = values.as_slice()?;
        py.detach(|| self.inner.from_pnl(values, initial_capital))
            .map(|_| ())
            .map_err(value_error)
    }

    fn append(&mut self, value: f64) -> PyResult<Option<f64>> {
        self.inner.append(value).map_err(value_error)
    }

    fn extend(&mut self, py: Python<'_>, values: AlignedArray1<'_, f64>) -> PyResult<()> {
        let values = values.as_slice()?;
        py.detach(|| self.inner.extend(values))
            .map(|_| ())
            .map_err(value_error)
    }

    #[getter]
    fn value(&mut self) -> Option<f64> {
        self.inner.value()
    }

    fn compute(&mut self) -> Option<f64> {
        self.inner.compute()
    }

    fn reset(&mut self) {
        self.inner.reset();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
