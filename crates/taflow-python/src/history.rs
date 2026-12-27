//! The outputs that an indicator keeps for `compute()`, with or without a limit.
//!
//! Every column of outputs is a [`History`]. It has no constructor without a limit
//! and is no `Vec`, so a binding that forgets `keep_history` or the trimming after a
//! bulk call does not compile.

use std::ops::{Deref, DerefMut};

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// Outputs beyond the limit that a small history collects before it drops them.
const MIN_BLOCK: usize = 64;

/// The number behind `keep_history=N`: a whole number from 1 up.
#[derive(Debug, Clone, Copy)]
pub(crate) struct KeepHistory(usize);

impl<'a, 'py> FromPyObject<'a, 'py> for KeepHistory {
    type Error = PyErr;

    fn extract(object: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let refuse = || {
            let given = match object.repr() {
                Ok(text) => text.to_string_lossy().chars().take(80).collect(),
                Err(_) => object.get_type().to_string(),
            };
            PyValueError::new_err(format!(
                "keep_history must be None or a whole number of at least 1, not {given}"
            ))
        };
        // A bool of Python or numpy also counts as a whole number there.
        if object.extract::<bool>().is_ok() {
            return Err(refuse());
        }
        let operator = PyModule::import(object.py(), "operator")?;
        let number = operator
            .call_method1("index", (object,))
            .map_err(|_| refuse())?;
        if number.lt(1)? {
            return Err(refuse());
        }
        // No feed reaches a number that a usize cannot hold.
        Ok(Self(number.extract().unwrap_or(usize::MAX)))
    }
}

/// One column of outputs: all of them, or the newest ones up to a limit.
///
/// With a limit, old outputs leave in blocks of at least the limit, so an output is
/// moved less than once on average, whatever the limit is.
pub(crate) struct History<T> {
    stored: Vec<T>,
    /// Outputs that have left since the start or the last `clear`.
    dropped: usize,
    /// Newest outputs to keep.
    limit: usize,
    /// Outputs that may be stored at once, `usize::MAX` without a limit.
    room: usize,
}

impl<T: Copy> History<T> {
    /// A column with one output for each bar.
    pub(crate) fn new(keep_history: Option<KeepHistory>) -> Self {
        Self::with_rows(keep_history, 1)
    }

    /// A column with `width` outputs for each bar, which are pushed together.
    pub(crate) fn with_rows(keep_history: Option<KeepHistory>, width: usize) -> Self {
        let limit = keep_history.map_or(usize::MAX, |KeepHistory(rows)| rows.saturating_mul(width));
        Self {
            stored: Vec::new(),
            dropped: 0,
            limit,
            room: limit.saturating_add(limit.max(MIN_BLOCK)),
        }
    }

    #[inline]
    pub(crate) fn push(&mut self, output: T) {
        // One branch, so that the usual push has no second check for a full Vec.
        if self.stored.len() == self.stored.capacity() {
            self.push_full(output);
        } else {
            self.stored.push(output);
        }
    }

    /// Push the outputs of one bar.
    #[inline]
    pub(crate) fn push_row(&mut self, outputs: impl ExactSizeIterator<Item = T>) {
        if self.stored.capacity() - self.stored.len() < outputs.len() {
            self.make_room(outputs.len());
        }
        self.stored.extend(outputs);
    }

    /// The stored outputs as a `Vec` that a bulk method of the core appends to.
    ///
    /// When the loan ends, also by an error or a panic, the outputs beyond the limit
    /// leave and their memory goes back.
    #[inline]
    pub(crate) fn lend(&mut self) -> Lent<'_, T> {
        Lent(self)
    }

    /// The outputs to show: all of them, or the newest ones up to the limit.
    #[inline]
    pub(crate) fn newest(&self) -> &[T] {
        &self.stored[self.stored.len().saturating_sub(self.limit)..]
    }

    /// Outputs since the start or the last `clear`, also those that have left.
    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.dropped + self.stored.len()
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.stored.clear();
        self.dropped = 0;
    }

    #[cold]
    #[inline(never)]
    fn push_full(&mut self, output: T) {
        self.make_room(1);
        self.stored.push(output);
    }

    /// Drop the oldest outputs or take more memory, so that `count` more fit.
    #[cold]
    #[inline(never)]
    fn make_room(&mut self, count: usize) {
        let length = self.stored.len();
        if length + count > self.room {
            let excess = length - self.newest().len();
            self.stored.drain(..excess);
            self.dropped += excess;
        }
        // Double, as a Vec does, but not beyond the room.
        let length = self.stored.len();
        let target = (length + count).max(2 * length).max(4).min(self.room);
        self.stored.reserve_exact(target - length);
    }

    /// Keep the newest outputs in a new buffer and give the large one back.
    #[cold]
    #[inline(never)]
    fn give_back(&mut self) {
        let mut kept = Vec::with_capacity(self.room);
        kept.extend_from_slice(self.newest());
        self.dropped += self.stored.len() - kept.len();
        self.stored = kept;
    }
}

/// The loan of a [`History`]; see [`History::lend`].
pub(crate) struct Lent<'a, T: Copy>(&'a mut History<T>);

impl<T: Copy> Deref for Lent<'_, T> {
    type Target = Vec<T>;

    #[inline]
    fn deref(&self) -> &Vec<T> {
        &self.0.stored
    }
}

impl<T: Copy> DerefMut for Lent<'_, T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.0.stored
    }
}

impl<T: Copy> Drop for Lent<'_, T> {
    #[inline]
    fn drop(&mut self) {
        if self.0.stored.capacity() > self.0.room {
            self.0.give_back();
        }
    }
}
