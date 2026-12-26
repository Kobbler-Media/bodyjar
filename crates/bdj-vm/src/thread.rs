//! The threads of a session: a record for each Java thread, their table, and the gate that stops
//! them all for a collection. Each Java thread runs on a host thread of its own.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use crate::id_map::IdMap;
use crate::mem::owner::tid;
use crate::mem::JRef;

/// Never reused within a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ThreadId(pub u64);

impl ThreadId {
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ThreadState {
    New = 0,
    Runnable = 1,
    Blocked = 2,
    Waiting = 3,
    TimedWaiting = 4,
    Terminated = 5,
}

impl ThreadState {
    pub fn name(self) -> &'static str {
        match self {
            ThreadState::New => "NEW",
            ThreadState::Runnable => "RUNNABLE",
            ThreadState::Blocked => "BLOCKED",
            ThreadState::Waiting => "WAITING",
            ThreadState::TimedWaiting => "TIMED_WAITING",
            ThreadState::Terminated => "TERMINATED",
        }
    }

    fn from_u8(v: u8) -> ThreadState {
        match v {
            0 => ThreadState::New,
            1 => ThreadState::Runnable,
            2 => ThreadState::Blocked,
            3 => ThreadState::Waiting,
            4 => ThreadState::TimedWaiting,
            _ => ThreadState::Terminated,
        }
    }
}

#[derive(Debug)]
pub struct ThreadRecord {
    id: ThreadId,
    name: Mutex<String>,
    daemon: AtomicBool,
    interrupted: AtomicBool,
    /// The host thread to unpark on an interrupt, while it is in `interruptible`.
    sleeper: Mutex<Option<std::thread::Thread>>,
    state: AtomicU8,
    /// The name of its `ThreadGroup`.
    group: Mutex<String>,
    /// Thread name, exception class and message of what escaped `run()`.
    uncaught: Mutex<Option<(String, String, String)>>,
    terminated: AtomicBool,
    /// The Java `Thread`, or `None` as long as nobody has asked for the one of a thread Rust code
    /// made. A root while the record is live.
    object: Mutex<Option<JRef>>,
}

impl ThreadRecord {
    fn new(id: ThreadId, name: String, daemon: bool, group: String) -> ThreadRecord {
        ThreadRecord {
            id,
            name: Mutex::new(name),
            daemon: AtomicBool::new(daemon),
            interrupted: AtomicBool::new(false),
            sleeper: Mutex::new(None),
            state: AtomicU8::new(ThreadState::New as u8),
            group: Mutex::new(group),
            uncaught: Mutex::new(None),
            terminated: AtomicBool::new(false),
            object: Mutex::new(None),
        }
    }

    pub fn id(&self) -> ThreadId {
        self.id
    }

    pub fn name(&self) -> String {
        self.name.lock().expect("thread name lock").clone()
    }

    pub fn set_name(&self, name: &str) {
        *self.name.lock().expect("thread name lock") = name.to_string();
    }

    pub fn is_daemon(&self) -> bool {
        self.daemon.load(Ordering::Relaxed)
    }

    /// Unchecked: the `setDaemon` native refuses it once the thread has started.
    pub fn set_daemon(&self, daemon: bool) {
        self.daemon.store(daemon, Ordering::Relaxed);
    }

    pub fn is_interrupted(&self) -> bool {
        self.interrupted.load(Ordering::Acquire)
    }

    /// Sets the flag and wakes the thread if it sleeps or is in `Object.wait`. `Machine::interrupt`
    /// also wakes one that joins.
    pub fn interrupt(&self) {
        self.interrupted.store(true, Ordering::Release);
        if let Some(sleeper) = &*self.sleeper.lock().unwrap_or_else(|e| e.into_inner()) {
            sleeper.unpark();
        }
    }

    /// Sleeps on the calling host thread, which must be this record's. True, with the flag
    /// cleared, if an interrupt ended it.
    pub fn sleep(&self, time: Duration) -> bool {
        // No deadline if it lies past the end of the clock.
        let deadline = std::time::Instant::now().checked_add(time);
        self.interruptible(|| loop {
            if self.test_and_clear_interrupted() {
                break true;
            }
            if !park_until(deadline) {
                break false;
            }
        })
    }

    /// Run `parking`, during which an interrupt unparks the calling host thread.
    pub(crate) fn interruptible<T>(&self, parking: impl FnOnce() -> T) -> T {
        let sleeper = |thread| *self.sleeper.lock().unwrap_or_else(|e| e.into_inner()) = thread;
        sleeper(Some(std::thread::current()));
        let result = parking();
        sleeper(None);
        result
    }

    pub fn test_and_clear_interrupted(&self) -> bool {
        self.interrupted.swap(false, Ordering::AcqRel)
    }

    pub fn clear_interrupted(&self) {
        self.interrupted.store(false, Ordering::Release);
    }

    pub fn state(&self) -> ThreadState {
        ThreadState::from_u8(self.state.load(Ordering::Acquire))
    }

