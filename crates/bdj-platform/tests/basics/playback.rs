//! Playback through JMF, the title context and the registers, checked against the calls the mock
//! navigator recorded.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::{BdjEvent, NavCall, PlaylistInfoData, Reg, TitleInfoData};
use bdj_platform::session::CtxRecord;
use bdj_platform::MockNavigator;
use bdj_vm::mem::JRef;

/// `org.dvb.application.AppProxy` states.
const STARTED: i32 = 0;
const PAUSED: i32 = 3;

const XLET: &str = "basics/PlaybackXlet";
const TIMER_XLET: &str = "basics/TimerXlet";

/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (
            "basics/PlaybackXlet",
            include_bytes!("classes/basics/PlaybackXlet.class").to_vec(),
        ),
        (
            "basics/PlaybackXlet$1",
            include_bytes!("classes/basics/PlaybackXlet$1.class").to_vec(),
        ),
        (
            "basics/TimerXlet",
            include_bytes!("classes/basics/TimerXlet.class").to_vec(),
        ),
    ]
}

fn spec(xlet: &str, oid: u32, aid: u32) -> AppSpec {
    AppSpec {
        oid,
        aid,
        xlet_class: xlet.to_string(),
        home: "/bd/home".to_string(),
        args: vec![],
        scope: None,
    }
}

/// Title 0 has playlist 0 with one clip, and playlist 1 with two clips and a mark.
fn disc() -> MockNavigator {
    let mut m = MockNavigator::new();
    m.titles.push(TitleInfoData {
        title_number: 0,
        playlists: vec![0, 1],
    });
    m.playlists.insert(
        0,
        PlaylistInfoData {
            playlist: 0,
            clip_count: 1,
            mark_count: 0,
        },
    );
    m.playlists.insert(
        1,
        PlaylistInfoData {
            playlist: 1,
            clip_count: 2,
            mark_count: 1,
        },
    );
    m.select_ok = true;
    m
}

fn start_mode(h: &mut Harness, xlet: &str, mode: &str) -> JRef {
    let ctx = h.load_app(&spec(xlet, 0x1234, 0x5678));
    h.init_app(ctx);
    assert!(
        h.wait_state(ctx, PAUSED, WATCHDOG),
        "init did not reach PAUSED"
    );
    h.start_app_with_args(ctx, &[mode]);
    assert!(
        h.wait_state(ctx, STARTED, WATCHDOG),
        "start did not reach STARTED"
    );
    ctx
}

fn wait_line(h: &mut Harness, line: &str) -> bool {
    h.wait_for(
        |h| h.captured().lines().any(|l| l == line),
        WATCHDOG,
    )
}

fn assert_lines(h: &Harness, want: &[&str]) {
    let mut got: Vec<String> = h
        .captured()
        .lines()
        .map(|l| l.to_string())
        .collect();
    // The fixture prints on its own thread before it reaches STARTED, so all its lines are there.
    assert_eq!(
        got,
        want.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        "captured lines wrong"
    );
    got.clear();
}

#[test]
fn metadata_read() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, XLET, "metadata");
    assert_lines(
        &h,
        &[
            "init",
            "start",
            "svc:Title",
            "loc=bd://0",
            "playlists=2",
            "pl:0:items=1",
            "pl:1:items=2",
            "done",
        ],
    );
    let calls = nav.lock().unwrap().calls.clone();
    assert!(
        calls.contains(&NavCall::TitleInfos),
        "getPlayLists must read title_infos: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::PlaylistInfo { playlist: 0 }),
        "playlist 0's items must read playlist_info: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::PlaylistInfo { playlist: 1 }),
        "playlist 1's items must read playlist_info: {calls:?}"
    );
    h.release_app(ctx);
    let _ = handle;
}

#[test]
fn player_lifecycle_seek_uo_and_rate() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    bdj_platform::dispatch::set_uo_mask(&h.session, handle, true, true).unwrap();
    let ctx = start_mode(&mut h, XLET, "play");
    assert!(wait_line(&mut h, "evt:ControllerClosedEvent"), "captured:\n{}", h.captured());
    // Events come on the media queue, the other lines on the xlet's thread.
    let captured = h.captured();
    let (events, lines): (Vec<&str>, Vec<&str>) = captured.lines().partition(|l| l.starts_with("evt:"));
    assert_eq!(lines, ["init", "start", "state=600", "uo-len=64,uo-true=2", "done"]);
    assert_eq!(
        events,
        [
            "evt:other", // Unrealized to Realized
            "evt:RealizeCompleteEvent",
            "evt:other", // Realized to Prefetched
            "evt:PrefetchCompleteEvent",
            "evt:RealizeCompleteEvent",
            "evt:StartEvent",
            "evt:RateChangeEvent",
            "evt:StopEvent",
            "evt:StopEvent", // the deallocation
            "evt:ControllerClosedEvent",
        ],
    );
    let calls = nav.lock().unwrap().calls.clone();
    assert!(
        calls.contains(&NavCall::SelectPlaylist {
            playlist: 1,
            playitem: -1,
            playmark: -1,
            time: 0,
        }),
        "start must select_playlist(1): {calls:?}"
    );
    assert!(
        calls.iter().any(|c| matches!(
            c,
            NavCall::Seek {
                playitem: 0,
                playmark: -1,
                time: -1
            }
        )),
        "skipToPlayItem must seek: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::SetUoMask {
            menu_call: true,
            title_search: true
        }),
        "the dispatch seam must set_uo_mask: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::GetUoMask),
        "getMaskedUOTable must read the mask: {calls:?}"
    );
    let starting = NavCall::SelectRate { rate: 1.0, mode: 1 };
    assert!(calls.contains(&starting), "start must set the clock going: {calls:?}");
    let last_select = calls
        .iter()
        .rev()
        .find(|c| matches!(c, NavCall::SelectPlaylist { .. }));
    assert!(
        matches!(last_select, Some(NavCall::SelectPlaylist { playlist: -1, .. })),
        "a closed player must stop its playlist: {calls:?}"
    );
    assert!(
        calls.iter().any(|c| matches!(
            c,
            NavCall::SelectRate { rate, mode: 0 } if *rate == 2.0
        )),
        "setRate must select_rate: {calls:?}"
    );
    assert!(
        !h.process_event(handle, BdjEvent::Playlist, 0, &[]).unwrap(),
        "a closed player must not take the media route"
    );
    h.release_app(ctx);
}

