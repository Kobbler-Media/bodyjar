//! `java.util.Timer`. One wheel thread per session moves due tasks to the queue of their timer, and
//! each timer has a daemon thread that runs them. Both are spawned when first needed. What
//! applications see follows the public documentation of the class.
//!
//! No other lock is taken under the wheel's. A scheduled task's handle is global until the last
//! entry for it is released.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::error::{JavaFault, VmError};
use crate::interp::{report_uncaught, ForkParts, Machine};
use crate::mem::JRef;
use crate::thread::{StwGate, ThreadRecord, ThreadState};
use crate::values::Value;

/// Every change of state notifies; this bounds a wait the wall clock jumps in.
const IDLE_SLICE_MS: u64 = 250;

/// Has the offset of `System.currentTimeMillis`, which Java computes its times from.
fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
        .saturating_add(crate::interp::wall_clock_offset_millis())
}

#[derive(Clone, Copy)]
struct Scheduled {
    /// Handle bits of the timer.
    timer_key: u32,
    task: JRef,
    /// Epoch milliseconds.
    deadline: i64,
    /// Milliseconds; `None` runs once.
    period: Option<i64>,
    fixed_rate: bool,
}

#[derive(Default)]
struct TimerSlot {
    queue: VecDeque<Scheduled>,
    started: bool,
    shutdown: bool,
    /// By `Timer.cancel`: scheduling on this timer fails from then on.
    cancelled: bool,
}

/// How many entries, waiting or running, need a task's handle to be global. `owned` is false if it
/// was global before the first of them; it then stays so.
#[derive(Default)]
struct RootState {
    leases: usize,
    owned: bool,
    /// By `TimerTask.cancel`, so that a running task is not re-armed.
    cancelled: bool,
}

#[derive(Default)]
struct WheelState {
    /// Breaks ties: tasks due at the same time run in order.
    next_seq: u64,
    wheel_thread_started: bool,
    shutdown: bool,
    /// By deadline and `next_seq`.
    scheduled: BTreeMap<(i64, u64), Scheduled>,
    /// By handle bits of the task.
    roots: HashMap<u32, RootState>,
    /// By handle bits of the timer.
    timers: HashMap<u32, TimerSlot>,
}

enum Ready {
    Task(Scheduled),
    Shutdown,
}

pub struct TimerWheel {
    state: Mutex<WheelState>,
    wheel_cv: Condvar,
    /// Shared by the threads of all timers.
    task_cv: Condvar,
    names: AtomicU64,
}

impl Default for TimerWheel {
    fn default() -> Self {
        Self::new()
    }
}

