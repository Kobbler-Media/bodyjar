//! The lock of a monitor: re-entrant, and one compare-and-swap to enter and one to leave
//! while no other thread wants it.
//!
//! A thread that finds it taken joins a line. The lock is not reserved for the line, as
//! handing it over every time would cost a thread switch per release, but whoever has
//! been overtaken too often gets it directly.

use std::collections::VecDeque;

// `tests/loom_monitor.rs` model-checks this file.
#[cfg(loom)]
use loom::{
    sync::atomic::{AtomicU32, Ordering},
    sync::{Mutex, MutexGuard},
    thread,
};
#[cfg(not(loom))]
use std::{
    sync::atomic::{AtomicU32, Ordering},
    sync::{Mutex, MutexGuard},
    thread,
};
pub(crate) use thread::{current as this_thread, Thread};

/// Set in the word while the line is not empty: leaving the lock must then serve the line.
const QUEUED: u32 = 1;

/// How often a thread in line is overtaken before the lock is handed to it.
const MAX_OVERTAKEN: u32 = if cfg!(loom) { 1 } else { 16 };

#[derive(Debug)]
struct Entrant {
    tid: u32,
    thread: Thread,
    /// The number of entries it will own the lock with.
    count: u32,
    overtaken: u32,
}

/// See the module docs. Threads go by their [`tid`](crate::mem::owner::tid).
#[derive(Debug)]
pub(crate) struct Lock {
    /// The owner's id shifted left by one, 0 if there is none, and [`QUEUED`].
    word: AtomicU32,
    /// Entries the owner has yet to leave. Only the owner uses it.
    count: AtomicU32,
    line: Mutex<VecDeque<Entrant>>,
}

impl Lock {
    pub(crate) fn new() -> Lock {
        Lock { word: AtomicU32::new(0), count: AtomicU32::new(0), line: Mutex::new(VecDeque::new()) }
    }

    fn line(&self) -> MutexGuard<'_, VecDeque<Entrant>> {
        self.line.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[inline]
    pub(crate) fn is_owned_by(&self, me: u32) -> bool {
        self.word.load(Ordering::Relaxed) >> 1 == me
    }

    /// Enter if the lock is free or this thread's.
    #[inline]
    pub(crate) fn try_enter(&self, me: u32) -> bool {
        if self.is_owned_by(me) {
            self.count.store(self.count.load(Ordering::Relaxed) + 1, Ordering::Relaxed);
            return true;
        }
        self.claim(me, 1)
    }

    /// Own the lock `count` times if it is free.
    #[inline]
    fn claim(&self, me: u32, count: u32) -> bool {
        let mut word = self.word.load(Ordering::Relaxed);
        while word >> 1 == 0 {
            match self.word.compare_exchange(word, me << 1 | word, Ordering::Acquire, Ordering::Relaxed) {
                Ok(_) => {
                    self.count.store(count, Ordering::Relaxed);
                    return true;
                }
                Err(now) => word = now,
            }
        }
        false
    }

    /// Leave once. False if this thread does not own the lock.
    #[inline]
    pub(crate) fn leave(&self, me: u32) -> bool {
        if !self.is_owned_by(me) {
            return false;
        }
        match self.count.load(Ordering::Relaxed) {
            1 => self.give_up(me),
            n => self.count.store(n - 1, Ordering::Relaxed),
        }
        true
    }

    /// How often this thread, the owner, has entered.
    pub(crate) fn count(&self) -> u32 {
        self.count.load(Ordering::Relaxed)
    }

    /// Leave as often as this thread, the owner, entered.
    pub(crate) fn leave_entirely(&self, me: u32) {
        self.give_up(me);
    }

    #[inline]
    fn give_up(&self, me: u32) {
        if self.word.compare_exchange(me << 1, 0, Ordering::Release, Ordering::Relaxed).is_err() {
            self.serve_line();
        }
    }

    /// Give up a lock others are in line for.
    #[cold]
    fn serve_line(&self) {
        let mut line = self.line();
        let Some(head) = line.front_mut() else {
            self.word.store(0, Ordering::Release);
            return;
        };
        head.overtaken += 1;
        let thread = head.thread.clone();
        let mut word = QUEUED;
        if head.overtaken > MAX_OVERTAKEN {
            self.count.store(head.count, Ordering::Relaxed);
            word = head.tid << 1;
            line.pop_front();
            word |= u32::from(!line.is_empty());
        }
        self.word.store(word, Ordering::Release);
        // The thread needs the line at once.
        drop(line);
        thread.unpark();
    }

    /// Put a parked thread in line. Only the owner may do this for another thread.
    pub(crate) fn queue(&self, tid: u32, thread: Thread, count: u32) {
        let mut line = self.line();
        line.push_back(Entrant { tid, thread, count, overtaken: 0 });
        self.word.fetch_or(QUEUED, Ordering::Relaxed);
    }

    /// Own the lock `count` times, blocking until it is free. The thread may be in line
    /// already, or have been handed the lock.
    pub(crate) fn block_until_owned(&self, me: u32, count: u32) {
        while !self.take_turn(me, count) {
            thread::park();
        }
    }

    fn take_turn(&self, me: u32, count: u32) -> bool {
        let mut line = self.line();
        if self.word.load(Ordering::Acquire) >> 1 == me {
            return true;
        }
        if !line.iter().any(|e| e.tid == me) {
            line.push_back(Entrant { tid: me, thread: this_thread(), count, overtaken: 0 });
            // Before looking whether the lock is free: whoever leaves it later sees this.
            self.word.fetch_or(QUEUED, Ordering::Relaxed);
        }
        self.claim_from_line(&mut line, me, count)
    }

    /// Own the lock `count` times if it is free, leaving the line if in it.
    pub(crate) fn try_take_turn(&self, me: u32, count: u32) -> bool {
        self.claim_from_line(&mut self.line(), me, count)
    }

    fn claim_from_line(&self, line: &mut VecDeque<Entrant>, me: u32, count: u32) -> bool {
        let claimed = self.claim(me, count);
        if claimed {
            line.retain(|e| e.tid != me);
            if line.is_empty() {
                self.word.fetch_and(!QUEUED, Ordering::Relaxed);
            }
        }
        claimed
    }

    #[cfg(test)]
    pub(crate) fn is_idle(&self) -> bool {
        self.word.load(Ordering::Relaxed) == 0 && self.line().is_empty()
    }
}
