use bdj_platform::harness::Harness;

use crate::driver::{self, expect};
use crate::support::harness;

const XLET: &str = "awt/QueueXlet";

fn call(h: &mut Harness, name: &str) {
    driver::call(h, XLET, name);
}

#[test]
fn queues_can_be_pushed_peeked_and_drained() {
    let h = driver::start(harness(), XLET, "queue");
    // The pop races with the events the queue handed over.
    let printed = h.captured();
    assert!(printed.contains("last queue stays\n"), "{printed}");
    assert_eq!(
        printed.replace("last queue stays\n", "").replace("processed 2000\nprocessed 2001", "processed twice"),
        "same truetrue\nfirst true\nprocessed twice\npeek 3truetrue\nnext 3\nrefused\nprocessed 2003\n\
         wrapped java.lang.IllegalStateException: x\nseen 401\nkey target 112\nkey target 113\nready\n"
    );
}

#[test]
fn the_focus_moves_by_calls_and_by_keys() {
    let mut h = driver::start(harness(), XLET, "focus");
    expect(&mut h, "gained c0 from null");
    for (step, gained) in [
        ("next", "gained c1 from c0"),
        ("tab", "gained c2 from c1"),
        ("tab", "gained c0 from c2"),
        ("shiftTab", "gained c2 from c0"),
        ("previous", "gained c1 from c2"),
        ("owner", "owner c1"),
    ] {
        call(&mut h, step);
        expect(&mut h, gained);
        assert!(!h.captured().contains("key"), "a traversal key was delivered: {}", h.captured());
    }
    call(&mut h, "clear");
    call(&mut h, "owner");
    expect(&mut h, "owner null");
}

#[test]
fn an_application_can_install_its_own_focus_manager() {
    let mut h = driver::start(harness(), XLET, "own manager");
    expect(&mut h, "gained c0 from null");
    call(&mut h, "next");
    expect(&mut h, "gained c1 from c0");
    h.clear_captured();
    for key in [403, 404, 405] {
        assert!(h.inject_key(key));
    }
    expect(&mut h, "key c1 405");
    assert_eq!(h.captured(), "key c0 404\nkey c1 405\n");
}