impl TimerWheel {
    pub fn new() -> TimerWheel {
        TimerWheel {
            state: Mutex::new(WheelState::default()),
            wheel_cv: Condvar::new(),
            task_cv: Condvar::new(),
            names: AtomicU64::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, WheelState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn is_empty(&self) -> bool {
        let st = self.lock();
        st.scheduled.is_empty() && st.timers.is_empty()
    }

    pub fn timer_keys(&self) -> Vec<u32> {
        self.lock().timers.keys().copied().collect()
    }

    /// Releases one entry's lease. Returns the handle if the caller has to demote it, which it does
    /// after dropping the state.
    fn release_scheduled(st: &mut WheelState, sched: Scheduled) -> Option<JRef> {
        let key = sched.task.0;
        let root = st.roots.get_mut(&key)?;
        root.leases = root.leases.saturating_sub(1);
        if root.leases != 0 {
            return None;
        }
        let owned = root.owned;
        st.roots.remove(&key);
        owned.then_some(sched.task)
    }

    fn release(&self, sched: Scheduled) -> Option<JRef> {
        Self::release_scheduled(&mut self.lock(), sched)
    }

    /// Undoes the promotion for an entry that `insert` refused. Returns the handle if the caller
    /// has to demote it.
    fn rollback_root(&self, task: JRef, root_owned: bool) -> Option<JRef> {
        let mut st = self.lock();
        if st.roots.get(&task.0).is_some_and(|r| r.leases != 0) {
            return None;
        }
        st.roots.remove(&task.0);
        root_owned.then_some(task)
    }

    /// Returns whether the caller has to spawn the wheel thread, and the timer's. `Err` if the
    /// timer was cancelled.
    fn insert(
        &self,
        timer_key: u32,
        sched: Scheduled,
        root_owned: bool,
    ) -> Result<(bool, bool), ()> {
        let mut st = self.lock();
        if st.timers.get(&timer_key).is_some_and(|s| s.cancelled) {
            return Err(());
        }
        let spawn_consumer;
        {
            let slot = st.timers.entry(timer_key).or_default();
            spawn_consumer = !slot.started;
            slot.started = true;
        }
        let spawn_wheel = !st.wheel_thread_started;
        st.wheel_thread_started = true;
        let key = (sched.deadline, st.next_seq);
        st.next_seq = st.next_seq.wrapping_add(1);
        let root = st.roots.entry(sched.task.0).or_default();
        root.leases += 1;
        root.cancelled = false;
        root.owned |= root_owned;
        st.scheduled.insert(key, sched);
        drop(st);
        self.wheel_cv.notify_all();
        Ok((spawn_wheel, spawn_consumer))
    }

    /// Blocks until a task is due or the timer ends. Collections do not wait for it meanwhile.
    fn take_ready(&self, timer_key: u32, machine: &mut Machine, stw: &StwGate) -> Ready {
        machine.publish_thread_roots();
        let block = stw.begin_block();
        let mut st = self.lock();
        loop {
            if st.shutdown {
                block.end();
                return Ready::Shutdown;
            }
            let slot = match st.timers.get_mut(&timer_key) {
                Some(s) => s,
                None => {
                    block.end();
                    return Ready::Shutdown;
                }
            };
            if slot.shutdown {
                block.end();
                return Ready::Shutdown;
            }
            if let Some(sched) = slot.queue.pop_front() {
                block.end();
                return Ready::Task(sched);
            }
            let (next, _) = self
                .task_cv
                .wait_timeout(st, Duration::from_millis(IDLE_SLICE_MS))
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            st = next;
        }
    }

    /// False if the task or its timer was cancelled while it ran.
    fn rearm(&self, sched: Scheduled, next_deadline: i64) -> bool {
        let mut st = self.lock();
        let ended = st.timers.get(&sched.timer_key).is_none_or(|slot| slot.shutdown);
        if ended || st.roots.get(&sched.task.0).is_none_or(|root| root.cancelled) {
            return false;
        }
        let key = (next_deadline, st.next_seq);
        st.next_seq = st.next_seq.wrapping_add(1);
        st.scheduled.insert(
            key,
            Scheduled {
                deadline: next_deadline,
                ..sched
            },
        );
        drop(st);
        self.wheel_cv.notify_all();
        true
    }

    /// Returns the handles to demote.
    fn cancel_timer(&self, timer_key: u32) -> Vec<JRef> {
        let mut st = self.lock();
        let mut released = Vec::new();
        let queued = if let Some(slot) = st.timers.get_mut(&timer_key) {
            slot.shutdown = true;
            slot.cancelled = true;
            slot.queue.drain(..).collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        for sched in queued {
            released.extend(Self::release_scheduled(&mut st, sched));
        }
        let keys: Vec<(i64, u64)> = st
            .scheduled
            .iter()
            .filter(|(_, s)| s.timer_key == timer_key)
            .map(|(k, _)| *k)
            .collect();
        for k in keys {
            if let Some(s) = st.scheduled.remove(&k) {
                released.extend(Self::release_scheduled(&mut st, s));
            }
        }
        drop(st);
        self.task_cv.notify_all();
        released
    }

    /// A run under way is not affected. Returns the handles to demote.
    fn cancel_task(&self, task_key: u32) -> Vec<JRef> {
        let mut st = self.lock();
        let mut released = Vec::new();
        match st.roots.get_mut(&task_key) {
            Some(root) => root.cancelled = true,
            None => return released,
        }
        let keys: Vec<(i64, u64)> = st
            .scheduled
            .iter()
            .filter(|(_, s)| s.task.0 == task_key)
            .map(|(k, _)| *k)
            .collect();
        for k in keys {
            if let Some(s) = st.scheduled.remove(&k) {
                released.extend(Self::release_scheduled(&mut st, s));
            }
        }
        let mut removed = Vec::new();
        for slot in st.timers.values_mut() {
            slot.queue.retain(|s| {
                if s.task.0 == task_key {
                    removed.push(*s);
                    false
                } else {
                    true
                }
            });
        }
        for sched in removed {
            released.extend(Self::release_scheduled(&mut st, sched));
        }
        drop(st);
        self.task_cv.notify_all();
        released
    }

    /// Forgets the timers `dead`, whose objects are gone. Returns the handles to demote.
    fn prune_dead(&self, dead: &[u32]) -> Vec<JRef> {
        let mut st = self.lock();
        let mut released = Vec::new();
        for key in dead {
            let queued = if let Some(mut slot) = st.timers.remove(key) {
                slot.shutdown = true;
                slot.queue.drain(..).collect::<Vec<_>>()
            } else {
                Vec::new()
            };
            for sched in queued {
                released.extend(Self::release_scheduled(&mut st, sched));
            }
            let keys: Vec<(i64, u64)> = st
                .scheduled
                .iter()
                .filter(|(_, s)| &s.timer_key == key)
                .map(|(k, _)| *k)
                .collect();
            for k in keys {
                if let Some(s) = st.scheduled.remove(&k) {
                    released.extend(Self::release_scheduled(&mut st, s));
                }
            }
        }
        drop(st);
        self.task_cv.notify_all();
        released
    }

    /// Ends the wheel's threads for good; nothing scheduled later runs.
    pub fn shutdown(&self) {
        self.lock().shutdown = true;
        self.wheel_cv.notify_all();
        self.task_cv.notify_all();
    }
}

impl Drop for TimerWheel {
    fn drop(&mut self) {
        self.lock().shutdown = true;
        self.wheel_cv.notify_all();
        self.task_cv.notify_all();
    }
}

fn spawn_wheel_thread(wheel: &Arc<TimerWheel>, mem: crate::mem::MemoryCore) {
    let weak = Arc::downgrade(wheel);
    std::thread::spawn(move || wheel_loop(weak, mem));
}

fn wheel_loop(weak: Weak<TimerWheel>, mem: crate::mem::MemoryCore) {
    // This keeps the wheel alive, so only the shutdown flag ends the thread.
    let wheel = match weak.upgrade() {
        Some(w) => w,
        None => return,
    };
    let mut st = wheel.lock();
    loop {
        if st.shutdown {
            return;
        }
        let now = now_millis();
        match st.scheduled.first_key_value() {
            None => {
                let (next, _) = wheel
                    .wheel_cv
                    .wait_timeout(st, Duration::from_millis(IDLE_SLICE_MS))
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                st = next;
            }
            Some(((deadline, _), _)) => {
                if *deadline <= now {
                    // An entry whose timer is gone or shut down is dropped.
                    let mut released = Vec::new();
                    let keys: Vec<(i64, u64)> = st
                        .scheduled
                        .keys()
                        .take_while(|(d, _)| *d <= now)
                        .copied()
                        .collect();
                    for k in keys {
                        if let Some(s) = st.scheduled.remove(&k) {
                            let queued = st
                                .timers
                                .get(&s.timer_key)
                                .is_some_and(|slot| !slot.shutdown);
                            if queued {
                                st.timers
                                    .get_mut(&s.timer_key)
                                    .expect("timer slot checked above")
                                    .queue
                                    .push_back(s);
                            } else {
                                released.extend(TimerWheel::release_scheduled(&mut st, s));
                            }
                        }
                    }
                    wheel.task_cv.notify_all();
                    drop(st);
                    for g in released {
                        let _ = mem.demote_global(g);
                    }
                    st = wheel.lock();
                } else {
                    let wait_ms = u64::try_from(*deadline - now)
                        .unwrap_or(u64::MAX)
                        .min(IDLE_SLICE_MS);
                    let (next, _) = wheel
                        .wheel_cv
                        .wait_timeout(st, Duration::from_millis(wait_ms))
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    st = next;
                }
            }
        }
    }
}

/// Leaves the session even after a panic, or collections would wait for this thread forever.
fn consumer_driver(
    parts: ForkParts,
    wheel: Arc<TimerWheel>,
    timer_key: u32,
    record: Arc<ThreadRecord>,
) {
    let table = Arc::clone(&parts.table);
    let stw = Arc::clone(&parts.stw);
    // Before anything that can reach a safepoint.
    stw.join_session();
    table.attach_id(record.id());
    record.set_state(ThreadState::Runnable);
    let mut machine = Machine::from_parts(parts);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        consumer_body(&mut machine, &wheel, timer_key, &stw)
    }));
    // However the thread ends, nothing can be scheduled on its timer from now on.
    machine.timer_cancel(JRef(timer_key));
    match outcome {
        Ok(Ok(())) => {}
        Ok(Err(escaped)) => report_uncaught(&mut machine, &table, &record, &escaped),
        Err(payload) => {
            if let Some(sink) = machine.get_output_sink() {
                let text = match payload.downcast_ref::<String>() {
                    Some(s) => s.clone(),
                    None => match payload.downcast_ref::<&str>() {
                        Some(s) => (*s).to_string(),
                        None => "<no panic payload>".to_string(),
                    },
                };
                sink(&format!("timer thread {} panicked: {text}\n", record.name()));
            }
        }
    }
    machine.unpublish_roots();
    stw.leave_session();
    record.mark_terminated();
    table.notify_terminated();
    table.detach();
}

