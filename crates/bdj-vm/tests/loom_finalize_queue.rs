//! Exhaustive interleavings of the finalizer's queue:
//! `RUSTFLAGS="--cfg loom" cargo test -p bdj-vm --release --test loom_finalize_queue`.
#![cfg(loom)]

#[allow(dead_code)]
#[path = "../src/finalization/queue.rs"]
mod queue;

use loom::sync::Arc;
use loom::thread;
use queue::FinalizeQueue;

/// Loom reports a thread left waiting as a deadlock.
#[test]
fn a_stop_ends_the_thread_after_the_last_item() {
    loom::model(|| {
        let queue = Arc::new(FinalizeQueue::new());
        let finalizer = {
            let queue = Arc::clone(&queue);
            thread::spawn(move || std::iter::from_fn(|| queue.pop_blocking()).sum::<u32>())
        };
        queue.push(1);
        queue.push(2);
        queue.request_stop();
        assert_eq!(finalizer.join().unwrap(), 3);
    });
}