    /// No effect once terminated.
    pub fn set_state(&self, state: ThreadState) {
        if !self.terminated.load(Ordering::Acquire) {
            self.state.store(state as u8, Ordering::Release);
        }
    }

    /// Moves `New` to `Runnable`. False if the thread was started before.
    pub fn try_start(&self) -> bool {
        self.state
            .compare_exchange(
                ThreadState::New as u8,
                ThreadState::Runnable as u8,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }

    pub fn set_object(&self, obj: JRef) {
        *self.object.lock().expect("thread object lock") = Some(obj);
    }

    pub fn object(&self) -> Option<JRef> {
        *self.object.lock().expect("thread object lock")
    }

    pub fn group(&self) -> String {
        self.group.lock().expect("thread group lock").clone()
    }

    pub fn record_uncaught(&self, exception: &str, message: &str) {
        *self.uncaught.lock().expect("uncaught lock") =
            Some((self.name(), exception.to_string(), message.to_string()));
    }

    pub fn uncaught(&self) -> Option<(String, String, String)> {
        self.uncaught.lock().expect("uncaught lock").clone()
    }

    pub fn is_terminated(&self) -> bool {
        self.terminated.load(Ordering::Acquire)
    }

    /// Follow it with [`ThreadTable::notify_terminated`] to wake the joiners.
    pub fn mark_terminated(&self) {
        self.terminated.store(true, Ordering::Release);
        self.state.store(ThreadState::Terminated as u8, Ordering::Release);
    }
}

/// Runs on the thread whose `run()` threw, with that thread's machine, while it is still in the
/// session.
pub type UncaughtHandler =
    std::sync::Arc<dyn Fn(&ThreadRecord, &mut crate::interp::Machine) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinOutcome {
    Terminated,
    TimedOut,
    Interrupted,
}

pub struct ThreadTable {
    next_id: AtomicU64,
    threads: Mutex<IdMap<ThreadId, std::sync::Arc<ThreadRecord>>>,
    /// By the `tid` of the host thread.
    attached: Mutex<IdMap<u64, ThreadId>>,
    /// Waited on and notified under the `threads` lock, so that no wakeup is lost.
    join_cv: Condvar,
    default_uncaught: Mutex<Option<UncaughtHandler>>,
    /// Host threads in `Object.wait`.
    waiting: Mutex<Vec<std::thread::Thread>>,
}

impl Default for ThreadTable {
    fn default() -> ThreadTable {
        ThreadTable::new()
    }
}

impl std::fmt::Debug for ThreadTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let threads = self.threads.lock().expect("thread table lock");
        f.debug_struct("ThreadTable")
            .field("next_id", &self.next_id.load(Ordering::Relaxed))
            .field("threads", &threads.len())
            .field(
                "default_uncaught",
                &self
                    .default_uncaught
                    .lock()
                    .expect("uncaught slot")
                    .is_some(),
            )
            .finish()
    }
}

impl ThreadTable {
    pub fn new() -> ThreadTable {
        ThreadTable {
            next_id: AtomicU64::new(1),
            threads: Mutex::default(),
            attached: Mutex::default(),
            join_cv: Condvar::new(),
            default_uncaught: Mutex::new(None),
            waiting: Mutex::default(),
        }
    }

    pub fn register(&self, daemon: bool, group: impl Into<String>) -> std::sync::Arc<ThreadRecord> {
        let id = ThreadId(self.next_id.fetch_add(1, Ordering::Relaxed));
        let rec = std::sync::Arc::new(ThreadRecord::new(
            id,
            format!("thread-{}", id.0),
            daemon,
            group.into(),
        ));
        self.threads
            .lock()
            .expect("thread table lock")
            .insert(id, std::sync::Arc::clone(&rec));
        rec
    }

    /// `None` if it was never registered or has been retired.
    pub fn get(&self, id: ThreadId) -> Option<std::sync::Arc<ThreadRecord>> {
        self.threads.lock().expect("thread table lock").get(&id).cloned()
    }

    pub fn records(&self) -> Vec<std::sync::Arc<ThreadRecord>> {
        self.threads.lock().expect("thread table lock").values().cloned().collect()
    }

    /// The record of the calling host thread, if it is attached.
    pub fn current(&self) -> Option<std::sync::Arc<ThreadRecord>> {
        let host = tid();
        let id = self
            .attached
            .lock()
            .expect("attach lock")
            .get(&host)
            .copied()?;
        self.get(id)
    }

    /// Gives the calling host thread a record, or finds the one it has. Its roots and its
    /// membership in the session are up to `Machine::attach_current_thread`.
    pub fn attach(&self, group: impl Into<String>) -> ThreadId {
        let host = tid();
        let mut attached = self.attached.lock().expect("attach lock");
        if let Some(&id) = attached.get(&host) {
            return id;
        }
        let rec = self.register(false, group);
        attached.insert(host, rec.id());
        drop(attached);
        rec.set_state(ThreadState::Runnable);
        rec.id()
    }

    /// The record stays in the table.
    pub fn detach(&self) {
        let host = tid();
        self.attached
            .lock()
            .expect("attach lock")
            .remove(&host);
    }