#[test]
fn regs_roundtrip_and_status_listener() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, XLET, "regs");
    assert_lines(
        &h,
        &[
            "init",
            "start",
            "gpr=4660",
            "psr=7",
            "status=42",
            "done",
        ],
    );
    let calls = nav.lock().unwrap().calls.clone();
    let mask = u32::MAX;
    assert!(
        calls.contains(&NavCall::WriteReg {
            kind: Reg::Gpr,
            num: 10,
            value: 0x1234,
            mask
        }),
        "setGPR must write_reg: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::ReadReg {
            kind: Reg::Gpr,
            num: 10
        }),
        "getGPR must read_reg: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::WriteReg {
            kind: Reg::Psr,
            num: 4,
            value: 7,
            mask
        }),
        "setPSR must write_reg: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::ReadReg {
            kind: Reg::Psr,
            num: 104
        }),
        "Status.get must read PSR 104: {calls:?}"
    );
    assert!(
        h.process_event(handle, BdjEvent::Psr102, 77, &[]).unwrap(),
        "PSR102 routes true"
    );
    assert!(
        wait_line(&mut h, "psr102:77"),
        "the StatusListener never received 77; captured:\n{}",
        h.captured()
    );
    h.release_app(ctx);
}

#[test]
fn a_player_for_a_missing_playlist_reports_an_error() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, XLET, "badpl");
    assert!(wait_line(&mut h, "evt:ControllerErrorEvent"), "captured:\n{}", h.captured());
    let lines: Vec<String> = h.captured().lines().filter(|l| !l.starts_with("evt:")).map(String::from).collect();
    assert_eq!(lines, ["init", "start", "playing=false", "done"]);
    let calls = nav.lock().unwrap().calls.clone();
    assert!(
        calls.contains(&NavCall::PlaylistInfo { playlist: 9 }),
        "the validity check must read playlist_info(9): {calls:?}"
    );
    let _ = handle;
    h.release_app(ctx);
}

#[test]
fn title_context_and_stop_rewire() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, XLET, "title");
    assert_lines(
        &h,
        &[
            "init",
            "start",
            "tc:true",
            "svc:true",
            "done",
        ],
    );
    let calls = nav.lock().unwrap().calls.clone();
    assert!(
        calls.contains(&NavCall::SelectTitle { title: 0 }),
        "select(bd://0) must select_title(0): {calls:?}"
    );
    assert!(
        h.process_event(handle, BdjEvent::Stop, 0, &[]).unwrap(),
        "STOP with a live title context routes true"
    );
    // Without a title context, stopping does nothing and still succeeds.
    assert!(
        h.process_event(handle, BdjEvent::Stop, 0, &[]).unwrap(),
        "STOP with no title context routes the no-op true"
    );
    assert!(
        h.session.drain_media_events().is_empty(),
        "STOP must not ride the media ring"
    );
    h.release_app(ctx);
}

#[test]
fn a_timer_ends_with_its_application() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let _handle = h.open(nav);
    let group = CtxRecord::group_name_for(0x1234, 0x5678);

    let mut roots = None;
    for cycle in 0..3 {
        let ctx = h.load_app(&spec(TIMER_XLET, 0x1234, 0x5678));
        h.init_app(ctx);
        assert!(
            h.wait_state(ctx, PAUSED, WATCHDOG),
            "cycle {cycle}: init did not reach PAUSED"
        );
        h.start_app_with_args(ctx, &[]);
        assert!(
            h.wait_state(ctx, STARTED, WATCHDOG),
            "cycle {cycle}: start did not reach STARTED"
        );
        h.notify_destroyed(ctx);
        h.release_app(ctx);
        assert!(
            h.wait_for(|h| h.live_threads_in(&group) == 0, WATCHDOG),
            "cycle {cycle}: threads outlived the release"
        );
        assert_eq!(*roots.get_or_insert(h.session.root_count()), h.session.root_count(), "cycle {cycle}");
        h.clear_captured();
    }
}