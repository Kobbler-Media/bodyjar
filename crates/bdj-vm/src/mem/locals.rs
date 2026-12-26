//! The references Rust code holds in variables: a list per thread, in frames that
//! open and close with the native or host code they belong to.
#![allow(unsafe_code)] // The list never leaves its thread, and no borrow of it leaves a method.

use std::cell::{Cell, UnsafeCell};
use std::fmt;

use super::{JRef, MemoryCore};

/// References the list has room for however few it holds.
const ROOMY: usize = 1 << 14;

pub(super) struct Locals {
    refs: UnsafeCell<Vec<JRef>>,
    /// Rust code is running, not bytecode, whose references are in registers.
    recording: Cell<bool>,
    /// The longest the list got, in builds with debug assertions.
    most: Cell<usize>,
}

/// Where a frame of the list began, and what to go back to.
#[must_use]
pub(crate) struct LocalsMark {
    len: usize,
    recording: bool,
}

impl Locals {
    pub(super) fn new() -> Locals {
        Locals { refs: UnsafeCell::new(Vec::new()), recording: Cell::new(true), most: Cell::new(0) }
    }
}

impl fmt::Debug for Locals {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Locals").field("recording", &self.recording).finish_non_exhaustive()
    }
}

impl MemoryCore {
    /// Keep `r` for the running frame, if Rust code is running.
    #[inline(always)]
    pub(crate) fn record(&self, r: JRef) {
        if self.locals.recording.get() {
            self.keep(r);
        }
    }

    /// Keep `r` for the running frame.
    #[inline]
    pub(crate) fn keep(&self, r: JRef) {
        // SAFETY: `Locals` is not `Sync`, and no other borrow exists outside these methods.
        let refs = unsafe { &mut *self.locals.refs.get() };
        if !r.is_null() && refs.last() != Some(&r) {
            refs.push(r);
        }
    }

    /// Start a frame; `recording` is false for bytecode.
    #[inline]
    pub(crate) fn open_locals(&self, recording: bool) -> LocalsMark {
        LocalsMark { len: self.local_count(), recording: self.locals.recording.replace(recording) }
    }

    /// End the frame `mark` is of, forgetting what it kept.
    #[inline]
    pub(crate) fn close_locals(&self, mark: LocalsMark) {
        self.locals.recording.set(mark.recording);
        if cfg!(debug_assertions) {
            self.locals.most.set(self.locals.most.get().max(self.local_count()));
        }
        // SAFETY: as in `keep`.
        let refs = unsafe { &mut *self.locals.refs.get() };
        refs.truncate(mark.len);
        if refs.capacity() > ROOMY {
            refs.shrink_to(ROOMY);
        }
    }

    /// How many references are kept.
    #[inline]
    pub(crate) fn local_count(&self) -> usize {
        // SAFETY: as in `keep`.
        unsafe { &*self.locals.refs.get() }.len()
    }

    /// The longest the list got since the last call.
    pub(crate) fn take_most_locals(&self) -> usize {
        self.locals.most.take()
    }

    pub(crate) fn push_locals(&self, roots: &mut Vec<JRef>) {
        // SAFETY: as in `keep`.
        roots.extend_from_slice(unsafe { &*self.locals.refs.get() });
    }
}