    /// Binds the calling host thread to a record made before it was spawned.
    pub fn attach_id(&self, id: ThreadId) {
        let host = tid();
        self.attached
            .lock()
            .expect("attach lock")
            .insert(host, id);
    }

    /// Blocks the calling host thread until `id` terminates. An unknown id counts as terminated.
    pub fn join(&self, id: ThreadId) -> JoinOutcome {
        self.join_deadline(id, None)
    }

    /// [`Self::join`] for at most `timeout`; `None` waits forever.
    pub fn join_deadline(&self, id: ThreadId, timeout: Option<Duration>) -> JoinOutcome {
        self.join_as(None, id, timeout)
    }

    /// [`Self::join_deadline`] that an interrupt of `joiner` ends, clearing its flag.
    pub fn join_as(
        &self,
        joiner: Option<&ThreadRecord>,
        id: ThreadId,
        timeout: Option<Duration>,
    ) -> JoinOutcome {
        let rec = match self.get(id) {
            Some(r) => r,
            None => return JoinOutcome::Terminated,
        };
        // Only a shortcut: the check that counts is the one under the lock.
        if rec.is_terminated() {
            return JoinOutcome::Terminated;
        }
        let deadline = timeout.and_then(|d| std::time::Instant::now().checked_add(d));
        let mut table = self.threads.lock().expect("thread table lock");
        loop {
            // A record leaves the table only after it terminated, so a missing one is done too.
            if table.get(&id).is_none_or(|r| r.is_terminated()) {
                return JoinOutcome::Terminated;
            }
            if joiner.is_some_and(ThreadRecord::test_and_clear_interrupted) {
                return JoinOutcome::Interrupted;
            }
            match deadline {
                None => {
                    table = self.join_cv.wait(table).expect("join condvar");
                }
                Some(dl) => {
                    let now = std::time::Instant::now();
                    if now >= dl {
                        return JoinOutcome::TimedOut;
                    }
                    let (g, _timeout_res) = self
                        .join_cv
                        .wait_timeout(table, dl - now)
                        .expect("join condvar timeout");
                    table = g;
                }
            }
        }
    }

    /// Wakes every joiner. Call it after [`ThreadRecord::mark_terminated`]. The table lock keeps a
    /// joiner from missing it between its check and its wait.
    pub fn notify_terminated(&self) {
        let _table = self.threads.lock().expect("thread table lock");
        self.join_cv.notify_all();
    }

    pub fn set_default_uncaught_handler(&self, handler: UncaughtHandler) {
        *self.default_uncaught.lock().expect("uncaught slot") = Some(handler);
    }

    pub fn default_uncaught_handler(&self) -> Option<UncaughtHandler> {
        self.default_uncaught.lock().expect("uncaught slot").clone()
    }

    pub fn dispatch_uncaught(&self, rec: &ThreadRecord, machine: &mut crate::interp::Machine) {
        if let Some(h) = self.default_uncaught_handler() {
            h(rec, machine);
        }
    }

    pub fn accounting(&self) -> ThreadAccounting {
        let threads = self.threads.lock().expect("thread table lock");
        let mut live = 0usize;
        let mut daemons = 0usize;
        for r in threads.values() {
            if !r.is_terminated() {
                live += 1;
                if r.is_daemon() {
                    daemons += 1;
                }
            }
        }
        ThreadAccounting {
            live,
            daemons,
            non_daemons: live - daemons,
        }
    }

    /// In id order.
    pub fn live_records(&self) -> Vec<std::sync::Arc<ThreadRecord>> {
        let threads = self.threads.lock().expect("thread table lock");
        let mut v: Vec<_> = threads.values().filter(|r| !r.is_terminated()).cloned().collect();
        v.sort_by_key(|r| r.id());
        v
    }

    /// The Java `Thread` of every live record, as roots. A terminated thread does not keep its
    /// object alive.
    pub fn root_objects(&self) -> Vec<JRef> {
        let threads = self.threads.lock().expect("thread table lock");
        threads
            .values()
            .filter(|r| !r.is_terminated())
            .filter_map(|r| r.object())
            .collect()
    }

    /// Run `parking`, during which [`Self::unpark_waiting`] reaches the calling host thread.
    pub(crate) fn while_waiting<T>(&self, parking: impl FnOnce() -> T) -> T {
        let waiting = || self.waiting.lock().unwrap_or_else(|e| e.into_inner());
        let me = std::thread::current();
        waiting().push(me.clone());
        let result = parking();
        let mut waiting = waiting();
        if let Some(i) = waiting.iter().position(|t| t.id() == me.id()) {
            waiting.swap_remove(i);
        }
        result
    }

    /// Have every thread in `Object.wait` check its state again.
    pub(crate) fn unpark_waiting(&self) {
        self.waiting.lock().unwrap_or_else(|e| e.into_inner()).iter().for_each(std::thread::Thread::unpark);
    }

    /// Drops every terminated record, even one whose `Thread` object is still in use.
    pub fn reap_terminated(&self) -> usize {
        let mut threads = self.threads.lock().expect("thread table lock");
        let before = threads.len();
        threads.retain(|_, r| !r.is_terminated());
        before - threads.len()
    }