/// Fails with what a task throws, which ends the timer.
fn consumer_body(
    machine: &mut Machine,
    wheel: &TimerWheel,
    timer_key: u32,
    stw: &StwGate,
) -> Result<(), VmError> {
    loop {
        match wheel.take_ready(timer_key, machine, stw) {
            Ready::Task(sched) => machine.local_frame(|m| run_task(m, wheel, sched))?,
            Ready::Shutdown => return Ok(()),
        }
    }
}

fn run_task(machine: &mut Machine, wheel: &TimerWheel, sched: Scheduled) -> Result<(), VmError> {
    let start = now_millis();
    machine.set_timer_task_execution_time(sched.task, sched.deadline);
    let result = machine.call_void_method(sched.task, "run");
    let next = match sched.period {
        Some(period) if result.is_ok() => {
            // At a fixed rate, a late run is caught up: the next one is due at once.
            let from = if sched.fixed_rate { sched.deadline } else { start };
            Some(from.saturating_add(period))
        }
        _ => None,
    };
    if !next.is_some_and(|deadline| wheel.rearm(sched, deadline)) {
        if let Some(g) = wheel.release(sched) {
            let _ = machine.mem.demote_global(g);
        }
    }
    result
}

impl Machine {
    pub fn timer_wheel(&self) -> Arc<crate::timer::TimerWheel> {
        let s = self.shared.lock().unwrap();
        Arc::clone(&s.timers)
    }

