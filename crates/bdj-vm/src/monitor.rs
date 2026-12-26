//! The monitors of objects, in a side table (`Shared::monitors`) keyed by handle bits, which are an
//! object's identity. An entry is made on first use and dropped once a collection has found its
//! object dead.
//!
//! `notify` moves waiters to the lock's line. A waiter that leaves for another reason takes its
//! cell out first, so that no notification is lost on it. Lock order: the waiters, then the lock's
//! line.

mod lock;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::mem::owner::tid;
use crate::thread::{ThreadRecord, ThreadState};
use lock::{this_thread, Lock, Thread};

/// The ids are handed out in order, so half of a `u32` is plenty.
#[inline]
pub(crate) fn current_thread() -> u32 {
    tid() as u32
}

#[derive(Debug)]
pub struct Monitor {
    lock: Lock,
    /// Threads in `Object.wait` nobody has notified yet, first come first.
    waiters: Mutex<VecDeque<Arc<WaiterCell>>>,
}

impl Default for Monitor {
    fn default() -> Monitor {
        Monitor::new()
    }
}

#[derive(Debug)]
pub struct WaiterCell {
    woken: AtomicBool,
    tid: u32,
    thread: Thread,
    record: Option<Arc<ThreadRecord>>,
    /// The number of entries to restore.
    count: u32,
}

impl WaiterCell {
    /// Whether a `notify` or `notifyAll` selected this waiter.
    pub fn is_woken(&self) -> bool {
        self.woken.load(Ordering::Acquire)
    }
}

impl Monitor {
    pub fn new() -> Monitor {
        Monitor { lock: Lock::new(), waiters: Mutex::new(VecDeque::new()) }
    }

    fn waiters(&self) -> MutexGuard<'_, VecDeque<Arc<WaiterCell>>> {
        self.waiters.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Enter if the monitor is free or this thread's.
    pub fn try_enter(&self) -> bool {
        self.try_enter_as(current_thread())
    }

    #[inline]
    pub(crate) fn try_enter_as(&self, me: u32) -> bool {
        self.lock.try_enter(me)
    }

    pub(crate) fn is_owned_by(&self, thread: u32) -> bool {
        self.lock.is_owned_by(thread)
    }

    /// May block, so the caller's roots must be published.
    pub(crate) fn enter(&self) {
        if !self.try_enter() {
            self.lock.block_until_owned(current_thread(), 1);
        }
    }

    /// Re-enter after `Object.wait` with the saved count, blocking as [`Self::enter`].
    pub(crate) fn reacquire(&self, saved: usize) {
        self.lock.block_until_owned(current_thread(), saved.max(1) as u32);
    }

    pub fn try_reacquire(&self, saved: usize) -> bool {
        self.lock.try_take_turn(current_thread(), saved.max(1) as u32)
    }

    /// For a thread that owns the monitor by construction.
    pub fn release(&self) {
        self.exit_checked();
    }

    /// Leave once. False if this thread does not own the monitor.
    pub fn exit_checked(&self) -> bool {
        self.exit_as(current_thread())
    }

    #[inline]
    pub(crate) fn exit_as(&self, me: u32) -> bool {
        self.lock.leave(me)
    }

    /// Start `Object.wait`: join the waiters and leave the monitor entirely. Returns the
    /// count to come back with, or `None` if this thread does not own the monitor.
    pub fn wait_begin(&self, record: Option<Arc<ThreadRecord>>) -> Option<(usize, Arc<WaiterCell>)> {
        let me = current_thread();
        if !self.lock.is_owned_by(me) {
            return None;
        }
        let count = self.lock.count();
        let cell = Arc::new(WaiterCell {
            woken: AtomicBool::new(false),
            tid: me,
            thread: this_thread(),
            record,
            count,
        });
        self.waiters().push_back(Arc::clone(&cell));
        self.lock.leave_entirely(me);
        Some((count as usize, cell))
    }

    /// End `Object.wait`: stop waiting, and tell whether a notification selected this
    /// waiter. If one did, this thread must act on it, as no other will.
    pub fn wait_end(&self, cell: &Arc<WaiterCell>) -> bool {
        let mut waiters = self.waiters();
        waiters.retain(|queued| !Arc::ptr_eq(queued, cell));
        cell.is_woken()
    }