    /// Every terminated record and its Java `Thread`. Those whose object is dead are to be dropped
    /// with [`Self::retire`]. Finding out takes the heap lock, which must not nest in the table
    /// lock.
    pub fn reap_candidates(&self) -> Vec<(ThreadId, Option<JRef>)> {
        let threads = self.threads.lock().expect("thread table lock");
        threads
            .values()
            .filter(|r| r.is_terminated())
            .map(|r| (r.id(), r.object()))
            .collect()
    }

    /// Ids not in the table are ignored.
    pub fn retire(&self, ids: &[ThreadId]) -> usize {
        if ids.is_empty() {
            return 0;
        }
        let mut threads = self.threads.lock().expect("thread table lock");
        let before = threads.len();
        threads.retain(|id, _| !ids.contains(id));
        before - threads.len()
    }

    /// Live and terminated records.
    pub fn registered(&self) -> usize {
        self.threads.lock().expect("thread table lock").len()
    }

    pub fn attached_count(&self) -> usize {
        self.attached.lock().expect("attach lock").len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThreadAccounting {
    pub live: usize,
    pub daemons: usize,
    pub non_daemons: usize,
}

/// The gate that stops every thread of the session for a collection. It knows nothing of roots: a
/// thread publishes its own before it parks or blocks. No thread may hold the machine's shared lock
/// here, as the collector needs it to find the roots.
#[derive(Debug)]
pub struct StwGate {
    flag: AtomicBool,
    parked: AtomicUsize,
    /// Members of the session, the initiator of a collection included.
    present: AtomicUsize,
    /// Members in a host call, their roots published.
    blocked: AtomicUsize,
    cv: Condvar,
    lock: Mutex<()>,
}

impl Default for StwGate {
    fn default() -> StwGate {
        StwGate::new()
    }
}

impl StwGate {
    pub fn new() -> StwGate {
        StwGate {
            flag: AtomicBool::new(false),
            parked: AtomicUsize::new(0),
            present: AtomicUsize::new(0),
            blocked: AtomicUsize::new(0),
            cv: Condvar::new(),
            lock: Mutex::new(()),
        }
    }

    pub fn requested(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }

    pub fn parked_count(&self) -> usize {
        self.parked.load(Ordering::Acquire)
    }

    pub fn present_count(&self) -> usize {
        self.present.load(Ordering::Acquire)
    }

    pub fn blocked_count(&self) -> usize {
        self.blocked.load(Ordering::Acquire)
    }

    /// Adds the calling host thread to those a collection waits for. Do so before its first
    /// safepoint.
    pub fn join_session(&self) {
        self.present.fetch_add(1, Ordering::AcqRel);
    }

    /// A collection under way stops waiting for this thread.
    pub fn leave_session(&self) {
        self.present.fetch_sub(1, Ordering::AcqRel);
        self.member_stopped();
    }

    /// Wake the initiator of a round to count again. Waking is a system call even with
    /// nobody asleep, and there is nobody without a round: the initiator announces it
    /// before it takes the lock to count.
    fn member_stopped(&self) {
        let _guard = self.lock.lock().expect("stw lock");
        if self.requested() {
            self.cv.notify_all();
        }
    }

    /// Enter a host call that may block. Collections do not wait for this thread until the guard is
    /// dropped, so its roots must be published first.
    pub fn begin_block(&self) -> StwBlockGuard<'_> {
        self.blocked.fetch_add(1, Ordering::AcqRel);
        self.member_stopped();
        StwBlockGuard {
            gate: self,
            done: true,
            // A blocked thread must not own the heap. A nested block finds no hold and carries
            // `None`.
            suspended: crate::mem::mem_hold_suspend(),
        }
    }

    /// True if this call set the flag. Only then is the caller the initiator and may collect.
    pub fn request(&self) -> bool {
        !self.flag.swap(true, Ordering::AcqRel)
    }

    /// Blocks while a collection is requested; true if it did. The caller has published its roots.
    pub fn poll(&self) -> bool {
        if !self.requested() {
            return false;
        }
        self.park();
        true
    }

    fn park(&self) {
        // The others need the heap to publish their roots and park.
        let suspended = crate::mem::mem_hold_suspend();
        let mut guard = self.lock.lock().expect("stw lock");
        self.parked.fetch_add(1, Ordering::AcqRel);
        // Not `notify_one`: that could wake another parked thread instead of the initiator.
        self.cv.notify_all();
        while self.flag.load(Ordering::Acquire) {
            guard = self.cv.wait(guard).expect("stw condvar");
        }
        self.parked.fetch_sub(1, Ordering::AcqRel);
        // Not held across the resume: `begin_block` takes it while owning the heap.
        drop(guard);
        crate::mem::mem_hold_resume(suspended);
    }

    /// The initiator, itself a member, waits until every other member has parked, blocked or left.
    /// It has its heap hold back on return, so no member can run until the round ends.
    pub fn wait_for_parked(&self) {
        loop {
            // The others need the heap to publish their roots and park.
            let suspended = crate::mem::mem_hold_suspend();
            let mut guard = self.lock.lock().expect("stw lock");
            while !self.all_stopped() {
                guard = self.cv.wait(guard).expect("stw condvar");
            }
            // Not held across the resume: `begin_block` takes it while owning the heap.
            drop(guard);
            crate::mem::mem_hold_resume(suspended);
            // A blocked member may have come back and run before this thread got the
            // heap; its published roots are out of date then.
            if self.all_stopped() {
                return;
            }
        }
    }

    /// Re-read every time: members come, go, block and return while a round forms.
    fn all_stopped(&self) -> bool {
        self.parked.load(Ordering::Acquire) + self.blocked.load(Ordering::Acquire)
            >= self.present.load(Ordering::Acquire).saturating_sub(1)
    }

    /// Call it after the collection. The flag changes under the lock, or a thread about to wait
    /// would miss the wakeup.
    pub fn release(&self) {
        let _guard = self.lock.lock().expect("stw lock");
        self.flag.store(false, Ordering::Release);
        self.cv.notify_all();
    }
}

/// Park, at most until `deadline`. False if that has passed.
pub(crate) fn park_until(deadline: Option<std::time::Instant>) -> bool {
    match deadline.map(|d| d.saturating_duration_since(std::time::Instant::now())) {
        Some(Duration::ZERO) => return false,
        Some(left) => std::thread::park_timeout(left),
        None => std::thread::park(),
    }
    true
}

/// A blocked member of the session. Dropping it ends the block.
pub struct StwBlockGuard<'a> {
    gate: &'a StwGate,
    done: bool,
    /// The hold on the heap to take back afterwards.
    suspended: Option<crate::mem::HoldState>,
}