    /// Fails with an `IllegalStateException` if the timer was cancelled. The caller has checked the
    /// times.
    pub fn timer_schedule(
        &mut self,
        timer: JRef,
        task: JRef,
        delay_ms: i64,
        period_ms: Option<i64>,
        fixed_rate: bool,
    ) -> Result<(), JavaFault> {
        let wheel = self.timer_wheel();
        // Promoted in place: a second handle would change the task's identity and its key in the
        // wheel.
        let root_owned = !self.mem.handles().is_global(task);
        self.promote_global(task)?;
        let sched = Scheduled {
            timer_key: timer.0,
            task,
            deadline: now_millis().saturating_add(delay_ms),
            period: period_ms,
            fixed_rate,
        };
        let (spawn_wheel, spawn_consumer) =
            match wheel.insert(timer.0, sched, root_owned) {
                Ok(f) => f,
                Err(()) => {
                    if let Some(g) = wheel.rollback_root(task, root_owned) {
                        let _ = self.mem.demote_global(g);
                    }
                    return Err(JavaFault::IllegalStateException {
                        what: "the timer has ended".to_string(),
                    });
                }
            };
        if spawn_wheel {
            spawn_wheel_thread(&wheel, self.mem.clone());
        }
        if spawn_consumer {
            let n = wheel.names.fetch_add(1, Ordering::Relaxed);
            let record = self.thread_table().register(true, "system");
            record.set_name(&format!("Timer-{n}"));
            let parts = self.fork_parts();
            std::thread::spawn(move || consumer_driver(parts, wheel, timer.0, record));
        }
        Ok(())
    }

