//! What a media player in Java hears of selects, seeks and the end, on a disc whose playlist 800 has
//! a mark at 1000 ms, where its second item starts, and one at the end.

mod fixture_disc;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::{BdjEvent, Navigator};
use bdj_platform::ClockPlayer;

const WATCHDOG: Duration = Duration::from_secs(60);
const PAUSED: i32 = 3;
const XLET: &str = "playback/PlaybackEngineXlet";

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(
        "playback/PlaybackEngineXlet",
        include_bytes!("classes/playback/PlaybackEngineXlet.class").to_vec(),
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

/// Events are sent once the navigator lock is released, because listeners may call the navigator.
fn drain(h: &mut Harness, nav: &Arc<Mutex<ClockPlayer>>) {
    bdj_platform::playback::drain_emissions(&mut h.machine, &h.session, &(nav.clone() as Arc<Mutex<dyn Navigator + Send>>));
}

fn pump(h: &mut Harness, nav: &Arc<Mutex<ClockPlayer>>, ms: u64) {
    nav.lock().expect("navigator lock poisoned").advance(ms);
    drain(h, nav);
}

fn ring(h: &mut Harness) -> Events {
    h.session
        .drain_media_events()
        .into_iter()
        .map(|r| (r.event, r.param))
        .collect()
}

/// A world whose xlet has finished its mode.
struct EngineWorld {
    h: Harness,
    nav: Arc<Mutex<ClockPlayer>>,
}

fn engine_world(mode: &str) -> EngineWorld {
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
        "the {mode} mode never finished; captured:\n{}\n{}",
        h.captured(),
        bdj_platform::lifecycle::failure_detail(&mut h.machine, &h.session, ctx)
    );
    EngineWorld { h, nav }
}

type Events = Vec<(BdjEvent, i32)>;

#[test]
fn a_seek_reaches_the_player() {
    let mut w = engine_world("engine");
    let lines = w.h.captured();
    assert!(lines.lines().any(|l| l == "evt:StartEvent"), "captured:\n{lines}");
    let _ = ring(&mut w.h);
    let settled = w.nav.lock().expect("navigator lock poisoned").seek(-1, 0, -1);
    drain(&mut w.h, &w.nav);
    assert_eq!(settled, 1000, "the mark's time");
    assert_eq!(
        ring(&mut w.h),
        [(BdjEvent::Playitem, 1), (BdjEvent::Pts, 45_000), (BdjEvent::Seek, 45_000)]
    );
    let heard = |h: &Harness| h.captured().lines().any(|l| l == "playitem:1");
    assert!(w.h.wait_for(heard, WATCHDOG), "captured:\n{}", w.h.captured());
}

#[test]
fn the_end_of_the_playlist_ends_the_media() {
    let mut w = engine_world("engine");
    let _ = ring(&mut w.h);
    pump(&mut w.h, &w.nav, 20_000);
    assert_eq!(
        ring(&mut w.h),
        [
            (BdjEvent::Playitem, 1),
            (BdjEvent::Pts, 495_000),
            (BdjEvent::Chapter, 2),
            (BdjEvent::Mark, 0),
            (BdjEvent::Mark, 1),
            (BdjEvent::EndOfPlaylist, 800),
        ]
    );
    let ended = |h: &Harness| h.captured().lines().any(|l| l == "evt:EndOfMediaEvent");
    assert!(w.h.wait_for(ended, WATCHDOG), "captured:\n{}", w.h.captured());
    pump(&mut w.h, &w.nav, 1000);
    assert!(ring(&mut w.h).is_empty(), "a finished playlist emits nothing more");
}

#[test]
fn eop_only_ends_the_player_whose_playlist_finished() {
    let mut w = engine_world("eopfanout");
    // Playlist 800's player lost the disc to 250's; it is still
    // registered, so it hears of 250's end and must ignore it.
    let _ = ring(&mut w.h);
    pump(&mut w.h, &w.nav, 20_000);
    assert_eq!(ring(&mut w.h).last(), Some(&(BdjEvent::EndOfPlaylist, 250)));

    assert!(
        w.h.wait_for(|h| h.captured().contains("evt:EndOfMediaEvent"), WATCHDOG),
        "captured:\n{}",
        w.h.captured()
    );
    let lines: Vec<String> = w.h.captured().lines().map(|l| l.to_string()).collect();
    assert_eq!(
        lines.iter().filter(|l| *l == "evt:StopEvent").count(),
        2,
        "800's player is stopped and deallocated; captured:\n{}",
        w.h.captured()
    );
    assert_eq!(
        lines.iter().filter(|l| *l == "evt:EndOfMediaEvent").count(),
        1,
        "playlist 800's player must not receive playlist 250's end; captured:\n{}",
        w.h.captured()
    );
}

#[test]
fn playlist_change_then_start_selects_once() {
    let mut w = engine_world("plccstart");
    let events = ring(&mut w.h);
    let playlist_events: Vec<i32> = events
        .iter()
        .filter_map(|(event, param)| {
            (*event == BdjEvent::Playlist).then_some(*param)
        })
        .collect();
    assert_eq!(
        playlist_events,
        vec![800, 250, 800],
        "each select+start must open once, and restart must use the NEW locator; events: {events:?}"
    );
    let lines: Vec<String> = w.h.captured().lines().map(|l| l.to_string()).collect();
    assert!(
        !lines.iter().any(|l| l.starts_with("caught:plcc:")),
        "the playlist-change/start fixture faulted: {lines:?}"
    );
}

#[test]
fn stop_reaches_the_title_context() {
    let mut w = engine_world("stopctx");
    assert_eq!(
        ring(&mut w.h),
        vec![
            (BdjEvent::Playlist, 800),
            (BdjEvent::Angle, 1),
            (BdjEvent::Playitem, 0),
            (BdjEvent::Pts, 0),
            (BdjEvent::Seek, 0),
            (BdjEvent::Chapter, 1),
        ],
        "select_title must resolve + select atomically"
    );
    assert!(
        w.h.session.title_context().is_some(),
        "the xlet's TitleContext select must be live"
    );
    // Mode 2 is stop.
    w.nav
        .lock()
        .expect("navigator lock poisoned")
        .select_rate(0.0, 2);
    drain(&mut w.h, &w.nav);
    assert!(
        w.h.session.title_context().is_none(),
        "the STOP path must stop the live TitleContext"
    );
}