impl<'a> StwBlockGuard<'a> {
    /// The same as dropping it.
    pub fn end(mut self) {
        if self.done {
            self.done = false;
            self.gate.blocked.fetch_sub(1, Ordering::AcqRel);
        }
    }
}

impl<'a> Drop for StwBlockGuard<'a> {
    fn drop(&mut self) {
        if self.done {
            self.done = false;
            self.gate.blocked.fetch_sub(1, Ordering::AcqRel);
        }
        crate::mem::mem_hold_resume(self.suspended.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn register_mints_ids_and_defaults() {
        let t = ThreadTable::new();
        let a = t.register(false, "main");
        let b = t.register(true, "bg");
        assert_ne!(a.id(), b.id());
        assert_eq!(a.name(), format!("thread-{}", a.id().as_u64()));
        assert!(!a.is_daemon());
        assert!(b.is_daemon());
        assert_eq!(a.group(), "main");
        assert_eq!(a.state(), ThreadState::New);
        assert_eq!(t.get(a.id()).unwrap().id(), a.id());
        assert!(t.get(ThreadId(u64::MAX)).is_none());
    }

    #[test]
    fn group_accounting_splits_daemons() {
        let t = ThreadTable::new();
        let a = t.register(false, "g");
        t.register(true, "g");
        t.register(true, "g");
        assert_eq!(
            t.accounting(),
            ThreadAccounting {
                live: 3,
                daemons: 2,
                non_daemons: 1
            }
        );
        a.set_state(ThreadState::Terminated);
        a.mark_terminated();
        t.notify_terminated();
        assert_eq!(t.accounting().live, 2);
        assert_eq!(t.reap_terminated(), 1);
        assert_eq!(t.live_records().len(), 2);
    }

    #[test]
    fn reap_candidates_and_retire_the_sweep_shape() {
        let t = ThreadTable::new();
        let live = t.register(false, "g");
        let dead = t.register(false, "g");
        let host_only = t.register(true, "system");
        assert_eq!(t.registered(), 3);
        assert_eq!(t.attached_count(), 0);

        live.set_state(ThreadState::Runnable);
        dead.mark_terminated();
        host_only.mark_terminated();

        let mut candidates = t.reap_candidates();
        candidates.sort_by_key(|(id, _)| id.as_u64());
        assert_eq!(candidates.len(), 2, "only the terminated records");
        assert_eq!(candidates[0].0, dead.id());
        assert_eq!(candidates[0].1, None, "no Java object wired");
        assert_eq!(candidates[1].0, host_only.id());

        let ids: Vec<ThreadId> = candidates.iter().map(|(id, _)| *id).collect();
        assert_eq!(t.retire(&ids), 2);
        assert_eq!(t.registered(), 1);
        assert!(t.get(live.id()).is_some());
        assert!(t.get(dead.id()).is_none());
        assert_eq!(t.retire(&[]), 0);
        assert_eq!(t.retire(&[dead.id()]), 0);
    }

    #[test]
    fn join_over_a_reaped_record_resolves_terminated() {
        let t = Arc::new(ThreadTable::new());
        let target = t.register(false, "g");
        let tid = target.id();
        target.mark_terminated();
        t.notify_terminated();
        let ids: Vec<ThreadId> = t.reap_candidates().into_iter().map(|(id, _)| id).collect();
        assert_eq!(t.retire(&ids), 1);
        assert!(t.get(tid).is_none());
        assert_eq!(t.join(tid), JoinOutcome::Terminated);
        assert_eq!(
            t.join_deadline(tid, Some(Duration::from_millis(30))),
            JoinOutcome::Terminated
        );
    }

    #[test]
    fn root_objects_skips_terminated_records() {
        let t = ThreadTable::new();
        let live = t.register(false, "g");
        let dead = t.register(false, "g");
        live.set_object(JRef(0x1234));
        dead.set_object(JRef(0x5678));
        let mut roots = t.root_objects();
        roots.sort_by_key(|r| r.0);
        assert_eq!(roots.len(), 2, "both records live, both objects rooted");
        dead.mark_terminated();
        let roots = t.root_objects();
        assert_eq!(roots.len(), 1, "the terminated record stops rooting");
        assert_eq!(roots[0], JRef(0x1234), "the live record's object");
    }

    #[test]
    fn interrupt_set_read_and_clear_semantics() {
        let t = ThreadTable::new();
        let r = t.register(false, "g");
        assert!(!r.is_interrupted());
        r.interrupt();
        assert!(r.is_interrupted());
        assert!(r.is_interrupted());
        assert!(r.test_and_clear_interrupted());
        assert!(!r.is_interrupted());
        assert!(!r.test_and_clear_interrupted());
        r.interrupt();
        r.clear_interrupted();
        assert!(!r.is_interrupted());
    }

    #[test]
    fn name_and_state_and_uncaught_record() {
        let t = ThreadTable::new();
        let r = t.register(false, "g");
        r.set_name("BDJActionQueue");
        assert_eq!(r.name(), "BDJActionQueue");
        r.set_state(ThreadState::Runnable);
        assert_eq!(r.state(), ThreadState::Runnable);
        assert_eq!(r.state().name(), "RUNNABLE");
        assert!(r.uncaught().is_none());
        r.record_uncaught("java/lang/IllegalStateException", "boom");
        let (name, exc, msg) = r.uncaught().unwrap();
        assert_eq!((name.as_str(), exc.as_str(), msg.as_str()), ("BDJActionQueue", "java/lang/IllegalStateException", "boom"));
        r.mark_terminated();
        r.set_state(ThreadState::Runnable);
        assert_eq!(r.state(), ThreadState::Terminated);
        assert!(r.is_terminated());
    }

    #[test]
    fn join_blocks_until_termination() {
        let t = Arc::new(ThreadTable::new());
        let target = t.register(false, "g");
        target.set_state(ThreadState::Runnable);
        let tid = target.id();

        let t2 = Arc::clone(&t);
        let runner = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            t2.get(tid).unwrap().mark_terminated();
            t2.notify_terminated();
        });

        assert_eq!(t.join(ThreadId(u64::MAX)), JoinOutcome::Terminated);

        let start = std::time::Instant::now();
        assert_eq!(t.join(tid), JoinOutcome::Terminated);
        assert!(start.elapsed() >= Duration::from_millis(40));
        runner.join().unwrap();
    }

