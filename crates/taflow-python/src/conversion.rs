use std::ops::Deref;

use numpy::ndarray::{Dimension, Ix1, Ix2};
use numpy::{Element, PyArray1, PyReadonlyArray, PyUntypedArrayMethods};
use pyo3::prelude::*;

/// A numpy argument that a method only reads, always aligned.
///
/// The numpy crate gives no slice of a misaligned array, such as a view into a
/// packed record. Such an array is copied here, so callers may pass one.
pub(crate) struct AlignedArray<'py, T: Element, D: Dimension>(PyReadonlyArray<'py, T, D>);

pub(crate) type AlignedArray1<'py, T> = AlignedArray<'py, T, Ix1>;
pub(crate) type AlignedArray2<'py, T> = AlignedArray<'py, T, Ix2>;

impl<'a, 'py, T: Element + 'a, D: Dimension + 'a> FromPyObject<'a, 'py>
    for AlignedArray<'py, T, D>
{
    type Error = PyErr;

    fn extract(object: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let array: PyReadonlyArray<'py, T, D> = object.extract()?;
        if array.is_aligned() || !array.is_contiguous() {
            return Ok(Self(array));
        }
        // "K" keeps the order of the axes in memory.
        Ok(Self(array.call_method1("copy", ("K",))?.extract()?))
    }
}

impl<'py, T: Element, D: Dimension> Deref for AlignedArray<'py, T, D> {
    type Target = PyReadonlyArray<'py, T, D>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Converts a Rust `Vec<f64>` into a Python NumPy array.
pub fn to_py_array(py: Python<'_>, data: Vec<f64>) -> Py<PyArray1<f64>> {
    PyArray1::from_vec(py, data).into()
}

/// Three equally long output columns, returned to Python as one tuple.
pub(crate) type Columns3<'py> = (
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
);

/// Four equally long output columns, returned to Python as one tuple.
pub(crate) type Columns4<'py> = (
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
);

/// Five equally long output columns, returned to Python as one tuple.
pub(crate) type Columns5<'py> = (
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
);

/// Six equally long output columns, returned to Python as one tuple.
pub(crate) type Columns6<'py> = (
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
);

/// Seven equally long output columns, returned to Python as one tuple.
pub(crate) type Columns7<'py> = (
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
    Bound<'py, PyArray1<f64>>,
);