    /// False if this thread does not own the monitor.
    pub fn notify_one(&self) -> bool {
        self.notify(1)
    }

    /// False if this thread does not own the monitor.
    pub fn notify_all(&self) -> bool {
        self.notify(usize::MAX)
    }

    /// The waiters are woken when the notifier leaves: any earlier they would find the
    /// monitor taken and block again.
    fn notify(&self, most: usize) -> bool {
        if !self.lock.is_owned_by(current_thread()) {
            return false;
        }
        let mut waiters = self.waiters();
        let selected = most.min(waiters.len());
        for cell in waiters.drain(..selected) {
            // Under the waiters' mutex, for `wait_end` to see either both or neither.
            cell.woken.store(true, Ordering::Release);
            if let Some(r) = &cell.record {
                r.set_state(ThreadState::Blocked);
            }
            self.lock.queue(cell.tid, cell.thread.clone(), cell.count);
        }
        true
    }
}

/// Leaves an entered monitor when dropped.
pub struct MonitorGuard {
    mon: Arc<Monitor>,
    owner: u32,
}

impl MonitorGuard {
    /// `owner` must have entered it.
    pub(crate) fn new(mon: Arc<Monitor>, owner: u32) -> MonitorGuard {
        MonitorGuard { mon, owner }
    }
}

impl Drop for MonitorGuard {
    #[inline]
    fn drop(&mut self) {
        self.mon.exit_as(self.owner);
    }
}

impl core::fmt::Debug for MonitorGuard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MonitorGuard").finish_non_exhaustive()
    }
}

const CACHED: usize = 64;

/// One thread's recently used monitors, in front of the shared table.
pub(crate) struct MonitorCache {
    /// [`Machine::monitor_epoch`](crate::Machine) the entries were made under.
    epoch: u64,
    slots: crate::lookup::Slots<(u32, Arc<Monitor>)>,
}

impl MonitorCache {
    pub(crate) fn new() -> MonitorCache {
        MonitorCache { epoch: 0, slots: std::iter::repeat_with(|| None).take(CACHED).collect() }
    }

    fn slot(&mut self, epoch: u64, key: u32) -> &mut Option<(u32, Arc<Monitor>)> {
        if epoch != self.epoch {
            self.epoch = epoch;
            self.slots.fill_with(|| None);
        }
        &mut self.slots[key as usize % CACHED]
    }

    /// `key` is the object's handle bits. `None` if not used since `epoch` began.
    #[inline]
    pub(crate) fn get(&mut self, epoch: u64, key: u32) -> Option<&Arc<Monitor>> {
        self.slot(epoch, key).as_ref().filter(|(k, _)| *k == key).map(|(_, m)| m)
    }