    #[test]
    fn join_timeout_expires() {
        let t = ThreadTable::new();
        let target = t.register(false, "g");
        let start = std::time::Instant::now();
        assert_eq!(
            t.join_deadline(target.id(), Some(Duration::from_millis(30))),
            JoinOutcome::TimedOut
        );
        assert!(start.elapsed() >= Duration::from_millis(25));
        target.mark_terminated();
        assert_eq!(
            t.join_deadline(target.id(), Some(Duration::from_millis(30))),
            JoinOutcome::Terminated
        );
    }

    #[test]
    fn join_of_terminated_and_notified_target_is_terminated() {
        let t = ThreadTable::new();
        let target = t.register(false, "g");
        target.mark_terminated();
        t.notify_terminated();
        assert_eq!(t.join(target.id()), JoinOutcome::Terminated);
        assert_eq!(
            t.join_deadline(target.id(), Some(Duration::from_millis(30))),
            JoinOutcome::Terminated
        );
    }

    #[test]
    fn join_predicate_loop_absorbs_wakeups_without_termination() {
        // Notifications without a termination must not end the join.
        let t = Arc::new(ThreadTable::new());
        let target = t.register(false, "g");
        target.set_state(ThreadState::Runnable);
        let tid = target.id();
        let (tx, rx) = std::sync::mpsc::channel();
        let t2 = Arc::clone(&t);
        let joiner = std::thread::spawn(move || {
            tx.send(t2.join(tid)).expect("joiner outcome");
        });
        std::thread::sleep(Duration::from_millis(50));
        for _ in 0..3 {
            t.notify_terminated();
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err());
        target.mark_terminated();
        t.notify_terminated();
        let outcome = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("joiner stranded after real termination");
        assert_eq!(outcome, JoinOutcome::Terminated);
        joiner.join().unwrap();
    }

