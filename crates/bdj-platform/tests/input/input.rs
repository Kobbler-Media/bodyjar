//! Who receives a host key: the focused widget, an exclusive AWT holder, or user-event listeners.

use bdj_platform::navigator::BdjEvent;
use bdj_vm::Value;

mod world;
use world::{world, KEY_1, KEY_ENTER, KEY_LEFT, KEY_RIGHT, PRESSED, RELEASED, TYPED, XLET};

const TO_STOP: &[&str] = &["focus:lost:PLAY", "focus:gained:STOP"];

#[test]
fn host_keys_drive_the_focused_widget() {
    let mut w = world();
    w.start(7, "ui");
    w.press(PRESSED | KEY_ENTER, &["action:PLAY"]);
    w.press(PRESSED | KEY_RIGHT, TO_STOP);
    w.expect_focus_on("STOP");
    w.press(PRESSED | TYPED | RELEASED | KEY_1, &["key:STOP:49", "typed:STOP:1", "released:STOP:49"]);
    w.press(PRESSED | KEY_LEFT, &["focus:lost:STOP", "focus:gained:PLAY"]);
    w.expect_focus_on("PLAY");
    w.finish(7);
}

#[test]
fn an_exclusive_awt_holder_with_the_focus_consumes_the_key() {
    let mut w = world();
    w.start(7, "uiAwt");
    w.expect_registered("uiAwt", 7);
    // The same app's shared user-event listener on this key hears nothing.
    w.press(PRESSED | KEY_RIGHT, TO_STOP);
    w.press(PRESSED | KEY_1, &["key:STOP:49"]);
}

#[test]
fn an_exclusive_awt_holder_without_the_focus_does_not() {
    let mut w = world();
    w.start(7, "ui");
    w.start(8, "awt");
    w.h.clear_captured();
    let done = w.h.process_event(w.handle, BdjEvent::VkKey, (PRESSED | KEY_RIGHT) as i32, &[]);
    assert!(done.unwrap());
    for line in ["focus:lost:PLAY", "focus:gained:STOP", "ue:8:401:39"] {
        w.expect(line);
    }
    // Two applications print from their own threads, so only the count is fixed.
    assert_eq!(w.h.captured().lines().count(), 3, "{}", w.h.captured());
}

#[test]
fn an_exclusive_user_event_holder_keeps_the_key_from_the_widgets() {
    let mut w = world();
    w.start(7, "uiUe");
    w.expect_registered("uiUe", 7);
    w.press(PRESSED | KEY_RIGHT, &["ue:7:401:39"]);
    w.expect_focus_on("PLAY");
}

#[test]
fn keys_without_a_scene_or_listener_are_dropped() {
    let mut w = world();
    for key in [KEY_RIGHT, KEY_ENTER] {
        let done = w.h.process_event(w.handle, BdjEvent::VkKey, (PRESSED | key) as i32, &[]);
        assert!(!done.unwrap(), "{key}");
    }
    assert_eq!(w.h.captured(), "");
}

#[test]
fn event_manager_delivers_keys_the_same_way() {
    let mut w = world();
    w.start(7, "ui");
    w.h.clear_captured();
    let args = [Value::Int(401), Value::Int(39)];
    let done = w.h.machine.invoke_static(XLET, "deliverN", "(II)Z", &args).expect("deliverN");
    assert_eq!(done, Some(Value::Int(1)));
    TO_STOP.iter().for_each(|l| w.expect(l));
}
