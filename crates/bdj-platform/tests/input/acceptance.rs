//! Host keys, the front door, focus, actions and a timer in one running menu.

use std::time::Duration;

use bdj_platform::harness::wait_until;

mod world;
use world::{world, KEY_ENTER, KEY_LEFT, KEY_RIGHT, PRESSED, WATCHDOG};

#[test]
fn keys_and_a_timer_reach_a_running_menu() {
    let mut w = world();
    w.start(7, "acc");
    w.expect("timer:scheduled:7");
    // Before the timed steps, which look at everything that is printed.
    w.expect("timer:fire");

    w.press(PRESSED | KEY_RIGHT, &["focus:lost:PLAY", "focus:gained:STOP"]);
    w.press(PRESSED | KEY_RIGHT, &["focus:lost:STOP", "focus:gained:EXIT"]);
    w.expect_focus_on("EXIT");
    w.input(PRESSED | KEY_LEFT, &["focus:lost:EXIT", "focus:gained:STOP"]);
    w.input(PRESSED | KEY_LEFT, &["focus:lost:STOP", "focus:gained:PLAY"]);
    w.expect_focus_on("PLAY");
    w.input(PRESSED | KEY_ENTER, &["action:PLAY"]);

    // The one-shot timer does not fire again.
    w.h.clear_captured();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(w.h.captured(), "");

    let threads = w.h.machine.thread_table();
    w.finish(7);
    let timers = || {
        let live = threads.live_records();
        live.iter().filter(|r| !r.is_terminated() && r.name().starts_with("Timer-")).count()
    };
    assert!(wait_until(|| timers() == 0, WATCHDOG), "a timer thread outlived the xlet");
}