    #[test]
    fn join_no_timeout_never_strands_on_racing_termination() {
        // The gap between check and wait is too short to hit on purpose, so this tries many times.
        let rounds = 1000u64;
        for round in 0..rounds {
            let t = Arc::new(ThreadTable::new());
            let target = t.register(false, "g");
            target.set_state(ThreadState::Runnable);
            let tid = target.id();
            let (tx, rx) = std::sync::mpsc::channel();
            let t2 = Arc::clone(&t);
            let joiner = std::thread::spawn(move || {
                tx.send(t2.join(tid)).expect("joiner outcome");
            });
            // Skew the two sides so the notification hits different points of the joiner's path.
            if round % 3 == 0 {
                std::thread::sleep(Duration::from_micros(round));
            }
            target.mark_terminated();
            t.notify_terminated();
            let outcome = rx
                .recv_timeout(Duration::from_secs(5))
                .unwrap_or_else(|_| {
                    panic!("round {round}: no-timeout join stranded (lost wakeup)")
                });
            assert_eq!(outcome, JoinOutcome::Terminated, "round {round}");
            joiner.join().unwrap();
        }
    }

    #[test]
    fn attach_detach_maps_host_threads() {
        let t = ThreadTable::new();
        let id = t.attach("player");
        let id2 = t.attach("player");
        assert_eq!(id, id2);
        let cur = t.current().expect("attached current");
        assert_eq!(cur.id(), id);
        assert_eq!(cur.state(), ThreadState::Runnable);
        t.detach();
        assert!(t.current().is_none());
        assert!(t.get(id).is_some());
    }

