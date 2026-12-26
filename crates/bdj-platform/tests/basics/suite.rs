//! A short run of each main area in one process, and the stub classes: all of them load, and
//! calling one that does nothing useful throws `UnsupportedOperationException`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::{BdjEvent, NavCall, PlaylistInfoData, TitleInfoData};
use bdj_platform::stubs::{Family, Touch};
use bdj_platform::MockNavigator;
use bdj_graphics::{DirtyRect, PlaneView};
use bdj_platform::Surface;
use bdj_vm::mem::JRef;
use bdj_vm::{Value, VmError};

const STARTED: i32 = 0;
const PAUSED: i32 = 3;
const WATCHDOG: Duration = Duration::from_secs(60);

const VK_DOWN: i32 = 40;
const VK_ENTER: i32 = 10;

fn all_classes() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = vec![
        (
            "basics/LifecycleXlet",
            include_bytes!("classes/basics/LifecycleXlet.class").to_vec(),
        ),
        (
            "basics/LifecycleXlet$1",
            include_bytes!("classes/basics/LifecycleXlet$1.class").to_vec(),
        ),
        (
            "basics/LifecycleXlet$2",
            include_bytes!("classes/basics/LifecycleXlet$2.class").to_vec(),
        ),
        (
            "basics/EventXlet",
            include_bytes!("classes/basics/EventXlet.class").to_vec(),
        ),
        (
            "basics/EventXlet$1",
            include_bytes!("classes/basics/EventXlet$1.class").to_vec(),
        ),
        (
            "basics/PlaybackXlet",
            include_bytes!("classes/basics/PlaybackXlet.class").to_vec(),
        ),
        (
            "basics/PlaybackXlet$1",
            include_bytes!("classes/basics/PlaybackXlet$1.class").to_vec(),
        ),
        (
            "basics/MenuXlet",
            include_bytes!("classes/basics/MenuXlet.class").to_vec(),
        ),
        (
            "basics/MenuXlet$Act",
            include_bytes!("classes/basics/MenuXlet$Act.class").to_vec(),
        ),
        (
            "basics/MenuXlet$KeyRep",
            include_bytes!("classes/basics/MenuXlet$KeyRep.class").to_vec(),
        ),
        (
            "basics/MenuXlet$Rep",
            include_bytes!("classes/basics/MenuXlet$Rep.class").to_vec(),
        ),
        (
            "basics/StorageXlet",
            include_bytes!("classes/basics/StorageXlet.class").to_vec(),
        ),
        (
            "basics/TimerXlet",
            include_bytes!("classes/basics/TimerXlet.class").to_vec(),
        ),
    ];
    out.push(("basics/LinkageProbe", bdj_platform::stubs::probe_bytes()));
    out
}

fn spec(xlet: &str, oid: u32, aid: u32, args: &[&str]) -> AppSpec {
    AppSpec {
        oid,
        aid,
        xlet_class: xlet.to_string(),
        home: "/bd/home".to_string(),
        args: args.iter().map(|s| s.to_string()).collect(),
        scope: None,
    }
}

fn has_line(h: &Harness, line: &str) -> bool {
    h.captured().lines().any(|l| l == line)
}

fn wait_line(h: &mut Harness, line: &str) {
    assert!(
        h.wait_for(|h| has_line(h, line), WATCHDOG),
        "line {:?} never arrived; captured:\n{}",
        line,
        h.captured()
    );
}

fn start_xlet(h: &mut Harness, s: &AppSpec) -> JRef {
    let args: Vec<&str> = s.args.iter().map(|a| a.as_str()).collect();
    let ctx = h.load_app(s);
    h.init_app(ctx);
    assert!(
        h.wait_state(ctx, PAUSED, WATCHDOG),
        "init did not reach PAUSED"
    );
    h.start_app_with_args(ctx, &args);
    assert!(
        h.wait_state(ctx, STARTED, WATCHDOG),
        "start did not reach STARTED"
    );
    ctx
}

