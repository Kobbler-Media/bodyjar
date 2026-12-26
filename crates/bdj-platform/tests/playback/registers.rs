//! Player registers as applications use them: masked and refused writes, and the events they send.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::{BdjEvent, Navigator, Reg};
use bdj_platform::ClockPlayer;
use bdj_platform::session::MediaRecord;
use bdj_vm::mem::JRef;

/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

/// `org.dvb.application.AppProxy` state.
const PAUSED: i32 = 3;

const XLET: &str = "playback/RegisterXlet";

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        ("playback/RegisterXlet", include_bytes!("classes/playback/RegisterXlet.class").to_vec()),
        ("playback/RegisterXlet$1", include_bytes!("classes/playback/RegisterXlet$1.class").to_vec()),
        ("playback/RegisterXlet$2", include_bytes!("classes/playback/RegisterXlet$2.class").to_vec()),
    ]
}

fn spec() -> AppSpec {
    AppSpec {
        oid: 0x1234,
        aid: 0x5678,
        xlet_class: XLET.to_string(),
        home: "/bd/home".to_string(),
        args: vec![],
        scope: None,
    }
}

fn start_mode(h: &mut Harness, mode: &str) -> JRef {
    let ctx = h.load_app(&spec());
    h.init_app(ctx);
    assert!(h.wait_state(ctx, PAUSED, WATCHDOG), "init did not reach PAUSED");
    h.start_app_with_args(ctx, &[mode]);
    ctx
}

#[test]
fn masked_and_refused_writes_settle() {
    let mut n = ClockPlayer::default();
    assert_eq!(n.write_reg(Reg::Psr, 2, 0x1000, 0xffff), 0x0fff_1000);
    assert_eq!(n.write_reg(Reg::Psr, 2, i32::MIN, 0x0fff), 0x0fff_1000, "bits outside the mask stay");
    assert_eq!(n.take_emissions(), [(BdjEvent::Subtitle, 0x0fff_1000)], "only the change is an event");
    assert_eq!(n.write_reg(Reg::Psr, 13, 0, u32::MAX), 0xff, "a player setting");
    assert_eq!(n.write_reg(Reg::Gpr, 10, 0x1234, 0), 0x1234, "the mask is for PSRs");
    for num in [-1, 128] {
        assert_eq!(n.write_reg(Reg::Psr, num, 1, u32::MAX), -1, "PSR {num}");
    }
    for num in [-1, 4096] {
        assert_eq!(n.write_reg(Reg::Gpr, num, 1, u32::MAX), 0, "GPR {num}");
    }
}

#[test]
fn psr102_fanout_without_injection() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(ClockPlayer::default()));
    let handle = h.open(nav);
    let ctx = start_mode(&mut h, "psr102");
    assert!(
        h.wait_for(|h| h.captured().contains("after"), WATCHDOG),
        "setPSR never returned; captured:\n{}",
        h.captured()
    );
    let out = h.captured();
    assert!(
        out.find("psr102:77").is_some_and(|heard| heard < out.find("after").unwrap()),
        "the listener must hear 77 before setPSR returns; captured:\n{out}"
    );
    h.release_app(ctx);
    let _ = handle;
}

// The listener uses the registers itself, so the navigator lock must not be held while it runs.

#[test]
fn reentrant_fanout_no_deadlock() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(ClockPlayer::default()));
    let handle = h.open(nav);
    let ctx = start_mode(&mut h, "reentrant");
    assert!(
        h.wait_for(
            |h| h.captured().lines().any(|l| l == "after-fanout"),
            WATCHDOG
        ),
        "the re-entrant fan-out deadlocked or dropped; captured:\n{}",
        h.captured()
    );
    let lines: Vec<String> = h.captured().lines().map(|l| l.to_string()).collect();
    let re = lines.iter().position(|l| l == "re:77").expect("re:77");
    let psr4 = lines.iter().position(|l| l == "re-psr4=65535").expect("re-psr4");
    let after = lines.iter().position(|l| l == "after-fanout").expect("after-fanout");
    assert!(re < psr4 && psr4 < after, "the order must be re → re-psr4 → after-fanout: {lines:?}");
    let ring = h.session.drain_media_events();
    assert!(
        ring.contains(&MediaRecord { event: BdjEvent::Playitem, param: 5 }),
        "the nested PSR 7 write must emit Playitem: {ring:?}"
    );
    h.release_app(ctx);
    let _ = handle;
}

#[test]
fn mapped_registers_emit_through_the_seam() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(ClockPlayer::default()));
    let handle = h.open(nav);
    let ctx = start_mode(&mut h, "emit");
    assert!(
        h.wait_for(|h| h.captured().lines().any(|l| l == "done"), WATCHDOG),
        "the emit mode never finished; captured:\n{}",
        h.captured()
    );
    let ring = h.session.drain_media_events();
    assert_eq!(
        ring,
        vec![
            MediaRecord { event: BdjEvent::Playlist, param: 800 },
            MediaRecord { event: BdjEvent::Chapter, param: 2 },
            MediaRecord { event: BdjEvent::Pts, param: 1234 },
        ],
        "the emission table must ride the seam exactly (no unchanged-value \
         duplicate, no unmapped, no PSR 103)"
    );
    h.release_app(ctx);
    let _ = handle;
}