    #[test]
    fn uncaught_handler_slot_dispatches() {
        let t = ThreadTable::new();
        let r = t.register(false, "g");
        r.record_uncaught("java/lang/RuntimeException", "x");
        let mut machine = crate::interp::Machine::new(Box::new(crate::MapClassLoader::new()));
        t.dispatch_uncaught(&r, &mut machine);
        let seen = Arc::new(AtomicUsize::new(0));
        let s = Arc::clone(&seen);
        t.set_default_uncaught_handler(Arc::new(move |rec: &ThreadRecord, _m| {
            if rec.uncaught().is_some() {
                s.fetch_add(1, Ordering::Relaxed);
            }
        }));
        t.dispatch_uncaught(&r, &mut machine);
        assert_eq!(seen.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn stw_parks_all_workers_then_releases() {
        const WORKERS: usize = 4;
        let gate = Arc::new(StwGate::new());
        let parks = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for _ in 0..WORKERS {
            let g = Arc::clone(&gate);
            let p = Arc::clone(&parks);
            handles.push(std::thread::spawn(move || {
                g.join_session();
                while !g.requested() {
                    std::hint::spin_loop();
                }
                if g.poll() {
                    p.fetch_add(1, Ordering::Relaxed);
                }
                assert!(!g.poll());
                g.leave_session();
            }));
        }
        gate.join_session();
        std::thread::sleep(Duration::from_millis(20));
        gate.request();
        gate.wait_for_parked();
        assert_eq!(gate.parked_count(), WORKERS);
        gate.release();
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(parks.load(Ordering::Relaxed), WORKERS);
        gate.leave_session();
    }

    #[test]
    fn stw_late_parker_held_until_release() {
        let gate = Arc::new(StwGate::new());
        gate.request();
        let g = Arc::clone(&gate);
        let h = std::thread::spawn(move || {
            g.poll();
            g.parked_count()
        });
        std::thread::sleep(Duration::from_millis(30));
        assert!(!h.is_finished());
        assert_eq!(gate.parked_count(), 1);
        gate.release();
        h.join().unwrap();
    }

    #[test]
    fn stw_wait_for_zero_parks_returns_immediately() {
        let gate = StwGate::new();
        gate.request();
        gate.wait_for_parked();
        gate.release();
        assert!(!gate.requested());
    }

    /// Each round is drained before the next: a worker still leaving the last one would merge the
    /// two. A lost wakeup fails the watchdog instead of hanging the suite.
    #[test]
    fn stw_release_never_loses_a_wakeup() {
        const ROUNDS: usize = 3_000;
        const WORKERS: usize = 2;
        let gate = Arc::new(StwGate::new());
        let polls = Arc::new(AtomicUsize::new(0));

        let mut workers = Vec::new();
        for _ in 0..WORKERS {
            let g = Arc::clone(&gate);
            let p = Arc::clone(&polls);
            workers.push(std::thread::spawn(move || {
                g.join_session();
                for _ in 0..ROUNDS {
                    while !g.requested() {
                        std::hint::spin_loop();
                    }
                    g.poll();
                    p.fetch_add(1, Ordering::Relaxed);
                }
                g.leave_session();
            }));
        }

        let (tx, rx) = std::sync::mpsc::channel();
        let g = Arc::clone(&gate);
        let p = Arc::clone(&polls);
        let protocol = std::thread::spawn(move || {
            g.join_session();
            while g.present_count() < WORKERS + 1 {
                std::thread::sleep(Duration::from_micros(100));
            }
            for round in 0..ROUNDS {
                assert!(g.request(), "round must be the initiator (F3)");
                g.wait_for_parked();
                g.release();
                while p.load(Ordering::Relaxed) < (round + 1) * WORKERS {
                    std::thread::sleep(Duration::from_micros(50));
                }
            }
            g.leave_session();
            let _ = tx.send(());
        });

        // A loaded host is slow, a lost wakeup makes no progress at all.
        let mut before = 0;
        while rx.recv_timeout(Duration::from_secs(20)).is_err() {
            let done = polls.load(Ordering::Relaxed);
            assert!(
                done > before,
                "STW protocol stalled: {done} of {} polls done",
                ROUNDS * WORKERS
            );
            before = done;
        }
        protocol.join().unwrap();
        for w in workers {
            w.join().unwrap();
        }
        assert_eq!(polls.load(Ordering::Relaxed), ROUNDS * WORKERS);
    }

    #[test]
    fn stw_round_completes_with_a_blocked_member() {
        let gate = Arc::new(StwGate::new());
        let (tx, rx) = std::sync::mpsc::channel();

        let blocker = {
            let g = Arc::clone(&gate);
            std::thread::spawn(move || {
                g.join_session();
                let guard = g.begin_block();
                std::thread::sleep(Duration::from_millis(80));
                drop(guard);
                g.leave_session();
                let _ = tx.send(());
            })
        };

        gate.join_session();
        while gate.blocked_count() < 1 {
            std::thread::sleep(Duration::from_micros(100));
        }
        assert!(gate.request());
        gate.wait_for_parked();
        assert_eq!(gate.parked_count(), 0);
        assert_eq!(gate.blocked_count(), 1);
        gate.release();

        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(()) => {}
            Err(_) => panic!("blocked member did not complete (3b regression)"),
        }
        blocker.join().unwrap();
        gate.leave_session();
    }

    /// A member leaves its blocking call while the initiator is still in line for the
    /// heap: the round must wait for it again, or it collects with stale roots.
    #[test]
    fn a_member_back_from_a_block_is_waited_for_again() {
        let gate = Arc::new(StwGate::new());
        let mem = crate::mem::MemoryCore::new(crate::mem::HeapConfig::default());
        let (tx, rx) = std::sync::mpsc::channel();
        (0..3).for_each(|_| gate.join_session());
        let first = gate.begin_block();
        let initiator = {
            let (gate, mem) = (Arc::clone(&gate), mem.clone());
            std::thread::spawn(move || {
                let _hold = mem.hold();
                assert!(gate.request());
                gate.wait_for_parked();
                tx.send(()).unwrap();
                gate.release();
            })
        };
        while !gate.requested() {
            std::thread::yield_now();
        }
        let heap = mem.heap_lock().lock();
        let _second = gate.begin_block();
        while !mem.heap_lock().owned_and_wanted() {
            std::thread::yield_now();
        }
        drop(first);
        drop(heap);
        assert!(rx.recv_timeout(Duration::from_millis(100)).is_err(), "the round went ahead without a member");
        let _first = gate.begin_block();
        rx.recv_timeout(Duration::from_secs(10)).expect("the round completes once the member stops again");
        initiator.join().unwrap();
    }

    /// Every round has members that leave without parking. A counter tells that they joined, as
    /// they need not all be present at one time.
    #[test]
    fn stw_rounds_survive_session_churn() {
        const ROUNDS: usize = 100;
        const CHURN: usize = 2;
        let gate = Arc::new(StwGate::new());
        let (tx, rx) = std::sync::mpsc::channel();
        let rounds_done = Arc::new(AtomicUsize::new(0));

        let driver = {
            let g = Arc::clone(&gate);
            let rd = Arc::clone(&rounds_done);
            std::thread::spawn(move || {
                g.join_session();
                let joined = Arc::new(AtomicUsize::new(0));
                for _round in 0..ROUNDS {
                    let base = joined.load(Ordering::Acquire);
                    let mut members = Vec::new();
                    for _ in 0..CHURN {
                        let g2 = Arc::clone(&g);
                        let j = Arc::clone(&joined);
                        members.push(std::thread::spawn(move || {
                            g2.join_session();
                            j.fetch_add(1, Ordering::AcqRel);
                            while !g2.requested() {
                                std::hint::spin_loop();
                            }
                            g2.leave_session();
                        }));
                    }
                    while joined.load(Ordering::Acquire) < base + CHURN {
                        std::thread::sleep(Duration::from_micros(100));
                    }
                    assert!(g.request(), "round must be the initiator (F3)");
                    g.wait_for_parked();
                    g.release();
                    for m in members {
                        m.join().unwrap();
                    }
                    rd.fetch_add(1, Ordering::Release);
                }
                g.leave_session();
                let _ = tx.send(());
            })
        };

        match rx.recv_timeout(Duration::from_secs(30)) {
            Ok(()) => {}
            Err(_) => panic!(
                "churn rounds stalled: termination reconciliation \
                 failed: leave_session did not wake \
                 the stranded round ({} of {} rounds done)",
                rounds_done.load(Ordering::Acquire),
                ROUNDS
            ),
        }
        driver.join().unwrap();
        gate.leave_session();
    }
}