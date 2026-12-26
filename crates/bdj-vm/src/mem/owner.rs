//! A value owned by one thread at a time, re-entrantly.
//!
//! The owning thread re-enters with a load and a compare, which is what makes a
//! whole interpreted run under one [`crate::mem::MemoryCore::hold`] cheap. Other
//! threads spin briefly, then park in a first-come, first-served line. Leaving the
//! cell while someone is in line passes ownership straight to the head, and a
//! newcomer never overtakes the line, so nobody starves however busy the others are.
//!
//! A holder that runs for long must offer the cell at its safepoints: see
//! `MemoryCore::yield_hold_if_wanted`.
#![allow(unsafe_code)]

use std::cell::{Cell, UnsafeCell};
use std::collections::VecDeque;
use std::fmt;
use std::ops::{Deref, DerefMut};

// `tests/loom_owner.rs` model-checks this file.
#[cfg(loom)]
use loom::{
    sync::atomic::{fence, AtomicBool, AtomicU64, AtomicUsize, Ordering},
    sync::{Arc, Mutex, MutexGuard},
    thread::{self, Thread},
    thread_local,
};
#[cfg(not(loom))]
use std::{
    sync::atomic::{fence, AtomicBool, AtomicU64, AtomicUsize, Ordering},
    sync::{Arc, Mutex, MutexGuard},
    thread::{self, Thread},
};

static NEXT_TID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[cfg(not(loom))]
thread_local! {
    /// This host thread's id, never reused; `0` until first asked for.
    static TID: Cell<u64> = const { Cell::new(0) };
}
#[cfg(loom)]
thread_local! {
    static TID: Cell<u64> = Cell::new(0);
}

/// The current thread's owner id (never `0`).
#[inline]
pub(crate) fn tid() -> u64 {
    let known = TID.with(Cell::get);
    if known != 0 {
        return known;
    }
    new_tid()
}

#[cold]
fn new_tid() -> u64 {
    let id = NEXT_TID.fetch_add(1, Ordering::Relaxed);
    TID.with(|t| t.set(id));
    id
}

/// Tries before a thread joins the line: about the length of one heap operation.
const SPINS: u32 = if cfg!(loom) { 1 } else { 64 };

/// A parked thread in the line.
struct Waiter {
    tid: u64,
    thread: Thread,
    granted: AtomicBool,
}

/// A value guarded as the module docs describe.
pub struct OwnerCell<T> {
    inner: UnsafeCell<T>,
    /// The owning thread's id; `0` = unowned.
    owner: AtomicU64,
    /// Re-entries by the owner; written by the owner only.
    depth: AtomicU64,
    line: Mutex<VecDeque<Arc<Waiter>>>,
    /// Length of `line`, readable without its lock.
    waiting: AtomicUsize,
}

// SAFETY: the owner word provides the exclusion and ordering a `Mutex` would.
unsafe impl<T: Send> Sync for OwnerCell<T> {}

impl<T> OwnerCell<T> {
    pub fn new(v: T) -> Self {
        OwnerCell {
            inner: UnsafeCell::new(v),
            owner: AtomicU64::new(0),
            depth: AtomicU64::new(0),
            line: Mutex::new(VecDeque::new()),
            waiting: AtomicUsize::new(0),
        }
    }

    /// Whether this thread owns the cell.
    #[inline]
    pub fn is_owner(&self) -> bool {
        self.is_owned_by(tid())
    }

    /// [`Self::is_owner`] for a caller that knows its `tid`.
    #[inline]
    pub(crate) fn is_owned_by(&self, me: u64) -> bool {
        self.owner.load(Ordering::Relaxed) == me
    }

