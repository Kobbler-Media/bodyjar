//! What waits to be finalized.

use std::collections::VecDeque;

// `tests/loom_finalize_queue.rs` model-checks this file.
#[cfg(loom)]
use loom::sync::{Condvar, Mutex, MutexGuard};
#[cfg(not(loom))]
use std::sync::{Condvar, Mutex, MutexGuard};

#[derive(Debug)]
struct State<T> {
    items: VecDeque<T>,
    stopped: bool,
}

#[derive(Debug)]
pub struct FinalizeQueue<T> {
    state: Mutex<State<T>>,
    changed: Condvar,
}

impl<T> Default for FinalizeQueue<T> {
    fn default() -> FinalizeQueue<T> {
        FinalizeQueue::new()
    }
}

impl<T> FinalizeQueue<T> {
    pub fn new() -> FinalizeQueue<T> {
        FinalizeQueue {
            state: Mutex::new(State { items: VecDeque::new(), stopped: false }),
            changed: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State<T>> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn push(&self, item: T) {
        self.lock().items.push_back(item);
        self.changed.notify_all();
    }

    /// Blocks while the queue is empty. `None` once it is empty and a stop was requested.
    pub fn pop_blocking(&self) -> Option<T> {
        let mut state = self.lock();
        loop {
            if let Some(item) = state.items.pop_front() {
                return Some(item);
            }
            if state.stopped {
                return None;
            }
            state = self.changed.wait(state).unwrap_or_else(|e| e.into_inner());
        }
    }

    pub fn request_stop(&self) {
        self.lock().stopped = true;
        self.changed.notify_all();
    }

    pub fn len(&self) -> usize {
        self.lock().items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
