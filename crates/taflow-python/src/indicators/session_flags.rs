use crate::conversion::AlignedArray1;
use numpy::{Element, PyArray1, PyArrayDescrMethods, PyUntypedArray, PyUntypedArrayMethods};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyFloat, PyInt, PyList, PyString, PyTuple, PyType};
use taflow::stream::session_changes;

/// float64 holds each integer below this one, and not each above it.
const ROUNDED_FROM: f64 = 9_007_199_254_740_992.0;

/// One identifier of a list. Integers are compared as they are, whatever their size.
enum Id<'py> {
    Missing,
    Integer(i64),
    Large(Bound<'py, PyAny>),
    Float(f64),
}

impl PartialEq for Id<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::Large(a), Self::Large(b)) => a.eq(b).unwrap_or(false),
            _ => false,
        }
    }
}

impl<'py> Id<'py> {
    /// `None` for anything but an integer, a float and a missing identifier: numpy
    /// knows what to do with it, or why to refuse it.
    fn read(id: Bound<'py, PyAny>) -> PyResult<Option<Self>> {
        if !id.is_instance_of::<PyInt>() {
            if let Ok(float) = id.cast::<PyFloat>() {
                let value = float.value();
                return Ok(Some(if value.is_nan() {
                    Self::Missing
                } else {
                    Self::Float(value)
                }));
            }
            if id.is_none() {
                return Ok(Some(Self::Missing));
            }
            if id.is_instance_of::<PyString>() {
                return Ok(None);
            }
            if !is_numpy(&id, "integer")? {
                let is_nan = is_numpy(&id, "floating")? && id.extract::<f64>()?.is_nan();
                return Ok(is_nan.then_some(Self::Missing));
            }
        }
        if let Ok(value) = id.extract() {
            return Ok(Some(Self::Integer(value)));
        }
        Ok(id.extract::<f64>().is_ok().then_some(Self::Large(id)))
    }

    fn as_f64(&self) -> PyResult<f64> {
        match self {
            Self::Missing => Ok(f64::NAN),
            Self::Integer(value) => Ok(*value as f64),
            Self::Large(value) => value.extract(),
            Self::Float(value) => Ok(*value),
        }
    }
}

/// Whether numpy made this scalar, as an `integer` or a `floating` one.
fn is_numpy(id: &Bound<'_, PyAny>, kind: &'static str) -> PyResult<bool> {
    static KINDS: [PyOnceLock<Py<PyType>>; 2] = [PyOnceLock::new(), PyOnceLock::new()];
    let cell = &KINDS[usize::from(kind == "floating")];
    id.is_instance(cell.import(id.py(), "numpy", kind)?)
}

/// Flags of a list of integers, floats and missing identifiers; `None` if anything
/// else is in it. One float makes float64 of them all, as numpy does.
fn list_changes<'py>(
    list: impl ExactSizeIterator<Item = Bound<'py, PyAny>>,
) -> PyResult<Option<Vec<bool>>> {
    let mut ids = Vec::with_capacity(list.len());
    let mut has_float = false;
    for id in list {
        let Some(id) = Id::read(id)? else {
            return Ok(None);
        };
        has_float |= matches!(id, Id::Float(_));
        ids.push(id);
    }
    if has_float {
        let ids: Vec<f64> = ids.iter().map(Id::as_f64).collect::<PyResult<_>>()?;
        return Ok(Some(session_changes(&ids)));
    }
    Ok(Some(session_changes(&ids)))
}

/// Flags of an array of `T`, compared in this type. Its values are copied first if they
/// are not contiguous or not in the byte order of this computer.
fn array_changes<T: Element + Clone + PartialEq>(
    array: &Bound<'_, PyUntypedArray>,
) -> PyResult<Vec<bool>> {
    if array.dtype().is_native_byteorder() != Some(false) {
        let ids = array.extract::<AlignedArray1<T>>()?;
        if let Ok(ids) = ids.as_slice() {
            return Ok(session_changes(ids));
        }
        if ids.is_aligned() {
            return Ok(session_changes(&ids.as_array().to_vec()));
        }
    }
    let copy = array.call_method1("astype", (numpy::dtype::<T>(array.py()),))?;
    let ids = copy.extract::<AlignedArray1<T>>()?;
    Ok(session_changes(ids.as_slice()?))
}

/// Flags of an array of datetime64 or timedelta64, compared by their counts.
fn count_changes(array: &Bound<'_, PyUntypedArray>) -> PyResult<Vec<bool>> {
    let int64 = numpy::dtype::<i64>(array.py());
    let counts = array.call_method1(intern!(array.py(), "astype"), (int64,))?;
    array_changes::<i64>(counts.cast()?)
}

