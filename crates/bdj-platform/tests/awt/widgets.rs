use std::time::{Duration, Instant};

use bdj_platform::harness::Harness;

use crate::driver::{self, expect, expect_pixels};
use crate::support::harness;

const XLET: &str = "awt/WidgetXlet";
const GREEN: u32 = 0xFF00_FF00;
const BLUE: u32 = 0xFF00_00FF;
const WHITE: u32 = 0xFFFF_FFFF;

const BACK_SPACE: i32 = 8;
const ENTER: i32 = 10;
const PAGE_UP: i32 = 33;
const PAGE_DOWN: i32 = 34;
const LEFT: i32 = 37;
const UP: i32 = 38;
const RIGHT: i32 = 39;
const DOWN: i32 = 40;
const RED_KEY: i32 = 403;

fn start(mode: &str) -> Harness {
    driver::start(harness(), XLET, mode)
}

fn call(h: &mut Harness, name: &str) {
    driver::call(h, XLET, name);
}

/// After each key, the output must be exactly the given lines.
fn play(h: &mut Harness, steps: &[(i32, &[&str])]) {
    for (key, want) in steps {
        h.clear_captured();
        h.inject_key(*key);
        // Output of a key that should do nothing would show up in the next step.
        h.wait_for(|h| h.captured().lines().count() >= want.len(), driver::WAIT);
        h.gui_sync();
        assert_eq!(h.captured().lines().collect::<Vec<_>>(), *want, "after key {key}");
    }
}

#[test]
fn arrows_move_the_focus_and_enter_fires_actions() {
    let mut h = start("buttons");
    expect(&mut h, "moves 37,39 true true");
    expect(&mut h, "gained a true");
    expect_pixels(&mut h, &[(30, 30, GREEN), (10, 10, WHITE)]);
    play(&mut h, &[
        (ENTER, &["action a go 83 true"]),
        (49, &["key a 49"]),
        (LEFT, &["key a 37"]),
        (RIGHT, &["lost a", "gained b true"]),
        (ENTER, &["overridden 1001"]),
        (RIGHT, &["lost b", "gained c true"]),
        (ENTER, &["key c 10"]),
        (RED_KEY, &["lost c", "gained a true"]),
    ]);
    call(&mut h, "report");
    expect(&mut h, "state 81 true");
    call(&mut h, "disable");
    play(&mut h, &[(ENTER, &[]), (49, &["key a 49"])]);
    call(&mut h, "report");
    expect(&mut h, "state 85 true");
}

#[test]
fn toggle_buttons_keep_their_group_consistent() {
    let mut h = start("toggles");
    expect(&mut h, "gained t0 true");
    call(&mut h, "showToggles");
    expect(&mut h, "toggles true false false t0");
    play(&mut h, &[
        (ENTER, &["t0 true", "action t0 null 83 true"]),
        (RIGHT, &["lost t0", "gained t1 true"]),
        (ENTER, &["t1 true", "action t1 null 83 true"]),
    ]);
    call(&mut h, "showToggles");
    expect(&mut h, "toggles false true false t1");
}

#[test]
fn an_entry_edits_text_between_two_enter_keys() {
    let mut h = start("entry");
    expect(&mut h, "inserted true true false");
    expect(&mut h, "gained e true");
    play(&mut h, &[
        (49, &["key e 49"]),
        (ENTER, &["text 2019 [5] 1 true"]),
        (49, &["text 2020 [51] 2 true"]),
        (65, &[]),
        (50, &["text 2020 [512] 3 true"]),
        (51, &[]),
        (LEFT, &["caret 2025 [512] 2 true"]),
        (BACK_SPACE, &["text 2020 [52] 1 true"]),
        (ENTER, &["text 2022 [52] 1 false"]),
        (LEFT, &["lost e", "gained next true"]),
    ]);
}

