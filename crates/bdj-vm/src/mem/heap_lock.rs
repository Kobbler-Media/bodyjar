//! The heap's owner lock and its contention counters.
#![allow(unsafe_code)] // Forwards `OwnerCell`'s owner-only accessors.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use super::heap::{Heap, HeapConfig};
use super::owner::{OwnGuard, OwnerCell};
use super::stats::StatsSnapshot;

/// The heap behind its single-owner cell ([`OwnerCell`]): re-entrant, first come
/// first served between threads. An acquisition that has to wait counts as a stall.
pub struct HeapLock {
    inner: OwnerCell<Heap>,
    stall_count: AtomicU64,
    stall_ns: AtomicU64,
}

impl fmt::Debug for HeapLock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("HeapLock")
        .field("inner", &self.inner)
        .field("stall_count", &self.stall_count.load(Ordering::Relaxed))
        .field("stall_ns", &self.stall_ns.load(Ordering::Relaxed))
        .finish()
    }
}

impl HeapLock {
    pub fn new(cfg: HeapConfig) -> HeapLock {
        HeapLock {
            inner: OwnerCell::new(Heap::new(cfg)),
            stall_count: AtomicU64::new(0),
            stall_ns: AtomicU64::new(0),
        }
    }

    /// An acquisition counts as a stall only when another thread owned the heap.
    pub fn lock(&self) -> OwnGuard<'_, Heap> {
        if let Some(g) = self.inner.try_owner_enter() {
            return g;
        }
        let occupied = self.inner.is_owned();
        let t0 = Instant::now();
        let g = self.inner.enter();
        if occupied {
            let ns = t0.elapsed().as_nanos() as u64;
            self.stall_count.fetch_add(1, Ordering::Relaxed);
            self.stall_ns.fetch_add(ns, Ordering::Relaxed);
        }
        g
    }

    /// Own the heap without a guard, until [`HeapLock::hold_release`].
    pub(crate) fn hold_acquire(&self) {
        self.inner.acquire();
    }

    /// This thread owns the heap and others are in line for it.
    pub(crate) fn owned_and_wanted(&self) -> bool {
        self.inner.owned_and_wanted()
    }

    pub(crate) fn hold_release(&self) {
        self.inner.release();
    }

    #[inline]
    pub(crate) fn is_owned_by(&self, me: u64) -> bool {
        self.inner.is_owned_by(me)
    }

    /// Borrow the heap without acquiring it.
    ///
    /// # Safety
    /// This thread must own the heap, and must not hold the reference across an operation that
    /// could borrow the heap mutably.
    pub(crate) unsafe fn get_unchecked(&self) -> &Heap {
        self.inner.get_unchecked()
    }

    /// [`HeapLock::get_unchecked`], mutably.
    ///
    /// # Safety
    /// As for [`HeapLock::get_unchecked`], with no other reference into the heap in use.
    // Ownership guarantees a single live `&mut`.
    #[allow(clippy::mut_from_ref)]
    pub(crate) unsafe fn get_unchecked_mut(&self) -> &mut Heap {
        self.inner.get_unchecked_mut()
    }

    /// (stalls, nanoseconds spent in them).
    pub fn stall_counters(&self) -> (u64, u64) {
        (
            self.stall_count.load(Ordering::Relaxed),
            self.stall_ns.load(Ordering::Relaxed),
        )
    }

    pub fn snapshot(&self) -> StatsSnapshot {
        let (stalls, stall_ns) = self.stall_counters();
        let g = self.lock();
        g.snapshot(stalls, stall_ns)
    }
}
