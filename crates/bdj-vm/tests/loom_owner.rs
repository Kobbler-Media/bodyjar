//! Exhaustive interleavings of the heap hand-off under the C11 memory model:
//! `RUSTFLAGS="--cfg loom" cargo test -p bdj-vm --release --test loom_owner`.
#![cfg(loom)]

#[allow(dead_code)]
#[path = "../src/mem/owner.rs"]
mod owner;

use loom::sync::Arc;
use loom::thread;
use owner::OwnerCell;

/// Loom reports a thread left parked as a deadlock.
fn check(threads: usize, body: impl Fn(&OwnerCell<u32>) + Send + Sync + Copy + 'static) {
    let mut model = loom::model::Builder::new();
    model.preemption_bound = Some(3);
    model.check(move || {
        let cell = Arc::new(OwnerCell::new(0));
        let others: Vec<_> = (1..threads)
            .map(|_| {
                let cell = Arc::clone(&cell);
                thread::spawn(move || body(&cell))
            })
            .collect();
        body(&cell);
        others.into_iter().for_each(|t| t.join().unwrap());
        assert_eq!(*cell.enter(), threads as u32);
        assert!(!cell.is_owned());
    });
}

fn bump(cell: &OwnerCell<u32>) {
    *cell.enter() += 1;
}

#[test]
fn two_threads_never_lose_a_wakeup() {
    check(2, |cell| {
        bump(cell);
        // Come back at once, as a holder ending its slice does.
        drop(cell.enter());
    });
}

#[test]
fn three_threads_are_all_served() {
    check(3, bump);
}

#[test]
fn giving_way_inside_a_nested_hold_serves_the_line() {
    check(2, |cell| {
        cell.acquire();
        bump(cell);
        if cell.owned_and_wanted() {
            cell.release();
            cell.acquire();
        }
        cell.release();
    });
}