    /// Asks `find` for a monitor not used lately.
    #[inline]
    pub(crate) fn get_or(&mut self, epoch: u64, key: u32, find: impl FnOnce() -> Arc<Monitor>) -> &Arc<Monitor> {
        let slot = self.slot(epoch, key);
        if slot.as_ref().is_none_or(|(k, _)| *k != key) {
            *slot = Some((key, find()));
        }
        &slot.as_ref().expect("just filled").1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_epoch_empties_the_cache() {
        let (mut cache, m) = (MonitorCache::new(), Arc::new(Monitor::new()));
        cache.get_or(0, 5, || Arc::clone(&m));
        assert!(cache.get(0, 5).is_some_and(|hit| Arc::ptr_eq(hit, &m)));
        assert!(cache.get(0, 5 + CACHED as u32).is_none());
        assert!(cache.get(1, 5).is_none());
    }

    /// One thread re-enters as fast as it can; the blocked ones still get in.
    #[test]
    fn blocked_threads_get_in_past_a_busy_owner() {
        let m = Arc::new(Monitor::new());
        let done = Arc::new(AtomicBool::new(false));
        let busy = {
            let (m, done) = (Arc::clone(&m), Arc::clone(&done));
            std::thread::spawn(move || {
                while !done.load(Ordering::Relaxed) {
                    m.enter();
                    std::hint::black_box((0..1000).sum::<u32>());
                    m.release();
                }
            })
        };
        let (tx, rx) = std::sync::mpsc::channel();
        for _ in 0..2 {
            let (m, tx) = (Arc::clone(&m), tx.clone());
            std::thread::spawn(move || {
                for _ in 0..200 {
                    m.enter();
                    assert!(m.try_enter());
                    m.release();
                    m.release();
                }
                tx.send(()).unwrap();
            });
        }
        let results = [(); 2].map(|()| rx.recv_timeout(std::time::Duration::from_secs(20)));
        done.store(true, Ordering::Relaxed);
        busy.join().unwrap();
        assert_eq!(results, [Ok(()); 2]);
        assert!(m.lock.is_idle());
    }

    #[test]
    fn a_notified_thread_is_blocked_until_the_notifier_leaves() {
        let record = crate::thread::ThreadTable::new().register(false, "g");
        let m = Monitor::new();
        assert!(m.try_enter());
        let (saved, cell) = m.wait_begin(Some(Arc::clone(&record))).unwrap();
        record.set_state(ThreadState::Waiting);
        assert!(m.try_enter() && m.notify_one());
        assert_eq!(record.state(), ThreadState::Blocked);
        assert!(m.wait_end(&cell));
        assert!(m.exit_checked());
        m.reacquire(saved);
        assert!(m.exit_checked() && m.lock.is_idle());
    }

    #[test]
    fn enter_exit_reentrancy() {
        let m = Monitor::new();
        assert!(m.try_enter());
        assert!(m.try_enter());
        assert!(m.exit_checked());
        assert!(m.exit_checked());
        assert!(m.try_enter());
        assert!(m.exit_checked());
        assert!(!m.exit_checked());
    }

    #[test]
    fn wait_begin_releases_and_saves_count() {
        let m = Monitor::new();
        assert!(m.try_enter());
        assert!(m.try_enter());
        let (saved, cell) = m.wait_begin(None).expect("owned");
        assert_eq!(saved, 2);
        assert!(!cell.is_woken());
        assert!(m.try_enter());
        assert!(m.exit_checked());
        assert!(m.try_reacquire(saved));
        assert!(m.exit_checked());
        assert!(m.exit_checked());
        assert!(!m.exit_checked());
    }

    #[test]
    fn notify_fifo_and_notify_all() {
        let m = Monitor::new();
        assert!(m.try_enter());
        let (_s1, c1) = m.wait_begin(None).expect("owned");
        assert!(m.try_reacquire(1));
        let (_s2, c2) = m.wait_begin(None).expect("owned");
        assert!(m.try_reacquire(1));
        assert!(m.notify_one());
        assert!(c1.is_woken());
        assert!(!c2.is_woken());
        assert!(m.notify_all());
        assert!(c2.is_woken());
    }

    #[test]
    fn wait_end_removes_a_timed_out_cell_before_notify() {
        let m = Monitor::new();
        assert!(m.try_enter());
        let (saved, stale) = m.wait_begin(None).expect("owned");
        assert!(m.try_reacquire(saved));
        assert!(m.exit_checked());
        assert!(m.try_enter());
        let (_saved_live, live) = m.wait_begin(None).expect("owned");
        assert!(!m.wait_end(&stale));
        assert!(m.try_enter());
        assert!(m.notify_one());
        assert!(!stale.is_woken());
        assert!(live.is_woken());
    }

    #[test]
    fn notify_all_drains_selected_cells() {
        let m = Monitor::new();
        assert!(m.try_enter());
        let (saved1, c1) = m.wait_begin(None).expect("owned");
        assert!(m.try_reacquire(saved1));
        let (saved2, c2) = m.wait_begin(None).expect("owned");
        assert!(m.try_reacquire(saved2));
        assert!(m.notify_all());
        assert!(c1.is_woken());
        assert!(c2.is_woken());
        assert!(m.waiters().is_empty());
        assert!(m.wait_end(&c1));
        assert!(m.wait_end(&c2));
    }

    #[test]
    fn unowned_operations_are_imse() {
        let m = Monitor::new();
        assert!(!m.exit_checked());
        assert!(m.wait_begin(None).is_none());
        assert!(!m.notify_one());
        assert!(!m.notify_all());
    }
}