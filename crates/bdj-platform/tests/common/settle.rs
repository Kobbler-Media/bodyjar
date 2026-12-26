//! Waiting for a scene to be fully drawn.

use std::time::{Duration, Instant};

use bdj_platform::gui::queue;
use bdj_platform::harness::Harness;
use bdj_platform::natutil;
use bdj_vm::mem::JRef;
use bdj_vm::Value;

/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);
/// A key press leads to focus events, which lead to a repaint: work posted by queued work.
const LONGEST_CHAIN: usize = 4;

/// Wait until the applications' event threads have done everything posted so far and all
/// that follows from it, then present the result.
pub fn wait_drawn(h: &mut Harness) {
    for _ in 0..LONGEST_CHAIN {
        for app in h.session.load_order() {
            pass_through_event_queue(h, app);
        }
    }
    h.gui_sync();
}

/// Post a repaint of what is damaged behind everything already queued, and wait for it.
fn pass_through_event_queue(h: &mut Harness, app: JRef) {
    let marker = natutil::alloc(&mut h.machine, queue::AWT_CALLBACK).expect("callback");
    h.session.retain(&mut h.machine, marker);
    let queue = h.session.context(app).expect("application").awt_q;
    natutil::fset(&mut h.machine, marker, "kind", "I", Value::Int(queue::PAINT)).expect("kind");
    queue::call_void(
        &mut h.machine,
        queue,
        "put",
        "(Lorg/bodyjar/Callback;)V",
        &[Value::Ref(marker)],
    )
    .expect("the application has no event queue");
    let deadline = Instant::now() + WATCHDOG;
    while natutil::fget_bool(&mut h.machine, marker, "finished") != Ok(1) {
        assert!(Instant::now() < deadline, "the event thread is stuck");
        h.wait_for(|_| false, Duration::from_millis(1));
    }
    h.session.release(marker);
}
