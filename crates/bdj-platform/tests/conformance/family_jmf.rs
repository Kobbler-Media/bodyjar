//! JMF playback: the playlist a title selects, the rate and the end of media.
//!
//! CONFORMANCE-CELL: family-jmf
//! SPEC-SOURCE: libbluray bluray.c:3364 (register events)
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: clock_player.rs without the EndOfPlaylist event reddens the end of playlist check

use bdj_disc::PlayerProfile;
use bdj_platform::navigator::{BdjEvent, NavCall, Reg};

#[path = "disc_factory.rs"]
mod disc_factory;
#[path = "conformance_harness.rs"]
mod conformance_harness;
#[path = "expectations.rs"]
mod expectations;
#[path = "../playback/fixture_disc.rs"]
mod fixture_disc;
#[path = "../services/fixture.rs"]
mod family_fixture;

use family_fixture::Family;

const FAMILY: Family = Family::Jmf;

/// Only turns a hang into a failure.
const WATCHDOG: std::time::Duration = std::time::Duration::from_secs(60);

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("family_jmf.rs"))
        .expect("this file carries a valid CONFORMANCE header");
    assert_eq!(header.cell, "family-jmf");
    assert!(header.observes("lines") && header.observes("navcalls"));
    assert!(header.observes("media") && header.observes("psr31"));
    assert!(!header.reds.is_empty());
}

#[test]
fn selection_rides_the_disc_data() {
    let launch = FAMILY.launch(false);

    assert_eq!(launch.spec.oid, 0x001C, "the BDJO's org id, read back");
    assert_eq!(launch.spec.xlet_class, "services/JmfXlet");

    let result = launch.ch.result();

    // Realizing a realized player only posts the event again.
    let expected = vec![
        "jm:init".to_string(),
        "jm:start".to_string(),
        "jm:psr31:30200".to_string(),
        "jm:title0:800,".to_string(),
        "jm:extra1:250".to_string(),
        "jm:extra2:251".to_string(),
        "jm:extra3:252".to_string(),
        "jm:extra4:253".to_string(),
        "jm:extra5:254".to_string(),
        "jm:evt:RealizeCompleteEvent".to_string(),
        "jm:evt:PrefetchCompleteEvent".to_string(),
        "jm:evt:RealizeCompleteEvent".to_string(),
        "jm:evt:StartEvent".to_string(),
        "jm:state=600".to_string(),
        "jm:done".to_string(),
    ];
    assert_eq!(result.lines, expected, "captured:\n{:?}", result.lines);

    assert_eq!(
        result.titles,
        vec![
            (0, vec![800]),
            (1, vec![250]),
            (2, vec![251]),
            (3, vec![252]),
            (4, vec![253]),
            (5, vec![254]),
            (6, vec![800]),
        ],
        "titles: {:?}",
        result.titles
    );
    assert_eq!(result.bdjo_classes.len(), 6);
    assert_eq!(result.bdjo_classes[0], ("00001".to_string(), "services/JmfXlet".to_string()));

    assert_eq!(launch.ch.profile, PlayerProfile::Profile2);
    assert_eq!(result.psr31, 0x0003_0200);
    assert_eq!(launch.ch.read_psr(31), 0x0003_0200);

    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        vec![
            NavCall::Bdjo { name: "00001".to_string() },
            NavCall::ReadReg { kind: Reg::Psr, num: 31 },
            NavCall::TitleInfos,
            NavCall::TitleInfos,
            NavCall::TitleInfos,
            NavCall::TitleInfos,
            NavCall::TitleInfos,
            NavCall::TitleInfos,
            NavCall::PlaylistInfo { playlist: 800 },
            NavCall::SelectPlaylist { playlist: 800, playitem: -1, playmark: -1, time: 0 },
            NavCall::SelectRate { rate: 1.0, mode: 1 },
            NavCall::TellTime,
        ],
    );

    assert_eq!(
        result.media_ring.iter().map(|r| (r.event, r.param)).collect::<Vec<_>>(),
        vec![
            (BdjEvent::Playlist, 800),
            (BdjEvent::Angle, 1),
            (BdjEvent::Playitem, 0),
            (BdjEvent::Pts, 0),
            (BdjEvent::Seek, 0),
            (BdjEvent::Chapter, 1),
        ],
        "the select batch: {:?}",
        result.media_ring
    );
}

#[test]
fn the_end_of_the_playlist_ends_the_media() {
    let mut launch = FAMILY.launch(false);
    // Drops the events the launch queued.
    let _ = launch.ch.result();

    launch.ch.pump_clock(20_000);
    let end = launch.ch.result();
    assert_eq!(end.media_ring.last().map(|r| (r.event, r.param)), Some((BdjEvent::EndOfPlaylist, 800)));
    assert!(
        launch.ch.harness.wait_for(
            |h| h.captured().lines().any(|l| l == "jm:evt:EndOfMediaEvent"),
            WATCHDOG
        ),
        "the end-of-media line never arrived; captured: {:?}",
        eop_lines(&launch)
    );
    let lines = eop_lines(&launch);
    assert!(!lines.iter().any(|l| l == "jm:evt:StopEvent"), "the end is not a stop by request: {lines:?}");

    launch.ch.pump_clock(1_000);
    let idle = launch.ch.result();
    assert!(idle.media_ring.is_empty(), "a finished playlist emits nothing more");
}

fn eop_lines(launch: &family_fixture::DiscLaunch) -> Vec<String> {
    launch
        .ch
        .harness
        .captured()
        .lines()
        .map(|l| l.to_string())
        .collect()
}