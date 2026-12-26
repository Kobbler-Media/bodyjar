//! The host's key codes: how each maps to an AWT code, which flags become which event, and
//! what is dropped. The table is written from `keys.h` and `Libbluray.java`, not from the code.

use bdj_platform::navigator::BdjEvent;

mod world;
use world::{world, World, KEY_1, KEY_RIGHT, PRESSED, RELEASED, TYPED};

const ROOT_MENU: u32 = 10;
const MOUSE_ACTIVATE: u32 = 17;
const UNKNOWN: u32 = 100;

const KEYMAP: &[(u32, i32)] = &[
    (0, 48),
    (1, 49),
    (2, 50),
    (3, 51),
    (4, 52),
    (5, 53),
    (6, 54),
    (7, 55),
    (8, 56),
    (9, 57),
    (11, 461),
    (12, 38),
    (13, 40),
    (14, 37),
    (15, 39),
    (16, 10),
    (403, 403),
    (404, 404),
    (405, 405),
    (406, 406),
];

/// An app without a scene that listens for every mapped key.
fn listening() -> World {
    let mut w = world();
    w.start(7, "map");
    w.h.drain_log();
    w.h.clear_captured();
    w
}

fn logged(w: &World) -> String {
    w.h.drain_log().iter().map(|l| format!("{}\n", l.msg)).collect()
}

#[test]
fn every_host_key_reaches_a_listener_as_its_awt_code() {
    let mut w = listening();
    for (flag, id) in [(PRESSED, 401), (TYPED, 400), (RELEASED, 402)] {
        w.h.clear_captured();
        for (param, _) in KEYMAP {
            let done = w.h.process_event(w.handle, BdjEvent::VkKey, (flag | param) as i32, &[]);
            assert!(done.unwrap(), "{param} with {flag:#x}");
        }
        let want: Vec<_> = KEYMAP.iter().map(|(_, vk)| format!("ue:7:{id}:{vk}")).collect();
        w.expect_exactly(&want.iter().map(String::as_str).collect::<Vec<_>>());
    }
}

#[test]
fn an_injected_key_is_a_full_stroke_too() {
    let mut w = listening();
    assert!(w.h.inject_key(53));
    w.expect_exactly(&["ue:7:401:53", "ue:7:400:53", "ue:7:402:53"]);
}

#[test]
fn a_key_without_flags_is_a_full_stroke() {
    let mut w = listening();
    let stroke = ["ue:7:401:53", "ue:7:400:53", "ue:7:402:53"];
    w.input(5, &stroke);
    w.input(PRESSED | TYPED | RELEASED | 5, &stroke);
    w.input(RELEASED | 3, &["ue:7:402:51"]);
}

#[test]
fn the_root_menu_key_never_reaches_the_disc() {
    let mut w = listening();
    for key in [ROOT_MENU, ROOT_MENU | TYPED] {
        assert!(!w.h.user_input(w.handle, key, &[]).unwrap(), "{key:#x}");
        let log = logged(&w);
        assert!(log.contains("ROOT_MENU") && !log.contains("unknown key param"), "{log}");
    }
    w.expect_exactly(&[]);
}

#[test]
fn unmapped_input_is_dropped_and_logged() {
    let mut w = listening();
    for param in [PRESSED | UNKNOWN, PRESSED | ROOT_MENU] {
        let done = w.h.process_event(w.handle, BdjEvent::VkKey, param as i32, &[]);
        assert!(!done.unwrap(), "{param:#x}");
        let log = logged(&w);
        assert!(log.contains("unknown key param"), "{param:#x}: {log}");
    }
    w.expect_exactly(&[]);
}

#[test]
fn a_click_on_nothing_reaches_nobody() {
    let mut w = listening();
    assert!(!w.h.process_event(w.handle, BdjEvent::Mouse, 0x1_0000, &[]).unwrap());
    assert!(!w.h.user_input(w.handle, MOUSE_ACTIVATE, &[]).unwrap());
    w.expect_exactly(&[]);
}

#[test]
fn a_throwing_key_listener_does_not_stop_delivery() {
    let mut w = world();
    w.start(7, "fault");
    w.h.clear_captured();
    assert!(w.h.user_input(w.handle, PRESSED | KEY_1, &[]).unwrap());
    // The widget and the user-event listener run on different threads.
    w.expect("key:PLAY:49");
    w.expect("ue:7:401:49");
    w.expect_line_with("callback failed: ");
    w.input(PRESSED | KEY_RIGHT, &["focus:lost:PLAY", "focus:gained:STOP"]);
}
