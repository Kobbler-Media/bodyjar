use std::time::{Duration, Instant};

use crate::driver::{self, expect, expect_pixels, BLUE, GREEN, RED};
use crate::support::harness;

const XLET: &str = "awt/MatteXlet";

#[test]
fn mattes_fade_components_and_what_they_are_grouped_with() {
    let mut h = driver::start(harness(), XLET, "still");
    expect(&mut h, "unknown matte refused");
    expect_pixels(&mut h, &[
        (5, 5, 0x80FF_0000),
        // An image matte leaves what it does not cover opaque.
        (32, 2, RED),
        (41, 11, 0),
        (46, 16, RED),
        (62, 2, RED),
        // On its own the container fades, before and after its children.
        (2, 52, 0),
        (7, 57, BLUE),
        (12, 60, BLUE),
        // Grouped, everything does.
        (32, 52, 0),
        (37, 57, 0),
        (62, 52, RED),
        (67, 57, BLUE),
        (72, 60, GREEN),
    ]);
    driver::call(&mut h, XLET, "brighten");
    expect_pixels(&mut h, &[(5, 5, RED)]);
}

#[test]
fn effect_mattes_play_their_frames() {
    for mode in ["flat", "image"] {
        let mut h = driver::start(harness(), XLET, mode);
        assert!(h.captured().contains("defaults false 1 1 -1\n"), "{}", h.captured());
        expect_pixels(&mut h, &[(5, 5, RED)]);
        driver::call(&mut h, XLET, "play");
        expect(&mut h, "running true true");
        expect_pixels(&mut h, &[(5, 5, 0)]);
        // The timer notices the end one step after the last frame.
        let deadline = Instant::now() + driver::WAIT;
        while h.captured() != "animated false 2\n" {
            assert!(Instant::now() < deadline, "still running: {}", h.captured());
            driver::call(&mut h, XLET, "report");
            h.wait_for(|_| false, Duration::from_millis(5));
        }
        driver::call(&mut h, XLET, "back");
        expect_pixels(&mut h, &[(5, 5, RED)]);
        driver::call(&mut h, XLET, "take");
        expect_pixels(&mut h, &[(5, 5, RED)]);
    }
}
