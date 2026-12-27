use crate::conversion::AlignedArray1;
use crate::conversion::Columns3;
use crate::history::{History, KeepHistory};
use numpy::PyArray1;
use pyo3::prelude::*;
use pyo3::sync::MutexExt;
use std::sync::{Mutex, MutexGuard, PoisonError};
use taflow::error::TaResult;
use taflow::indicators::{SessionVolumeLevels as State, SessionVolumeLevelsValue};

/// A long `extend` runs without the GIL. Another thread that uses the same object
/// meanwhile waits for it at the lock, as it did for the GIL.
#[pyclass(frozen)]
pub struct SessionVolumeLevels(Mutex<Levels>);

struct Levels {
    inner: State,
    point_of_control: History<f64>,
    value_area_high: History<f64>,
    value_area_low: History<f64>,
}

impl Levels {
    /// Not inlined: beside the code that gives the GIL back, the loop has too few
    /// registers and reads its pointers from the stack at each bar.
    #[inline(never)]
    fn extend(
        &mut self,
        high: &[f64],
        low: &[f64],
        close: &[f64],
        volume: &[f64],
        anchor: &[bool],
    ) -> TaResult<()> {
        self.inner.extend_slice_into(
            high,
            low,
            close,
            volume,
            anchor,
            &mut self.point_of_control.lend(),
            &mut self.value_area_high.lend(),
            &mut self.value_area_low.lend(),
        )
    }
}

impl SessionVolumeLevels {
    /// No Python code may run while the lock is held: it could ask for it again.
    fn lock(&self, py: Python<'_>) -> MutexGuard<'_, Levels> {
        self.0
            .lock_py_attached(py)
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[pymethods]
impl SessionVolumeLevels {
    #[new]
    #[pyo3(signature = (bins=24, value_area=0.7, bin_size=None, *, keep_history=None))]
    fn new(
        bins: usize,
        value_area: f64,
        bin_size: Option<f64>,
        keep_history: Option<KeepHistory>,
    ) -> PyResult<Self> {
        let state = match bin_size {
            Some(bin_size) => State::with_bin_size(bin_size, value_area),
            None => State::new(bins, value_area),
        };
        Ok(Self(Mutex::new(Levels {
            inner: state
                .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))?,
            point_of_control: History::new(keep_history),
            value_area_high: History::new(keep_history),
            value_area_low: History::new(keep_history),
        })))
    }
    fn append(
        &self,
        py: Python<'_>,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
        anchor: bool,
    ) -> (f64, f64, f64) {
        let mut levels = self.lock(py);
        let value = levels.inner.append(high, low, close, volume, anchor);
        levels.point_of_control.push(value.point_of_control);
        levels.value_area_high.push(value.value_area_high);
        levels.value_area_low.push(value.value_area_low);
        (
            value.point_of_control,
            value.value_area_high,
            value.value_area_low,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn extend(
        &self,
        py: Python<'_>,
        high: AlignedArray1<f64>,
        low: AlignedArray1<f64>,
        close: AlignedArray1<f64>,
        volume: AlignedArray1<f64>,
        anchor: AlignedArray1<bool>,
    ) -> PyResult<()> {
        let (high, low, close, volume, anchor) = (
            high.as_slice()?,
            low.as_slice()?,
            close.as_slice()?,
            volume.as_slice()?,
            anchor.as_slice()?,
        );
        py.detach(|| {
            let mut levels = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            levels.extend(high, low, close, volume, anchor)
        })
        .map_err(|error| pyo3::exceptions::PyValueError::new_err(error.to_string()))
    }
    fn compute<'py>(&self, py: Python<'py>) -> Columns3<'py> {
        let (point_of_control, value_area_high, value_area_low) = {
            let levels = self.lock(py);
            (
                levels.point_of_control.newest().to_vec(),
                levels.value_area_high.newest().to_vec(),
                levels.value_area_low.newest().to_vec(),
            )
        };
        (
            PyArray1::from_vec(py, point_of_control),
            PyArray1::from_vec(py, value_area_high),
            PyArray1::from_vec(py, value_area_low),
        )
    }
    #[getter]
    fn value(&self, py: Python<'_>) -> Option<(f64, f64, f64)> {
        self.lock(py)
            .inner
            .value()
            .map(|value: SessionVolumeLevelsValue| {
                (
                    value.point_of_control,
                    value.value_area_high,
                    value.value_area_low,
                )
            })
    }
    fn reset(&self, py: Python<'_>) {
        let mut levels = self.lock(py);
        levels.inner.reset();
        levels.point_of_control.clear();
        levels.value_area_high.clear();
        levels.value_area_low.clear();
    }
    fn __len__(&self, py: Python<'_>) -> usize {
        self.lock(py).point_of_control.len()
    }
}
