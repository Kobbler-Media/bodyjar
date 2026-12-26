//! An xlet lists a disc's titles, their playlists and item counts. Reading them must not touch the
//! playback registers.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::navigator::{NavCall, Navigator};
use bdj_platform::recording::RecordingNav;
use bdj_platform::session::MediaRecord;

#[path = "fixture_disc.rs"]
mod fixture_disc;

const WATCHDOG: Duration = Duration::from_secs(60);
const PAUSED: i32 = 3;

fn expected_lines() -> Vec<String> {
    let mut lines = vec!["init".to_string(), "start".to_string()];
    // Title 0 is the top menu and title 6 is first play.
    for (tnum, pl) in [(0, 800), (1, 250), (2, 251), (3, 252), (4, 253), (5, 254), (6, 800)] {
        lines.push(format!("svc{tnum}:Title"));
        lines.push(format!("title{tnum}:{pl}"));
        let items = if pl == 800 { 2 } else { 1 };
        lines.push(format!("pl:{pl}:items={items}"));
    }
    lines.push("done".to_string());
    lines
}

#[test]
fn metadata_xlet_reads_the_synthetic_disc() {
    let nav = Arc::new(Mutex::new(RecordingNav::new(fixture_disc::disc_player())));
    let mut h = Harness::new(fixture_disc::fixture_classes());
    let handle = h.open(nav.clone());
    let ctx = h.load_app(&fixture_disc::spec());
    h.init_app(ctx);
    assert!(
        h.wait_state(ctx, PAUSED, WATCHDOG),
        "init did not reach PAUSED"
    );
    h.start_app_with_args(ctx, &["titles"]);
    assert!(
        h.wait_for(
            |h| h.captured().lines().any(|l| l == "done"),
            WATCHDOG
        ),
        "the titles mode never finished; captured:\n{:?}",
        h.captured().lines().collect::<Vec<_>>()
    );

    let captured = h.captured().lines().map(|l| l.to_string()).collect::<Vec<_>>();
    assert_eq!(captured, expected_lines());

    let calls = nav.lock().expect("navigator lock poisoned").calls.clone();
    let mut expected_calls = Vec::new();
    for pl in [800, 250, 251, 252, 253, 254, 800] {
        expected_calls.push(NavCall::TitleInfos);
        expected_calls.push(NavCall::PlaylistInfo { playlist: pl });
    }
    assert_eq!(calls, expected_calls, "the seam's call sequence");

    let ring: Vec<MediaRecord> = h.session.drain_media_events();
    assert!(ring.is_empty(), "metadata reads emit nothing: {ring:?}");
    let _ = handle;
}

#[test]
fn backend_answers_come_from_the_structure() {
    let mut cp = fixture_disc::disc_player();
    let titles = cp.title_infos();
    assert_eq!(titles.len(), 7, "menu + five extras + first play");
    assert_eq!(titles[0].title_number, 0);
    assert_eq!(titles[0].playlists, vec![800], "the menu app spans 00800");
    for (i, pl) in [250, 251, 252, 253, 254].into_iter().enumerate() {
        assert_eq!(titles[i + 1].title_number, i as i32 + 1);
        assert_eq!(titles[i + 1].playlists, vec![pl], "extras span their playlist");
    }
    assert_eq!(titles[6].playlists, vec![800], "the first play rides last");

    let info = cp.playlist_info(800);
    assert_eq!(info.playlist, 800);
    assert_eq!(info.clip_count, 2, "00800 spans two play items");
    assert_eq!(info.mark_count, 2, "00800 carries two marks");
    let info = cp.playlist_info(250);
    assert_eq!((info.playlist, info.clip_count, info.mark_count), (250, 1, 1));

    let unknown = cp.playlist_info(999);
    assert_eq!(unknown.playlist, 0, "the zero contract (media.rs faults on it)");
    assert_eq!((unknown.clip_count, unknown.mark_count), (0, 0));

    let bdjo = cp.bdjo("00001").expect("the menu app's BDJO");
    assert_eq!(bdjo.name, "00001.bdjo");
    assert_eq!(bdjo.apps.len(), 1);
    assert_eq!(bdjo.apps[0].oid, 0x001C);
    assert_eq!(bdjo.apps[0].aid, 42);
    assert_eq!(bdjo.apps[0].xlet_class, fixture_disc::XLET);
    assert!(cp.bdjo("99999").is_none(), "an unknown BDJO is a clean None");

    let disc = fixture_disc::disc_structure();
    assert_eq!(
        disc.clip_names(800).map(Vec::as_slice),
        Some(["00800".to_string(), "00801".to_string()].as_slice())
    );
    assert_eq!(disc.playlist_numbers(), vec![250, 251, 252, 253, 254, 800]);
}

