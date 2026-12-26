//! Selecting streams, angles, rates, sounds and titles: which events each one sends.

mod fixture_disc;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::{BdjEvent, Navigator, Reg};
use bdj_platform::ClockPlayer;

const WATCHDOG: Duration = Duration::from_secs(60);
const PAUSED: i32 = 3;
const XLET: &str = "playback/StreamXlet";

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(
        "playback/StreamXlet",
        include_bytes!("classes/playback/StreamXlet.class").to_vec(),
    )]
}

fn spec(mode: &str) -> AppSpec {
    AppSpec {
        oid: 0x1234,
        aid: 0x5678,
        xlet_class: XLET.to_string(),
        home: "/bd/home".to_string(),
        args: vec![mode.to_string()],
        scope: None,
    }
}

fn pump(h: &mut Harness, nav: &Arc<Mutex<ClockPlayer>>, ms: u64) {
    nav.lock().expect("navigator lock poisoned").advance(ms);
    bdj_platform::playback::drain_emissions(&mut h.machine, &h.session, &(nav.clone() as Arc<Mutex<dyn Navigator + Send>>));
}

fn ring(h: &mut Harness) -> Vec<(BdjEvent, i32)> {
    h.session
        .drain_media_events()
        .into_iter()
        .map(|r| (r.event, r.param))
        .collect()
}

/// A world whose xlet has finished its mode.
struct World {
    h: Harness,
    nav: Arc<Mutex<ClockPlayer>>,
}

fn world(mode: &str) -> World {
    let nav: Arc<Mutex<ClockPlayer>> = Arc::new(Mutex::new(fixture_disc::disc_player()));
    let mut h = Harness::new(fixture_classes());
    let _handle = h.open(nav.clone());
    let ctx = h.load_app(&spec(mode));
    h.init_app(ctx);
    assert!(
        h.wait_state(ctx, PAUSED, WATCHDOG),
        "init did not reach PAUSED"
    );
    h.start_app_with_args(ctx, &[mode]);
    assert!(
        h.wait_for(|h| h.captured().lines().any(|l| l == "done"), WATCHDOG),
        "the {mode} mode never finished; captured:\n{}",
        h.captured()
    );
    World { h, nav }
}

#[test]
fn stream_selection_emits_the_reference_shapes() {
    let mut w = world("streams");
    // The xlet writes PSR 1 and PSR 14 twice with the same value; only a change sends an event.
    assert_eq!(
        ring(&mut w.h),
        vec![
            (BdjEvent::AudioStream, 3),
            (BdjEvent::Subtitle, 2),
            (BdjEvent::SecondaryStream, 1),
        ],
        "the stream registers' change-path emissions (parameter = the new value)"
    );
    let lines = w.h.captured().lines().map(|l| l.to_string()).collect::<Vec<_>>();
    assert!(lines.contains(&"regs:3,2,1".to_string()), "lines: {lines:?}");
}

#[test]
fn angle_wire_is_the_1_based_java_value() {
    let mut w = world("angle");
    // Java counts angles from 1, and so do PSR 3 and the event. Angles 0 and 10 are ignored without
    // an event.
    assert_eq!(
        ring(&mut w.h),
        vec![
            (BdjEvent::Playlist, 800),
            (BdjEvent::Angle, 1),
            (BdjEvent::Playitem, 0),
            (BdjEvent::Pts, 0),
            (BdjEvent::Seek, 0),
            (BdjEvent::Chapter, 1),
            (BdjEvent::Angle, 2),
            (BdjEvent::Angle, 1),
        ],
        "open, selectAngle(2) → Angle(2), selectAngle(1) → Angle(1)"
    );
    assert_eq!(
        w.nav
            .lock()
            .expect("navigator lock poisoned")
            .read_reg(Reg::Psr, 3),
        1,
        "the final select settled internal 0 → PSR 1"
    );
    let lines = w.h.captured().lines().map(|l| l.to_string()).collect::<Vec<_>>();
    assert_eq!(
        lines
            .iter()
            .filter(|l| l.starts_with("angle") || l.starts_with("after"))
            .cloned()
            .collect::<Vec<_>>(),
        vec![
            "angle0=1".to_string(),
            "angle2=2".to_string(),
            "after0=2".to_string(),
            "after10=2".to_string(),
            "angle1=1".to_string(),
        ],
        "getCurrentAngle reads the PSR (1-based) through every leg"
    );
}

#[test]
fn a_rate_change_reaches_the_player_and_scales_its_clock() {
    let mut w = world("rate");
    let _ = ring(&mut w.h);
    pump(&mut w.h, &w.nav, 250);
    assert_eq!(ring(&mut w.h), [(BdjEvent::Pts, 22_500)], "250 ms at rate 2");
    assert!(
        w.h.wait_for(|h| h.captured().contains("evt:RateChangeEvent"), WATCHDOG),
        "captured:\n{}",
        w.h.captured()
    );
}

#[test]
fn sound_route_completes_end_of_media() {
    let mut w = world("sound");
    assert!(
        w.h.wait_for(|h| h.captured().contains("evt:EndOfMediaEvent"), WATCHDOG),
        "the sound never ended; captured:\n{}",
        w.h.captured()
    );
    let lines = w.h.captured().lines().map(|l| l.to_string()).collect::<Vec<_>>();
    assert!(lines.contains(&"sound-started".to_string()), "lines: {lines:?}");
    assert!(
        !lines.contains(&"caught:runtime".to_string()),
        "the sound start must not fault: {lines:?}"
    );
}

#[test]
fn test_disc_selection_raises_the_playlists() {
    let mut w = world("disc");
    let all = ring(&mut w.h);
    let mut expected = vec![
        (BdjEvent::Playlist, 800),
        (BdjEvent::Angle, 1),
        (BdjEvent::Playitem, 0),
        (BdjEvent::Pts, 0),
        (BdjEvent::Seek, 0),
        (BdjEvent::Chapter, 1),
    ];
    for playlist in 250..=254 {
        expected.extend_from_slice(&[
            (BdjEvent::Playlist, playlist),
            (BdjEvent::Angle, 1),
            (BdjEvent::Playitem, 0),
            (BdjEvent::Pts, 0),
            (BdjEvent::Seek, 0),
        ]);
    }
    assert_eq!(
        all, expected,
        "select Play → 00800, each extra → its playlist (the backend's family)"
    );
    let lines = w.h.captured().lines().map(|l| l.to_string()).collect::<Vec<_>>();
    for i in 0..=5 {
        assert!(
            lines.contains(&format!("sel:{i}")),
            "the select leg {i} completed: {lines:?}"
        );
    }
    assert!(
        !lines.contains(&"caught:runtime".to_string()),
        "no select faulted: {lines:?}"
    );
}