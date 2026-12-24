use numpy::PyReadonlyArray1;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use taflow_metrics::{metrics::EntropicValueAtRisk as State, NanPolicy};

fn value_error(error: impl ToString) -> PyErr {
    PyValueError::new_err(error.to_string())
}
/// Native state backing `taflow.metrics.EntropicValueAtRisk`.
#[pyclass(module = "taflow._native.metrics")]
pub(crate) struct EntropicValueAtRisk {
    inner: State,
}

#[pymethods]
impl EntropicValueAtRisk {
    #[new]
    #[pyo3(signature = (cutoff=0.05, nan_policy="omit"))]
    fn new(cutoff: f64, nan_policy: &str) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(
                cutoff,
                NanPolicy::try_from(nan_policy).map_err(value_error)?,
            )
            .map_err(value_error)?,
        })
    }

    #[pyo3(name = "from_returns")]
    fn load_returns(&mut self, py: Python<'_>, returns: PyReadonlyArray1<'_, f64>) -> PyResult<()> {
        let returns = returns.as_slice()?;
        py.allow_threads(|| self.inner.from_returns(returns))
            .map(|_| ())
            .map_err(value_error)
    }

    #[pyo3(name = "from_log_returns")]
    fn load_log_returns(
        &mut self,
        py: Python<'_>,
        values: PyReadonlyArray1<'_, f64>,
    ) -> PyResult<()> {
        let values = values.as_slice()?;
        py.allow_threads(|| self.inner.from_log_returns(values))
            .map(|_| ())
            .map_err(value_error)
    }

    #[pyo3(name = "from_equity")]
    fn load_equity(&mut self, py: Python<'_>, values: PyReadonlyArray1<'_, f64>) -> PyResult<()> {
        let values = values.as_slice()?;
        py.allow_threads(|| self.inner.from_equity(values))
            .map(|_| ())
            .map_err(value_error)
    }

    #[pyo3(name = "from_pnl")]
    fn load_pnl(
        &mut self,
        py: Python<'_>,
        values: PyReadonlyArray1<'_, f64>,
        initial_capital: f64,
    ) -> PyResult<()> {
        let values = values.as_slice()?;
        py.allow_threads(|| self.inner.from_pnl(values, initial_capital))
            .map(|_| ())
            .map_err(value_error)
    }

    fn append(&mut self, value: f64) -> PyResult<()> {
        self.inner.append(value).map_err(value_error)
    }

    fn extend(&mut self, py: Python<'_>, values: PyReadonlyArray1<'_, f64>) -> PyResult<()> {
        let values = values.as_slice()?;
        py.allow_threads(|| self.inner.extend(values))
            .map_err(value_error)
    }

    #[getter]
    fn value(&mut self, py: Python<'_>) -> Option<f64> {
        py.allow_threads(|| self.inner.value())
    }

    fn compute(&mut self, py: Python<'_>) -> Option<f64> {
        py.allow_threads(|| self.inner.compute())
    }

    fn reset(&mut self) {
        self.inner.reset();
    }

    fn __len__(&self) -> usize {
        self.inner.len()
    }
}
