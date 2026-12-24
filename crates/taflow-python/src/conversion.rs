use numpy::PyArray1;
use pyo3::prelude::*;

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