/// Calls the probe in a new world and returns what it printed.
fn probe_round() -> String {
    let mut h = Harness::new(all_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle = h.open(nav);

    for family in [
        Family::Aacsla,
        Family::Microedition,
    ] {
        h.machine
            .invoke_static("basics/LinkageProbe", family.probe_method(), "()V", &[])
            .unwrap_or_else(|e| panic!("{} linkage failed: {e}", family.probe_method()));
    }
    h.captured()
}

/// Written by hand: `stubs::specs()` also generates the classes, so expectations taken from it
/// could not fail. These constructors work; those in `EXPECT_FAULT` throw.
const EXPECT_OK: &[(&str, &str)] = &[
    ("com/aacsla/bluray/mc/MCException", "()V"),
    ("com/aacsla/bluray/mc/MCEvent", "(Ljava/lang/Object;)V"),
    ("com/aacsla/bluray/mc/MCStartEvent", "(Ljava/lang/Object;)V"),
    ("com/aacsla/bluray/mc/MCStopEvent", "(Ljava/lang/Object;)V"),
    ("com/aacsla/bluray/mc/MCMAvailableEvent", "(Ljava/lang/Object;)V"),
    ("com/aacsla/bluray/mc/CompleteTransactionEvent", "(Ljava/lang/Object;)V"),
    ("com/aacsla/bluray/mc/MCCancelEvent", "(Ljava/lang/Object;)V"),
    ("com/aacsla/bluray/mc/MCCompleteEvent", "(Ljava/lang/Object;)V"),
    ("com/aacsla/bluray/mc/MCErrorEvent", "(Ljava/lang/Object;)V"),
    ("com/aacsla/bluray/online/ContentAttribute", "()V"),
    ("com/aacsla/bluray/online/DeviceAttribute", "()V"),
    ("com/aacsla/bluray/online/MediaAttribute", "()V"),
    ("javax/microedition/io/ConnectionNotFoundException", "()V"),
    ("javax/microedition/xlet/UnavailableContainerException", "()V"),
];

const EXPECT_FAULT: &[(&str, &str)] = &[
    ("com/aacsla/bluray/mc/ManagedCopy", "()V"),
    ("com/aacsla/bluray/online/EnablePermission", "(I)V"),
    ("javax/microedition/io/Connector", "()V"),
    (
        "javax/microedition/pki/CertificateException",
        "(Ljavax/microedition/pki/Certificate;B)V",
    ),
];

/// `None` when neither table lists the constructor.
fn expect(class: &str, desc: &str) -> Option<bool> {
    if EXPECT_OK.iter().any(|(c, d)| *c == class && *d == desc) {
        Some(true)
    } else if EXPECT_FAULT.iter().any(|(c, d)| *c == class && *d == desc) {
        Some(false)
    } else {
        None
    }
}

#[test]
fn linkage_probe_resolves_and_faults_cleanly() {
    let captured = probe_round();
    let specs = bdj_platform::stubs::specs();

    let mut touched = 0;
    for s in specs.iter() {
        let desc = match s.touch {
            Touch::Ctor(d) => d,
            Touch::None => continue,
        };
        touched += 1;
        let want_ok = expect(s.name, desc).unwrap_or_else(|| {
            panic!(
                "the probe touches {}/{} but this file's expectation table has no entry — author the expectation deliberately (it must not be derived from specs())",
                s.name, desc
            )
        });
        let line = format!("{}|{}", s.name, if want_ok { "ok" } else { "fault" });
        assert!(
            captured.lines().any(|l| l == line),
            "missing probe line {line} for {} {} (the family table's behaviour or touch moved); captured:\n{captured}",
            s.name, desc
        );
        // `BAD` means that something other than the expected exception was thrown.
        assert!(
            !captured.lines().any(|l| l == format!("{}|BAD", s.name)),
            "{}: the call faulted with a non-UOE Throwable; captured:\n{captured}",
            s.name
        );
    }
    assert!(
        touched >= 16,
        "the probe touched too few classes: {touched}"
    );

    // The loop above misses a class that the probe has stopped touching.
    for (class, desc) in EXPECT_OK.iter().chain(EXPECT_FAULT.iter()) {
        let ok = EXPECT_OK.iter().any(|(c, d)| *c == *class && *d == *desc);
        let want = if ok { "ok" } else { "fault" };
        let line = format!("{class}|{want}");
        assert!(
            captured.lines().any(|l| l == line),
            "expected {want} for {class} {desc} was not observed — the family table's touch or behaviour moved; captured:\n{captured}"
        );
    }

    for line in [
        "aacsla|done",
        "microedition|done",
    ] {
        assert!(
            captured.lines().any(|l| l == line),
            "missing {line}; captured:\n{captured}"
        );
    }
}

#[test]
fn every_stub_class_resolves() {
    // The probe cannot construct interfaces and abstract classes, but they must load too.
    let mut h = Harness::new(all_classes());
    for s in bdj_platform::stubs::specs() {
        assert!(
            h.machine.load_class(s.name).is_ok(),
            "stub class {} failed to resolve",
            s.name
        );
    }
    assert_eq!(
        bdj_platform::stubs::specs().len(),
        40,
        "the tier's class count moved"
    );
}

#[test]
fn calling_a_static_stub_faults_cleanly() {
    let mut h = Harness::new(all_classes());
    let url = h
        .machine
        .new_string_obj("http://example/x")
        .expect("string object");
    let r = h.machine.invoke_static(
        "javax/microedition/io/Connector",
        "open",
        "(Ljava/lang/String;)Ljavax/microedition/io/Connection;",
        &[Value::Ref(url)],
    );
    match r {
        Err(VmError::Thrown(t)) => {
            assert_eq!(t.class_name, "java/lang/UnsupportedOperationException");
        }
        other => panic!("Connector.open must fault cleanly, got {other:?}"),
    }
}

#[test]
fn fault_message_contract() {
    let specs = bdj_platform::stubs::specs();
    let s = specs
        .iter()
        .find(|s| s.name == "javax/microedition/io/Connector")
        .expect("Connector in the tier");
    assert_eq!(
        s.fault_message("open(Ljava/lang/String;)Ljavax/microedition/io/Connection;"),
        "bdj stub: javax/microedition/io/Connector.open(Ljava/lang/String;)Ljavax/microedition/io/Connection;"
    );
}

#[test]
fn linkage_probe_x5_stable() {
    let first = probe_round();
    for round in 1..5 {
        let captured = probe_round();
        assert_eq!(
            captured, first,
            "round {round}: the probe observations are not stable across worlds"
        );
    }
}

fn run_lifecycle() {
    let mut h = Harness::new(all_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle = h.open(nav);
    let s = spec("basics/LifecycleXlet", 0x1234, 0x5678, &["alpha", "beta"]);
    let ctx = start_xlet(&mut h, &s);
    wait_line(&mut h, "args=2");
    h.pause_app(ctx);
    assert!(h.wait_state(ctx, PAUSED, WATCHDOG), "pause");
    h.resume_app(ctx);
    assert!(h.wait_state(ctx, STARTED, WATCHDOG), "resume");
    h.release_app(ctx);
    let captured = h.captured();
    for line in ["init", "start", "args=2", "pause", "destroy force=true"] {
        assert!(
            captured.lines().any(|l| l == line),
            "lifecycle line {line:?} missing; captured:\n{captured}"
        );
    }
}

fn run_events() {
    let mut h = Harness::new(all_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let handle = h.open(nav);
    assert!(
        h.process_event(handle, BdjEvent::Stop, 0, &[]).unwrap(),
        "STOP no-ops true"
    );
    assert!(
        !h.process_event(handle, BdjEvent::Playlist, 7, &[]).unwrap(),
        "the playerless onEvent is false"
    );
    let ring = h.session.drain_media_events();
    assert_eq!(ring.len(), 1, "the media ring took the Playlist record");
    assert_eq!(ring[0].event, BdjEvent::Playlist);
    assert_eq!(ring[0].param, 7);
    assert!(
        h.process_event(0xdead, BdjEvent::Start, 0, &[]).is_err(),
        "a fuzzed handle faults cleanly"
    );

    let s = spec("basics/EventXlet", 0x1234, 0x5678, &["shared"]);
    let ctx = start_xlet(&mut h, &s);
    wait_line(&mut h, &format!("registered:shared:{}", s.aid));
    h.release_app(ctx);
    let _ = handle;
}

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

fn run_playback() {
    let mut h = Harness::new(all_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let _handle = h.open(nav.clone());
    let ctx = start_xlet(
        &mut h,
        &spec("basics/PlaybackXlet", 0x1234, 0x5678, &["metadata"]),
    );
    for line in [
        "init",
        "start",
        "svc:Title",
        "loc=bd://0",
        "playlists=2",
        "pl:0:items=1",
        "pl:1:items=2",
        "done",
    ] {
        wait_line(&mut h, line);
    }
    let calls = nav.lock().unwrap().calls.clone();
    assert!(
        calls.contains(&NavCall::TitleInfos),
        "title_infos trace: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::PlaylistInfo { playlist: 0 }),
        "playlist 0 trace: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::PlaylistInfo { playlist: 1 }),
        "playlist 1 trace: {calls:?}"
    );
    h.release_app(ctx);
}

#[derive(Default)]
struct SuiteSurface {
    pushes: usize,
}

impl Surface for SuiteSurface {
    fn present(&mut self, _view: &PlaneView<'_>, _dirty: &[DirtyRect]) {
        self.pushes += 1;
    }
    fn close(&mut self) {}
}

fn run_menu() {
    let test: Arc<Mutex<SuiteSurface>> = Arc::new(Mutex::new(SuiteSurface::default()));
    let surf: bdj_platform::gui::SurfaceSlot = test.clone();
    let mut h = Harness::new(all_classes());
    h.session.set_surface(surf);
    let _handle = h.open(Arc::new(Mutex::new(MockNavigator::new())));
    let s = spec("basics/MenuXlet", 0x1234, 0x5678, &[]);
    let ctx = h.load_app(&s);
    h.init_app(ctx);
    assert!(h.wait_state(ctx, PAUSED, WATCHDOG), "menu init");
    h.start_app(ctx);
    assert!(h.wait_state(ctx, STARTED, WATCHDOG), "menu start");
    wait_line(&mut h, "ready");
    wait_line(&mut h, "focus:gained:PLAY");
    assert!(h.inject_key(VK_DOWN), "VK_DOWN dropped");
    wait_line(&mut h, "focus:gained:STOP");
    assert!(h.inject_key(VK_DOWN), "VK_DOWN dropped");
    wait_line(&mut h, "focus:gained:EXIT");
    h.clear_captured();
    assert!(h.inject_key(VK_DOWN), "VK_DOWN dropped");
    wait_line(&mut h, "focus:gained:PLAY");
    assert!(h.inject_key(VK_ENTER), "VK_ENTER dropped");
    wait_line(&mut h, "action:PLAY");
    assert!(test.lock().unwrap().pushes >= 1, "the plane never pushed");
    h.release_app(ctx);
}

fn seed_disc(h: &Harness) {
    h.platform_vfs()
        .disc()
        .write_file("/BDMV/index.bdmv", b"abc")
        .expect("disc seed");
}

fn run_storage() {
    let mut h = Harness::new(all_classes());
    seed_disc(&h);
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle = h.open(nav);
    let ctx = start_xlet(&mut h, &spec("basics/StorageXlet", 0x1234, 0x5678, &["local"]));
    for line in ["start", "local-root:/LOCAL", "local-read:3:6", "done"] {
        wait_line(&mut h, line);
    }
    h.release_app(ctx);
}

#[test]
fn family_suite_green_in_one_run() {
    run_lifecycle();
    run_events();
    run_playback();
    run_menu();
    run_storage();
}