    pub fn timer_cancel(&mut self, timer: JRef) {
        let wheel = self.timer_wheel();
        let released = wheel.cancel_timer(timer.0);
        for g in released {
            let _ = self.mem.demote_global(g);
        }
    }

    pub fn timer_cancel_task(&mut self, task: JRef) {
        let wheel = self.timer_wheel();
        let released = wheel.cancel_task(task.0);
        for g in released {
            let _ = self.mem.demote_global(g);
        }
    }

    /// When the last run of `task` was due, in epoch milliseconds; 0 if it never ran.
    pub fn timer_task_execution_time(&mut self, task: JRef) -> i64 {
        let time = self.execution_time_offset(task).map(|at| self.field_get(task, at, "J"));
        if let Some(Ok(Value::Long(time))) = time { time } else { 0 }
    }

    /// Kept in the task, whose handle may by then stand for another object.
    fn set_timer_task_execution_time(&mut self, task: JRef, time: i64) {
        if let Some(at) = self.execution_time_offset(task) {
            let _ = self.field_set(task, at, "J", Value::Long(time));
        }
    }

    /// `None` if `task` is no `TimerTask`; anything with a `run()` can be scheduled from Rust.
    fn execution_time_offset(&mut self, task: JRef) -> Option<u32> {
        let class = self.runtime_class(task).ok()?;
        let layout = self.instance_layout(&class).ok()?;
        layout.slot_of("lastDue", "J", "java/util/TimerTask").map(|slot| layout.offsets[slot])
    }

    pub(crate) fn prune_timers(&mut self) {
        let wheel = self.timer_wheel();
        if wheel.is_empty() {
            return;
        }
        let dead: Vec<u32> = {
            let h = self.mem.handles();
            wheel
                .timer_keys()
                .into_iter()
                .filter(|k| !h.is_live(*k))
                .collect()
        };
        if dead.is_empty() {
            return;
        }
        let released = wheel.prune_dead(&dead);
        for g in released {
            let _ = self.mem.demote_global(g);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_kept_of_a_task_that_ran_once() {
        let wheel = TimerWheel::new();
        let once = Scheduled { timer_key: 1, task: JRef(2), deadline: 0, period: None, fixed_rate: false };
        wheel.insert(1, once, true).unwrap();
        let due = wheel.lock().scheduled.pop_first().unwrap().1;
        assert_eq!(wheel.release(due), Some(JRef(2)));
        let state = wheel.lock();
        assert!(state.scheduled.is_empty() && state.roots.is_empty());
    }
}
