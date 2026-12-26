//! HAVi focus as an application launched from the disc sees it: which widgets take it, the event
//! ids and their order, and the interaction states left behind.
//!
//! CONFORMANCE-CELL: family-havi
//! SPEC-SOURCE: java.awt.event.FocusEvent ids, HAVi HState values, player_settings.h:153
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: awt/event.rs FOCUS_GAINED 1004 to 1006 reddens the focus lines
//! TICKET: whether players also give an HFocusListener the AWT ids 1004 and 1005

use bdj_platform::navigator::{NavCall, Reg};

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

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("family_havi.rs")).expect("header");
    assert_eq!(header.cell, "family-havi");
    for observable in ["lines", "navcalls", "media", "psr31"] {
        assert!(header.observes(observable), "{observable}");
    }
    assert!(!header.reds.is_empty());
    assert!(header.ticket.is_some(), "the cell names what is unchecked");
}

#[test]
fn focus_moves_lost_before_gained_and_marks_the_owner() {
    let launch = Family::Havi.launch();
    let want = [
        "hv:world:psr31:30200",
        "hv:traversable a=true b=true t=false",
        "hv:nofocus=true",
        "hv:gained a 1004",
        "hv:states 81 80 80",
        "hv:lost a 1005",
        "hv:gained b 1004",
        "hv:states 80 81 80",
        "hv:owner=true true false",
        "hv:move=true true",
        "hv:done",
    ];
    assert_eq!(launch.ch.result().lines, want);
}

#[test]
fn the_player_sees_only_the_launch_and_the_register_read() {
    let launch = Family::Havi.launch();
    let result = launch.ch.result();
    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        [NavCall::Bdjo { name: "00001".to_string() }, NavCall::ReadReg { kind: Reg::Psr, num: 31 }]
    );
    assert_eq!(result.psr31, 0x0003_0200);
    assert!(result.media_ring.is_empty(), "media: {:?}", result.media_ring);
}