#[test]
fn a_list_selects_elements_with_keys_and_calls() {
    let mut h = start("list");
    expect(&mut h, "gained l true");
    play(&mut h, &[
        (ENTER, &["selection 2006 one 0 0 true"]),
        (DOWN, &["current 2013 two 1 0 true"]),
        (ENTER, &["selection 2007 two 1 1 true"]),
        (UP, &["current 2012 one 0 1 true"]),
        (ENTER, &["selection 2007 one 0 1 true"]),
        (UP, &[]),
        (RIGHT, &["selection 2018 - 0 1 false", "lost l", "gained next true"]),
    ]);
    call(&mut h, "program");
    assert_eq!(
        h.captured().lines().collect::<Vec<_>>(),
        [
            "current 2011 three 2 1 false",
            "selection 2008 two 2 2 false",
            "indices 0,1 same false bad false",
            "removed one 1 three 1",
            "selection 2010 - 1 0 false",
            "empty -1 0 true true",
            "no item 0",
        ]
    );
}

#[test]
fn a_range_is_adjusted_along_its_orientation() {
    let mut h = start("range");
    expect(&mut h, "range false true 9");
    expect(&mut h, "gained r true");
    play(&mut h, &[
        (UP, &["key r 38"]),
        (ENTER, &["value 2000 3 true"]),
        (UP, &["value 2002 5 true"]),
        (PAGE_UP, &["value 2003 0 true"]),
        (PAGE_DOWN, &["value 2004 5 true"]),
        (DOWN, &["value 2001 3 true"]),
        (ENTER, &["value 2005 3 false"]),
    ]);
}

#[test]
fn disabling_a_widget_ends_its_mode() {
    for (mode, focused, started, ended) in [
        ("entry", "gained e true", "text 2019 [5] 1 true", "text 2022 [5] 1 false"),
        ("list", "gained l true", "selection 2006 one 0 0 true", "selection 2018 - 0 0 false"),
        ("range", "gained r true", "value 2000 3 true", "value 2005 3 false"),
    ] {
        let mut h = start(mode);
        expect(&mut h, focused);
        play(&mut h, &[(ENTER, &[started])]);
        call(&mut h, "disable");
        assert_eq!(h.captured().trim_end(), ended, "{mode}");
        call(&mut h, "disable");
        assert_eq!(h.captured(), "", "{mode}");
    }
}

#[test]
fn an_animation_plays_there_and_back_once() {
    let mut h = start("animation");
    for line in ["frame 1 after 0", "frame 2 after 1", "frame 1 after 2", "frame 0 after 1"] {
        expect(&mut h, line);
    }
    // The timer notices the end one step after the last picture.
    let deadline = Instant::now() + driver::WAIT;
    while h.captured() != "animated false 0\n" {
        assert!(Instant::now() < deadline, "still running: {}", h.captured());
        call(&mut h, "reportAnimation");
        h.wait_for(|_| false, Duration::from_millis(5));
    }
    call(&mut h, "showAnimation");
    expect(&mut h, "frame 2 after 0");
    expect_pixels(&mut h, &[(30, 30, BLUE)]);
}

/// All animations share a timer, which an exception from one of its tasks would end.
#[test]
fn a_look_that_throws_stops_no_other_animation() {
    let mut h = start("broken animation");
    let deadline = Instant::now() + driver::WAIT;
    let done = |out: &str| out.contains("frame 0 after 1") && out.matches("broken\n").count() > 2;
    while !done(&h.captured()) {
        assert!(Instant::now() < deadline, "stopped: {}", h.captured());
        h.wait_for(|_| false, Duration::from_millis(5));
    }
}

#[test]
fn event_ids_reach_their_process_methods() {
    let h = start("events");
    assert_eq!(
        h.captured().lines().collect::<Vec<_>>(),
        [
            "process action 1001",
            "process adjust 2002",
            "process item 2018",
            "process text 2028",
            "process focus 2029 38",
            "process focus 1005 -1",
            "rc true 404 true",
            "group 37,39,38,40,10",
            "container matte true",
            "matte 2",
            "ready",
        ]
    );
}
