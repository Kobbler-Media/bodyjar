//! The heap's backing store: one zero-initialised, never-moving block that a
//! heap address indexes directly (`base + addr`).
//!
//! The whole configured heap is reserved on first use. `alloc_zeroed` of a block
//! this size is a fresh anonymous mapping on every target, so only touched pages
//! cost memory. That needs an alignment `calloc` gives: for a larger one the
//! allocator clears the block by hand, which touches all of it.
#![allow(unsafe_code)] // Raw arena access; every accessor is bounds-checked against `len`.

use std::alloc::{alloc_zeroed, dealloc, Layout};

use super::heap::PAGE_SIZE;

pub(super) struct Arena {
    base: *mut u8,
    len: usize,
}

// SAFETY: the arena uniquely owns its block, like a `Box<[u8]>`.
unsafe impl Send for Arena {}

impl std::fmt::Debug for Arena {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Arena({} MiB)", self.len / PAGE_SIZE)
    }
}

impl Arena {
    /// An arena with nothing reserved yet.
    pub(super) const EMPTY: Arena = Arena {
        base: std::ptr::null_mut(),
        len: 0,
    };

    fn layout(len: usize) -> Option<Layout> {
        Layout::from_size_align(len, align_of::<u64>()).ok()
    }

    /// Reserve `pages` MiB; `None` when the host refuses.
    pub(super) fn reserve(pages: usize) -> Option<Arena> {
        let len = pages.checked_mul(PAGE_SIZE).filter(|&n| n != 0)?;
        // SAFETY: the layout has a non-zero size.
        let base = unsafe { alloc_zeroed(Self::layout(len)?) };
        (!base.is_null()).then_some(Arena { base, len })
    }

    pub(super) fn is_reserved(&self) -> bool {
        self.len != 0
    }

    pub(super) fn base(&self) -> *mut u8 {
        self.base
    }

    pub(super) fn bytes(&self, at: u32, len: u32) -> Option<&[u8]> {
        self.check(at, len)?;
        // SAFETY: `check` bounds the range inside the initialised block.
        Some(unsafe { std::slice::from_raw_parts(self.base.add(at as usize), len as usize) })
    }

    pub(super) fn bytes_mut(&mut self, at: u32, len: u32) -> Option<&mut [u8]> {
        self.check(at, len)?;
        // SAFETY: as in `bytes`; `&mut self` makes the borrow unique.
        Some(unsafe { std::slice::from_raw_parts_mut(self.base.add(at as usize), len as usize) })
    }

    #[inline]
    fn check(&self, at: u32, len: u32) -> Option<()> {
        (at as usize)
            .checked_add(len as usize)
            .is_some_and(|end| end <= self.len)
            .then_some(())
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        if let (true, Some(layout)) = (self.is_reserved(), Self::layout(self.len)) {
            // SAFETY: `base` came from `alloc_zeroed` with this layout.
            unsafe { dealloc(self.base, layout) };
        }
    }
}
