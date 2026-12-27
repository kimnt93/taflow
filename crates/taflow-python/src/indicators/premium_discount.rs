use crate::conversion::AlignedArray1;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use taflow::indicators::{PremiumDiscount as State, PremiumDiscountValue};

#[pyclass]
pub struct PremiumDiscount {
    inner: State,
    zones: History<i32>,
    equilibrium: History<f64>,
}

#[pymethods]
impl PremiumDiscount {
    #[new]
    #[pyo3(signature = (window=20, *, keep_history=None))]
    fn new(window: usize, keep_history: Option<KeepHistory>) -> PyResult<Self> {
        Ok(Self {
            inner: State::new(window)
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            zones: History::new(keep_history),
            equilibrium: History::new(keep_history),
        })
    }

    fn append(&mut self, close: f64) -> (i32, f64) {
        let value = self.inner.append(close);
        self.zones.push(value.zone);
        self.equilibrium.push(value.equilibrium);
        (value.zone, value.equilibrium)
    }

    fn extend(&mut self, py: Python<'_>, close: AlignedArray1<f64>) -> PyResult<()> {
        let close = close.as_slice()?;
        let (inner, zones, equilibrium) = (
            &mut self.inner,
            &mut self.zones.lend(),
            &mut self.equilibrium.lend(),
        );
        py.detach(|| inner.extend_slice_into(close, zones, equilibrium));
        Ok(())
    }

    fn compute<'py>(
        &self,
        py: Python<'py>,
    ) -> (Bound<'py, PyArray1<i32>>, Bound<'py, PyArray1<f64>>) {
        (
            PyArray1::from_vec(py, self.zones.newest().to_vec()),
            PyArray1::from_vec(py, self.equilibrium.newest().to_vec()),
        )
    }

    #[getter]
    fn value(&self) -> Option<(i32, f64)> {
        self.inner
            .value()
            .map(|value: PremiumDiscountValue| (value.zone, value.equilibrium))
    }

    fn reset(&mut self) {
        self.inner.reset();
        self.zones.clear();
        self.equilibrium.clear();
    }
    fn __len__(&self) -> usize {
        self.zones.len()
    }
}
