//! Finalizers. A collection hands over dying objects that have a `finalize()`, as global handles,
//! and a daemon thread runs them. The thread is spawned for the first one.
//!
//! Afterwards the handle is demoted, not deleted: `finalize()` may have stored `this`, which is
//! that handle, to keep the object alive. An object is finalized only once.
//!
//! No other lock is taken under the queue's.
#![deny(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::interp::{ForkParts, Machine};
use crate::mem::JRef;
use crate::thread::{ThreadRecord, ThreadState};

mod queue;

pub use queue::FinalizeQueue;

#[derive(Debug)]
pub struct FinalizeHub {
    pub queue: Arc<FinalizeQueue<JRef>>,
    spawned: AtomicBool,
}

impl FinalizeHub {
    pub fn new() -> FinalizeHub {
        FinalizeHub {
            queue: Arc::new(FinalizeQueue::new()),
            spawned: AtomicBool::new(false),
        }
    }

    /// True for the first caller only.
    pub fn try_claim_spawn(&self) -> bool {
        self.spawned
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

impl Default for FinalizeHub {
    fn default() -> FinalizeHub {
        FinalizeHub::new()
    }
}

/// The finalizer thread. It leaves the session even after a panic, or collections would wait for it
/// forever.
pub fn finalizer_run_wrapper(
    parts: ForkParts,
    record: Arc<ThreadRecord>,
    hub: Arc<FinalizeHub>,
) {
    let table = Arc::clone(&parts.table);
    let stw = Arc::clone(&parts.stw);
    // Before anything that can reach a safepoint.
    stw.join_session();
    table.attach_id(record.id());
    record.set_state(ThreadState::Runnable);
    let mut machine = Machine::from_parts(parts);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        finalizer_loop(&mut machine, &hub);
    }));
    if let Err(payload) = outcome {
        if let Some(sink) = machine.get_output_sink() {
            let text = match payload.downcast_ref::<String>() {
                Some(s) => s.clone(),
                None => match payload.downcast_ref::<&str>() {
                    Some(s) => (*s).to_string(),
                    None => "<no panic payload>".to_string(),
                },
            };
            sink(&format!("thread {} panicked: {text}\n", record.name()));
        }
    }
    machine.unpublish_roots();
    stw.leave_session();
    record.mark_terminated();
    table.notify_terminated();
    table.detach();
}

/// Collections do not wait for the thread while it is idle, but they do while it finalizes.
fn finalizer_loop(machine: &mut Machine, hub: &FinalizeHub) {
    let gate = machine.stw_gate();
    loop {
        let item = {
            machine.publish_thread_roots();
            let _blocked = gate.begin_block();
            hub.queue.pop_blocking()
        };
        let Some(r) = item else { break };
        machine.local_frame(|m| finalize(m, r));
    }
}

fn finalize(machine: &mut Machine, r: JRef) {
    // What `finalize()` throws is reported and dropped; the object is released either way.
    if let Err(e) = machine.call_void_method(r, "finalize") {
        if let Some(sink) = machine.get_output_sink() {
            sink(&format!("exception in finalize(): {e:?}\n"));
        }
    }
    if let Err(e) = machine.finalize_completed(r) {
        if let Some(sink) = machine.get_output_sink() {
            sink(&format!("finalize completion failed: {e}\n"));
        }
    }
}