/// Identifiers as float64: numpy converts the others, or refuses them.
fn as_float64<'py>(ids: &Bound<'py, PyAny>) -> PyResult<AlignedArray1<'py, f64>> {
    static AS_ARRAY: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let py = ids.py();
    if let Ok(array) = ids.cast::<PyUntypedArray>() {
        let dtype = array.dtype();
        if (dtype.kind(), dtype.itemsize()) == (b'f', 8)
            && dtype.is_native_byteorder() != Some(false)
        {
            return ids.extract();
        }
        return array
            .call_method1(intern!(py, "astype"), (numpy::dtype::<f64>(py),))?
            .extract();
    }
    AS_ARRAY
        .import(py, "numpy", "asarray")?
        .call1((ids, numpy::dtype::<f64>(py)))?
        .extract()
}

/// Whether float64 may have rounded integers among these.
fn may_be_rounded(ids: &[f64]) -> bool {
    // No early end: the loop is then done for several values at a time.
    ids.iter()
        .fold(false, |found, id| found | (id.abs() >= ROUNDED_FROM))
}

/// Flags of an array of objects; `None` if they are to be compared as float64.
fn object_changes(array: &Bound<'_, PyUntypedArray>) -> PyResult<Option<Vec<bool>>> {
    if array.len() == 0 {
        return Ok(None);
    }
    // The first identifier tells which kind the others are likely to be.
    let is_small = match Id::read(array.get_item(0)?)? {
        None | Some(Id::Float(_)) => return Ok(None),
        Some(Id::Missing) => true,
        Some(Id::Integer(id)) => (id as f64).abs() < ROUNDED_FROM,
        Some(Id::Large(_)) => false,
    };
    // numpy is the faster one for a long array, and small integers lose nothing there.
    if is_small && array.len() > 200 {
        let ids = as_float64(array)?;
        let ids = ids.as_slice()?;
        if !may_be_rounded(ids) {
            return Ok(Some(session_changes(ids)));
        }
    }
    list_changes(array.call_method0("tolist")?.cast::<PyList>()?.iter())
}

/// Build causal session-boundary flags from numeric session identifiers.
///
/// Takes an array, a list or a tuple. Integers are compared as they are, whatever their
/// type, and dates as their counts; what numpy can only convert is compared as float64.
/// With `refuse_rounded`, float64 values that may be rounded integers give `None`.
#[pyfunction]
#[pyo3(signature = (session_id, refuse_rounded=false))]
pub fn session_flags_array<'py>(
    py: Python<'py>,
    session_id: &Bound<'py, PyAny>,
    refuse_rounded: bool,
) -> PyResult<Option<Bound<'py, PyArray1<bool>>>> {
    let known = if let Ok(array) = session_id.cast::<PyUntypedArray>() {
        let dtype = array.dtype();
        match (dtype.kind(), dtype.itemsize()) {
            _ if array.ndim() != 1 => None,
            (b'i', 8) => Some(array_changes::<i64>(array)?),
            (b'u', 8) => Some(array_changes::<u64>(array)?),
            (b'i', 4) => Some(array_changes::<i32>(array)?),
            (b'u', 4) => Some(array_changes::<u32>(array)?),
            (b'i', 2) => Some(array_changes::<i16>(array)?),
            (b'u', 2) => Some(array_changes::<u16>(array)?),
            (b'i', 1) => Some(array_changes::<i8>(array)?),
            (b'u', 1) => Some(array_changes::<u8>(array)?),
            (b'f', 4) => Some(array_changes::<f32>(array)?),
            (b'b', _) => Some(array_changes::<bool>(array)?),
            (b'm' | b'M', _) => Some(count_changes(array)?),
            (b'O', _) => object_changes(array)?,
            _ => None,
        }
    } else if let Ok(ids) = session_id.cast::<PyList>() {
        list_changes(ids.iter())?
    } else if let Ok(ids) = session_id.cast::<PyTuple>() {
        list_changes(ids.iter())?
    } else {
        None
    };
    let flags = match known {
        Some(flags) => flags,
        None => {
            let ids = as_float64(session_id)?;
            let ids = ids.as_slice()?;
            if refuse_rounded && may_be_rounded(ids) {
                return Ok(None);
            }
            session_changes(ids)
        }
    };
    // numpy takes over a long vector sooner than it copies it, and a short one later.
    Ok(Some(if flags.len() < 10_000 {
        PyArray1::from_slice(py, &flags)
    } else {
        PyArray1::from_vec(py, flags)
    }))
}
