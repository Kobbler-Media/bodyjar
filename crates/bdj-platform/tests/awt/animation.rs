use std::time::Duration;

use crate::driver::{call, expect, expect_pixels, launch, pixel, BLUE, GREEN, RED, WAIT};
use crate::support::harness;

const XLET: &str = "awt/AnimationXlet";

#[test]
fn a_one_shot_plays_once_and_leaves_its_last_image() {
    let mut h = harness();
    launch(&mut h, XLET, "once", 2);
    for line in ["root true", "size 8x8 50.0", "animated true", "done 2 4"] {
        expect(&mut h, line);
    }
    expect_pixels(&mut h, &[(10, 20, BLUE), (17, 27, BLUE), (18, 28, 0), (9, 20, 0)]);
}

#[test]
fn a_stopped_animation_draws_nothing_more() {
    let mut h = harness();
    launch(&mut h, XLET, "loop", 2);
    for colour in [RED, GREEN, BLUE, RED] {
        expect_pixels(&mut h, &[(1, 1, colour)]);
    }
    call(&mut h, XLET, "halt");
    expect(&mut h, "stopped false");
    let shown = pixel(&h, 1, 1);
    for _ in 0..6 {
        std::thread::sleep(Duration::from_millis(30));
        assert_eq!(pixel(&h, 1, 1), shown);
    }
    call(&mut h, XLET, "destroy");
    expect(&mut h, "destroyed");
}

#[test]
fn an_animation_ends_with_its_application() {
    let mut h = harness();
    let ctx = launch(&mut h, XLET, "loop", 2);
    h.release_app(ctx);
    let threads = |h: &bdj_platform::harness::Harness| h.live_threads_in("1.2");
    assert!(h.wait_for(|h| threads(h) == 0, WAIT), "{} left", threads(&h));
}

#[test]
fn drawn_frames_appear_in_order_over_the_previous_picture() {
    let mut h = harness();
    launch(&mut h, XLET, "sync", 2);
    for line in ["no time yet", "wrong frame", "first true", "ten frames 400000000"] {
        expect(&mut h, line);
    }
    expect_pixels(&mut h, &[(31, 1, RED), (35, 1, GREEN), (39, 1, 0)]);
}

#[test]
fn a_subclass_is_painted_every_frame() {
    let mut h = harness();
    launch(&mut h, XLET, "custom", 2);
    expect(&mut h, "painted true");
    expect_pixels(&mut h, &[(51, 51, BLUE), (57, 57, 0)]);
}

#[test]
fn bad_arguments_are_refused_and_parameters_copied() {
    let mut h = harness();
    launch(&mut h, XLET, "arguments", 2);
    let iae = "java.lang.IllegalArgumentException";
    let npe = "java.lang.NullPointerException";
    let refused = [
        ("mode", iae), ("empty", iae), ("hole", npe), ("null", npe), ("size", npe),
        ("scale", iae), ("repeats", iae), ("negative", iae),
    ];
    expect(&mut h, "fine accepted");
    for (what, why) in refused {
        expect(&mut h, &format!("{what} {why}"));
    }
    for line in [
        "rate false 25.0",
        "copied 1 AnimationParameters [faaTimer=null, lockedToVideo=false, repeatCount=[1, 2, 3], \
         scaleFactor=1, threadPriority=5]",
        "timer FrameAccurateAnimationTimer [StartTime=1, StopTime=2]",
        "empty window",
    ] {
        expect(&mut h, line);
    }
}
