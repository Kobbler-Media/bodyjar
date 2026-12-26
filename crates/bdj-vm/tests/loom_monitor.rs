//! Exhaustive interleavings of a monitor's lock under the C11 memory model:
//! `RUSTFLAGS="--cfg loom" cargo test -p bdj-vm --release --test loom_monitor`.
#![cfg(loom)]

#[allow(dead_code)]
#[path = "../src/monitor/lock.rs"]
mod lock;

use lock::Lock;
use loom::cell::UnsafeCell;
use loom::sync::Arc;
use loom::thread;

struct Guarded {
    lock: Lock,
    /// Loom reports any access that the lock does not order.
    value: UnsafeCell<u32>,
}

impl Guarded {
    fn bump(&self) {
        self.value.with_mut(|v| unsafe { *v += 1 });
    }

    fn enter(&self, me: u32) {
        if !self.lock.try_enter(me) {
            self.lock.block_until_owned(me, 1);
        }
    }
}

/// Every thread runs `body` with an id of its own and bumps the value `bumps` times.
/// Loom reports a thread left parked as a deadlock.
fn check(threads: u32, bumps: u32, body: impl Fn(&Guarded, u32) + Send + Sync + Copy + 'static) {
    let mut model = loom::model::Builder::new();
    model.preemption_bound = Some(3);
    model.check(move || {
        let g = Arc::new(Guarded { lock: Lock::new(), value: UnsafeCell::new(0) });
        let others: Vec<_> = (2..=threads)
            .map(|me| {
                let g = Arc::clone(&g);
                thread::spawn(move || body(&g, me))
            })
            .collect();
        body(&g, 1);
        others.into_iter().for_each(|t| t.join().unwrap());
        assert!(g.lock.try_enter(1));
        assert_eq!(g.value.with(|v| unsafe { *v }), threads * bumps);
        assert!(g.lock.leave(1) && !g.lock.leave(1));
    });
}

#[test]
fn two_threads_coming_back_exclude_each_other() {
    check(2, 2, |g, me| {
        for _ in 0..2 {
            g.enter(me);
            g.bump();
            assert!(g.lock.leave(me));
        }
    });
}

#[test]
fn three_threads_are_all_served() {
    check(3, 1, |g, me| {
        g.enter(me);
        g.bump();
        assert!(g.lock.leave(me));
    });
}

#[test]
fn entries_nest() {
    check(2, 1, |g, me| {
        g.enter(me);
        assert!(g.lock.try_enter(me));
        assert!(g.lock.leave(me));
        g.bump();
        assert!(g.lock.leave(me));
    });
}

/// As `Object.wait` does: give up every entry and come back with as many.
#[test]
fn leaving_entirely_and_coming_back() {
    check(2, 2, |g, me| {
        g.enter(me);
        assert!(g.lock.try_enter(me));
        g.bump();
        let count = g.lock.count();
        assert_eq!(count, 2);
        g.lock.leave_entirely(me);
        g.lock.block_until_owned(me, count);
        g.bump();
        assert!(g.lock.leave(me) && g.lock.leave(me));
    });
}
