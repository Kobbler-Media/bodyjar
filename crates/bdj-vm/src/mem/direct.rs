//! Raw access for the fast tier, which owns the heap and handle table for as long
//! as it runs (see [`MemoryCore::hold`]) and skips per-access checks.
#![allow(unsafe_code)] // Forwards the owner-only accessors of both cells.

use super::owner::tid;
use super::{HoldState, JRef, MemError, MemoryCore, RefMap};
use std::sync::Arc;

impl MemoryCore {
    /// Make [`Self::arena_base`] valid for reads at address 0, even before the
    /// first allocation.
    pub(crate) fn reserve_arena(&self) -> Result<(), MemError> {
        self.heap.lock().reserve_arena()
    }

    /// Ownership of this heap for a scope whose [`Self::hold`] may belong to another
    /// machine's heap. `None` when this thread already owns it.
    pub(crate) fn own(&self) -> Option<HoldState> {
        if self.held_here() {
            return None;
        }
        let mut state = HoldState {
            heap: Arc::clone(&self.heap),
            handles: Arc::clone(&self.handles),
            wanted_since: None,
        };
        state.engage();
        Some(state)
    }

    /// The arena's base pointer: `base + address` is an object's header.
    ///
    /// # Safety
    /// This thread owns the heap.
    #[inline(always)]
    pub(crate) unsafe fn arena_base(&self) -> *mut u8 {
        self.heap.get_unchecked().base()
    }

    /// Allocate a zeroed object without minting a handle.
    ///
    /// # Safety
    /// This thread owns the heap and holds no reference into it.
    #[inline]
    pub(crate) unsafe fn alloc_owned(&self, size: u32, class: u32, map: RefMap) -> Result<u32, MemError> {
        self.heap.get_unchecked_mut().alloc_mapped(size, class, map)
    }

    /// The address behind a handle; 0 for null or stale ones.
    ///
    /// # Safety
    /// This thread owns the handle table.
    #[inline(always)]
    pub(crate) unsafe fn address_or_null(&self, r: JRef) -> u32 {
        self.handles.get_unchecked().resolve(r).unwrap_or(0)
    }

    /// The handle of the live object at `addr`, minted on first use. Not recorded.
    ///
    /// # Safety
    /// This thread owns the heap and `addr` is a live object.
    #[inline(always)]
    pub(crate) unsafe fn owned_handle(&self, addr: u32) -> JRef {
        let word = self.arena_base().add((addr + super::heap::HANDLE_OFF) as usize).cast::<u32>();
        let known = JRef(word.read());
        if self.handles.get_unchecked().resolve(known).ok() == Some(addr) {
            return known;
        }
        self.handle_at(addr).unwrap_or(JRef::NULL)
    }
}

// Word access through handles. Every operation is a leaf under ownership of both
// cells, so no second reference into either can exist while one is out.
impl MemoryCore {
    /// Whether this thread owns both the heap and the handle table.
    #[inline]
    pub(crate) fn held_here(&self) -> bool {
        let me = tid();
        self.heap.is_owned_by(me) && self.handles.is_owned_by(me)
    }

    /// The class id in the header of the object `r` names.
    #[inline]
    pub(crate) fn class_id_of(&self, r: JRef) -> Result<u32, MemError> {
        self.first_words(r).map_or_else(|| self.read_word(r, 0), |words| words.map(|w| w[0]))
    }

    /// The length word of the array `r`.
    #[inline]
    pub(crate) fn array_len_of(&self, r: JRef) -> Result<u32, MemError> {
        const LEN: usize = super::objmodel::REF_ARRAY_LEN_OFF as usize / 4;
        self.first_words(r).map_or_else(|| self.read_word(r, LEN as u32 * 4), |words| words.map(|w| w[LEN]))
    }

    /// The words every object has, as the smallest block holds 16 bytes. `None` when
    /// this thread does not own the heap.
    #[inline]
    fn first_words(&self, r: JRef) -> Option<Result<[u32; 4], MemError>> {
        if !self.held_here() {
            return None;
        }
        // SAFETY: ownership was just checked; a live handle names a live object, whose
        // block is aligned for `u64` and at least 16 bytes long.
        Some(unsafe {
            self.handles.get_unchecked().resolve(r).map(|addr| self.arena_base().add(addr as usize).cast::<[u32; 4]>().read())
        })
    }

    /// [`Self::read_word`] when this thread owns the heap; `None` when it does not.
    #[inline]
    pub(crate) fn owned_read_u32(&self, r: JRef, off: u32) -> Option<Result<u32, MemError>> {
        if !self.held_here() {
            return None;
        }
        // SAFETY: ownership was just checked; see above.
        Some(unsafe {
            let addr = match self.handles.get_unchecked().resolve(r) {
                Ok(a) => a,
                Err(e) => return Some(Err(e)),
            };
            self.heap.get_unchecked().read_u32(addr, off)
        })
    }

    #[inline]
    pub(crate) fn owned_read_u64(&self, r: JRef, off: u32) -> Option<Result<u64, MemError>> {
        if !self.held_here() {
            return None;
        }
        // SAFETY: as in `owned_read_u32`.
        Some(unsafe {
            let addr = match self.handles.get_unchecked().resolve(r) {
                Ok(a) => a,
                Err(e) => return Some(Err(e)),
            };
            self.heap.get_unchecked().read_u64(addr, off)
        })
    }

    #[inline]
    pub(crate) fn owned_write_u32(&self, r: JRef, off: u32, v: u32) -> Option<Result<(), MemError>> {
        if !self.held_here() {
            return None;
        }
        // SAFETY: as in `owned_read_u32`.
        Some(unsafe {
            let addr = match self.handles.get_unchecked().resolve(r) {
                Ok(a) => a,
                Err(e) => return Some(Err(e)),
            };
            self.heap.get_unchecked_mut().write_u32(addr, off, v)
        })
    }

    #[inline]
    pub(crate) fn owned_write_u64(&self, r: JRef, off: u32, v: u64) -> Option<Result<(), MemError>> {
        if !self.held_here() {
            return None;
        }
        // SAFETY: as in `owned_read_u32`.
        Some(unsafe {
            let addr = match self.handles.get_unchecked().resolve(r) {
                Ok(a) => a,
                Err(e) => return Some(Err(e)),
            };
            self.heap.get_unchecked_mut().write_u64(addr, off, v)
        })
    }

    #[inline]
    pub(crate) fn owned_resolve(&self, r: JRef) -> Option<Result<u32, MemError>> {
        if !self.held_here() {
            return None;
        }
        // SAFETY: as in `owned_read_u32`.
        Some(unsafe { self.handles.get_unchecked().resolve(r) })
    }
}
