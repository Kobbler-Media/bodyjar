//! Host keys as an application launched from the disc hears them, sent through the player's entry
//! points.
//!
//! CONFORMANCE-CELL: family-keys
//! SPEC-SOURCE: libbluray keys.h, Libbluray.java key map, bluray.c (ROOT_MENU), java.awt.event ids
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: dvb/event.rs vk_from_param 2 to 51 reddens the typed line

use std::time::Duration;

use bdj_platform::navigator::{BdjEvent, NavCall, Reg};
use bdj_platform::session::MediaRecord;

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
use family_fixture::DiscLaunch;

const PRESSED: u32 = 0x8000_0000;
const TYPED: u32 = 0x4000_0000;
const RELEASED: u32 = 0x2000_0000;
const WATCHDOG: Duration = Duration::from_secs(60);
const OPENING: [&str; 3] = ["ky:world:psr31:30200", "ky:gained a 1004", "ky:done"];

fn key(launch: &mut DiscLaunch, param: u32) -> bool {
    let handle = launch.ch.handle;
    launch.ch.harness.process_event(handle, BdjEvent::VkKey, param as i32, &[]).unwrap()
}

fn expect_lines(launch: &mut DiscLaunch, want: &[&str]) {
    launch.ch.harness.wait_for(|h| h.captured().lines().count() >= want.len(), WATCHDOG);
    launch.ch.harness.wait_for(|_| false, Duration::from_millis(100));
    assert_eq!(launch.ch.harness.captured().lines().collect::<Vec<_>>(), want);
}

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("family_keys.rs")).expect("header");
    assert_eq!(header.cell, "family-keys");
    for observable in ["lines", "navcalls", "media", "psr31"] {
        assert!(header.observes(observable), "{observable}");
    }
    assert!(!header.reds.is_empty());
}

#[test]
fn keys_reach_the_focused_button() {
    let mut launch = Family::Keys.launch();
    let mut want = OPENING.to_vec();
    let steps: [(u32, &[&str]); 5] = [
        (PRESSED | RELEASED | 1, &["ky:key a 401 49", "ky:key a 402 49"]),
        (PRESSED | 13, &["ky:lost a 1005", "ky:gained b 1004"]),
        (PRESSED | 16, &["ky:action B"]),
        (TYPED | 2, &["ky:typed b 2"]),
        (PRESSED | 12, &["ky:lost b 1005", "ky:gained a 1004"]),
    ];
    for (param, lines) in steps {
        assert!(key(&mut launch, param), "{param:#x}");
        want.extend(lines);
        expect_lines(&mut launch, &want);
    }
}

#[test]
fn intercepted_and_unknown_keys_never_reach_the_xlet() {
    let mut launch = Family::Keys.launch();
    let handle = launch.ch.handle;
    assert!(!launch.ch.harness.user_input(handle, 10, &[]).unwrap(), "ROOT_MENU");
    assert!(!key(&mut launch, 100), "unknown");
    expect_lines(&mut launch, &OPENING);
    let log = launch.ch.harness.drain_log();
    for want in [["ROOT_MENU", "intercepted"], ["unknown key param", ""]] {
        assert!(log.iter().any(|l| want.iter().all(|w| l.msg.contains(w))), "{want:?} in {log:?}");
    }
}

#[test]
fn keys_stay_off_the_media_ring() {
    let mut launch = Family::Keys.launch();
    assert!(key(&mut launch, PRESSED | 1));
    let handle = launch.ch.handle;
    assert!(!launch.ch.harness.process_event(handle, BdjEvent::Playlist, 7, &[]).unwrap());
    let result = launch.ch.result();
    assert_eq!(result.media_ring, [MediaRecord { event: BdjEvent::Playlist, param: 7 }]);
    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        [NavCall::Bdjo { name: "00001".to_string() }, NavCall::ReadReg { kind: Reg::Psr, num: 31 }]
    );
    assert_eq!(result.psr31, 0x0003_0200);
}
