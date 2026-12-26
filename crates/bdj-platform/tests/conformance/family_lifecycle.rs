//! Lifecycle commands as an application launched from the disc sees them.
//!
//! CONFORMANCE-CELL: family-lifecycle
//! SPEC-SOURCE: libbluray DiscManager.java:31-37, player_settings.h:153
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: lifecycle.rs resume posting "pause" reddens the second start line
//! TICKET: libbluray's DiscManager is a singleton, this engine makes one per call

use bdj_disc::PlayerProfile;

use bdj_platform::navigator::{BdjEvent, NavCall, Reg};
use bdj_platform::permissions::PERMISSION_LOGGER;
use bdj_platform::session::LogLine;

#[path = "disc_factory.rs"]
mod disc_factory;
#[path = "conformance_harness.rs"]
mod conformance_harness;
#[path = "expectations.rs"]
mod expectations;
#[path = "../playback/fixture_disc.rs"]
mod fixture_disc;
#[path = "../menus/fixture.rs"]
mod family_fixture;

use family_fixture::Family;

const FAMILY: Family = Family::Lifecycle;

const STARTED: i32 = 0;
const PAUSED: i32 = 3;

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("family_lifecycle.rs"))
        .expect("this file carries a valid CONFORMANCE header");
    assert_eq!(header.cell, "family-lifecycle");
    assert!(header.observes("lines") && header.observes("navcalls"));
    assert!(header.observes("media") && header.observes("psr31"));
    assert!(header.ticket.is_some(), "the cell names what is unchecked");
    assert!(!header.reds.is_empty());
}

#[test]
fn disc_launch_identity_rides_the_disc_record() {
    let launch = FAMILY.launch();

    assert_eq!(
        launch.ch.disc_app("00001"),
        Some((0x001C, 1, "menus/LifecycleXlet".to_string())),
        "the disc's BDJO inventory reads back its app identity"
    );
    assert_eq!(
        (launch.spec.oid, launch.spec.aid, launch.spec.xlet_class.as_str()),
        (0x001C, 1, "menus/LifecycleXlet")
    );
    assert_eq!(launch.spec.home, "/bd/home");

    assert_eq!(launch.ch.profile, PlayerProfile::Profile2);
    assert_eq!(launch.ch.result().psr31, 0x0003_0200);

    let lines: Vec<LogLine> = launch
        .ch
        .harness
        .drain_log()
        .into_iter()
        .filter(|l| l.name == PERMISSION_LOGGER)
        .collect();
    let derived: Vec<&LogLine> = lines
        .iter()
        .filter(|l| l.msg.starts_with("policy derived:"))
        .collect();
    assert_eq!(derived.len(), 1, "ring: {lines:?}");
    assert_eq!(
        derived[0].msg,
        "policy derived: family 2, status Unsigned, prf 0, gated 4, \
         network no, /LOCAL yes, /PERSISTENT yes \
         (0000001c.00000001 menus/LifecycleXlet)"
    );
    assert_eq!(derived[0].level, "info");

    let _ = launch.ctx;
}

/// Resume calls `startXlet` again, so start is printed twice.
#[test]
fn lifecycle_order_lines() {
    let launch = FAMILY.launch();
    let (mut ch, ctx) = (launch.ch, launch.ctx);

    ch.harness.start_app(ctx);
    assert!(ch.harness.wait_state(ctx, STARTED, WATCHDOG));
    ch.harness.pause_app(ctx);
    assert!(ch.harness.wait_state(ctx, PAUSED, WATCHDOG));
    ch.harness.resume_app(ctx);
    assert!(ch.harness.wait_state(ctx, STARTED, WATCHDOG));
    ch.harness.release_app(ctx);

    // libbluray shares one DiscManager; this engine makes a new one per call.
    let expected = vec![
        "lc:init".to_string(),
        "lc:world:psr31:30200".to_string(),
        "dm:singleton:false".to_string(),
        "dm:disc:object".to_string(),
        "lc:done".to_string(),
        "lc:start".to_string(),
        "lc:pause".to_string(),
        "lc:start".to_string(),
        "lc:destroy force=true".to_string(),
    ];
    let result = ch.result();
    assert_eq!(result.lines, expected, "lifecycle order wrong");
}

#[test]
fn disc_manager_intake_pin() {
    let launch = FAMILY.launch();
    let result = launch.ch.result();
    assert!(
        result.lines.contains(&"dm:singleton:false".to_string()),
        "the recorded fresh-per-call divergence: {:?}",
        result.lines
    );
    assert!(
        result.lines.contains(&"dm:disc:object".to_string()),
        "the inserted disc: {:?}",
        result.lines
    );
}

#[test]
fn world_register_channel() {
    let launch = FAMILY.launch();
    let result = launch.ch.result();
    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        vec![
            NavCall::Bdjo { name: "00001".to_string() },
            NavCall::ReadReg { kind: Reg::Psr, num: 31 },
        ],
        "the seam's call sequence"
    );
    assert_eq!(result.psr31, 0x0003_0200);
    assert_eq!(launch.ch.read_psr(31), 0x0003_0200);
}

/// Events are queued even with no player to take them. Lifecycle changes never are.
#[test]
fn media_ring_carries_player_manager_codes_only() {
    let launch = FAMILY.launch();
    let mut ch = launch.ch;
    let handle = ch.handle;

    assert!(
        !ch.harness.process_event(handle, BdjEvent::Playlist, 7, &[]).unwrap(),
        "the playerless onEvent routes false"
    );
    assert!(
        !ch.harness.process_event(handle, BdjEvent::Mark, 4242, &[]).unwrap()
    );
    ch.harness.pause_app(launch.ctx);
    assert!(ch.harness.wait_state(launch.ctx, PAUSED, WATCHDOG));
    let ring = ch.harness.session.drain_media_events();
    assert_eq!(
        ring,
        vec![
            bdj_platform::session::MediaRecord { event: BdjEvent::Playlist, param: 7 },
            bdj_platform::session::MediaRecord { event: BdjEvent::Mark, param: 4242 },
        ],
        "the ring's routing is wrong (order or param)"
    );
}

/// Only turns a hang into a failure.
const WATCHDOG: std::time::Duration = std::time::Duration::from_secs(60);