    /// Re-enter a cell this thread already owns; `None` otherwise.
    #[inline]
    pub fn try_owner_enter(&self) -> Option<OwnGuard<'_, T>> {
        self.is_owner().then(|| {
            self.deepen();
            self.guard()
        })
    }

    /// Take the cell, waiting in line if it is owned.
    pub fn enter(&self) -> OwnGuard<'_, T> {
        self.acquire();
        self.guard()
    }

    fn guard(&self) -> OwnGuard<'_, T> {
        OwnGuard { cell: self, _p: std::marker::PhantomData }
    }

    /// [`OwnerCell::enter`] without a guard: [`OwnerCell::release`] ends the span.
    pub(crate) fn acquire(&self) {
        if self.is_owner() {
            self.deepen();
            return;
        }
        let me = tid();
        if !(0..SPINS).any(|_| self.try_take(me)) {
            self.wait_in_line(me);
        }
        self.depth.store(1, Ordering::Relaxed);
    }

    #[inline]
    fn deepen(&self) {
        let d = self.depth.load(Ordering::Relaxed);
        self.depth.store(d + 1, Ordering::Relaxed);
    }

    /// Claim an unowned cell nobody is in line for.
    #[inline]
    fn try_take(&self, me: u64) -> bool {
        let free = self.waiting.load(Ordering::Relaxed) == 0 && self.claim(me);
        if !free {
            std::hint::spin_loop();
        }
        free
    }

    fn claim(&self, tid: u64) -> bool {
        self.owner.compare_exchange(0, tid, Ordering::Acquire, Ordering::Relaxed).is_ok()
    }

    fn line(&self) -> MutexGuard<'_, VecDeque<Arc<Waiter>>> {
        self.line.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn wait_in_line(&self, me: u64) {
        let waiter = Arc::new(Waiter { tid: me, thread: thread::current(), granted: AtomicBool::new(false) });
        {
            let mut line = self.line();
            // Announce first, then look again: a releaser clears `owner` first and then
            // reads `waiting`. With a fence between the two steps on both sides, at
            // least one sees the other.
            self.waiting.store(line.len() + 1, Ordering::Relaxed);
            fence(Ordering::SeqCst);
            if line.is_empty() && self.claim(me) {
                self.waiting.store(0, Ordering::Relaxed);
                return;
            }
            line.push_back(Arc::clone(&waiter));
        }
        while !waiter.granted.load(Ordering::Acquire) {
            thread::park();
        }
    }

    /// Leave the cell once; the outermost release gives it up.
    pub(crate) fn release(&self) {
        let d = self.depth.load(Ordering::Relaxed);
        debug_assert!(d >= 1 && self.is_owner());
        self.depth.store(d.saturating_sub(1), Ordering::Relaxed);
        if d > 1 {
            return;
        }
        if self.waiting.load(Ordering::Relaxed) == 0 {
            self.owner.store(0, Ordering::Release);
            fence(Ordering::SeqCst); // Pairs with the one in `wait_in_line`.
            if self.waiting.load(Ordering::Relaxed) == 0 {
                return;
            }
            let mut line = self.line();
            // Whoever claimed the cell in between serves the line when it leaves.
            if line.front().is_some_and(|w| self.claim(w.tid)) {
                self.grant_head(&mut line);
            }
            return;
        }
        let mut line = self.line();
        let next = line.front().map_or(0, |w| w.tid);
        self.owner.store(next, Ordering::Release);
        self.grant_head(&mut line);
    }

    /// Wake the head of the line, which `owner` already names.
    fn grant_head(&self, line: &mut VecDeque<Arc<Waiter>>) {
        if let Some(head) = line.pop_front() {
            self.waiting.store(line.len(), Ordering::Relaxed);
            head.granted.store(true, Ordering::Release);
            head.thread.unpark();
        }
    }

    /// This thread owns the cell and others are in line for it.
    #[inline]
    pub(crate) fn owned_and_wanted(&self) -> bool {
        self.waiting.load(Ordering::Relaxed) != 0 && self.is_owner()
    }

    pub(crate) fn is_owned(&self) -> bool {
        self.owner.load(Ordering::Relaxed) != 0
    }

    /// Borrow the value without touching ownership state.
    ///
    /// # Safety
    /// This thread must own the cell, and must not hold the reference across an
    /// operation that could borrow the value mutably.
    #[inline]
    pub(crate) unsafe fn get_unchecked(&self) -> &T {
        &*self.inner.get()
    }

    /// [`OwnerCell::get_unchecked`], mutably.
    ///
    /// # Safety
    /// As for [`OwnerCell::get_unchecked`], with no other reference into the value in use.
    #[inline]
    #[allow(clippy::mut_from_ref)] // The owner word guarantees a single live `&mut`.
    pub(crate) unsafe fn get_unchecked_mut(&self) -> &mut T {
        &mut *self.inner.get()
    }
}

impl<T: fmt::Debug> fmt::Debug for OwnerCell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnerCell")
            .field("owner", &self.owner.load(Ordering::Relaxed))
            .field("depth", &self.depth.load(Ordering::Relaxed))
            .field("inner", &self.inner.get())
            .finish()
    }
}

/// Owns the cell until dropped, also when a panic unwinds.
pub struct OwnGuard<'a, T> {
    cell: &'a OwnerCell<T>,
    _p: std::marker::PhantomData<&'a T>,
}

impl<T> Deref for OwnGuard<'_, T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &T {
        // SAFETY: this thread owns the cell as long as the guard exists.
        unsafe { self.cell.get_unchecked() }
    }
}

impl<T> DerefMut for OwnGuard<'_, T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as in `deref`.
        unsafe { self.cell.get_unchecked_mut() }
    }
}

impl<T> Drop for OwnGuard<'_, T> {
    #[inline]
    fn drop(&mut self) {
        self.cell.release();
    }
}

#[cfg(all(test, not(loom)))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait_until(what: &str, done: impl Fn() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(20), "timed out: {what}");
            thread::sleep(Duration::from_micros(200));
        }
    }

    #[test]
    fn line_is_served_in_arrival_order() {
        let cell = Arc::new(OwnerCell::new(Vec::new()));
        cell.acquire();
        let threads: Vec<_> = (0..4)
            .map(|i| {
                let c = Arc::clone(&cell);
                let t = thread::spawn(move || c.enter().push(i));
                wait_until("thread in line", || cell.waiting.load(Ordering::SeqCst) == i + 1);
                t
            })
            .collect();
        assert!(cell.owned_and_wanted());
        cell.release();
        // Leaving does not let the last owner jump the line.
        cell.enter().push(9);
        threads.into_iter().for_each(|t| t.join().unwrap());
        assert_eq!(*cell.enter(), [0, 1, 2, 3, 9]);
    }

    #[test]
    fn contended_updates_are_exclusive() {
        let cell = Arc::new(OwnerCell::new(0u32));
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let c = Arc::clone(&cell);
                thread::spawn(move || {
                    for _ in 0..5_000 {
                        let mut outer = c.enter();
                        *outer += 1;
                        assert!(c.try_owner_enter().is_some());
                    }
                })
            })
            .collect();
        threads.into_iter().for_each(|t| t.join().unwrap());
        assert_eq!(*cell.enter(), 20_000);
        assert_eq!(cell.waiting.load(Ordering::SeqCst), 0);
    }
}
