//! Runs the rights fixtures and five basics application families in one process. The sixth family,
//! `actionq`, is tested in bdj-vm.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::{BdjEvent, NavCall, PlaylistInfoData, TitleInfoData};
use bdj_platform::permissions::{prf_path, PERMISSION_LOGGER};
use bdj_platform::session::LogLine;
use bdj_platform::signing::{SignatureStatus, TrustList, SIGNING_LOGGER};
use bdj_platform::MockNavigator;
use bdj_graphics::{DirtyRect, PlaneView};
use bdj_platform::Surface;
use bdj_vm::mem::JRef;

const STARTED: i32 = 0;
const PAUSED: i32 = 3;
const WATCHDOG: Duration = Duration::from_secs(60);

const VK_DOWN: i32 = 40;
const VK_ENTER: i32 = 10;

/// Bits 16 to 23 hold the profile code (Libbluray.java:321-327).
const PSR31_PROFILE_1X: i32 = (0x01 << 16) | 0x0100;
const PSR31_PROFILE_20: i32 = (0x03 << 16) | 0x0200;

fn all_classes() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = vec![
        (
            "basics/LifecycleXlet",
            include_bytes!("../basics/classes/basics/LifecycleXlet.class").to_vec(),
        ),
        (
            "basics/LifecycleXlet$1",
            include_bytes!("../basics/classes/basics/LifecycleXlet$1.class").to_vec(),
        ),
        (
            "basics/LifecycleXlet$2",
            include_bytes!("../basics/classes/basics/LifecycleXlet$2.class").to_vec(),
        ),
        (
            "basics/EventXlet",
            include_bytes!("../basics/classes/basics/EventXlet.class").to_vec(),
        ),
        (
            "basics/EventXlet$1",
            include_bytes!("../basics/classes/basics/EventXlet$1.class").to_vec(),
        ),
        (
            "basics/PlaybackXlet",
            include_bytes!("../basics/classes/basics/PlaybackXlet.class").to_vec(),
        ),
        (
            "basics/PlaybackXlet$1",
            include_bytes!("../basics/classes/basics/PlaybackXlet$1.class").to_vec(),
        ),
        (
            "basics/MenuXlet",
            include_bytes!("../basics/classes/basics/MenuXlet.class").to_vec(),
        ),
        (
            "basics/MenuXlet$Act",
            include_bytes!("../basics/classes/basics/MenuXlet$Act.class").to_vec(),
        ),
        (
            "basics/MenuXlet$KeyRep",
            include_bytes!("../basics/classes/basics/MenuXlet$KeyRep.class").to_vec(),
        ),
        (
            "basics/MenuXlet$Rep",
            include_bytes!("../basics/classes/basics/MenuXlet$Rep.class").to_vec(),
        ),
        (
            "basics/StorageXlet",
            include_bytes!("../basics/classes/basics/StorageXlet.class").to_vec(),
        ),
        (
            "basics/TimerXlet",
            include_bytes!("../basics/classes/basics/TimerXlet.class").to_vec(),
        ),
        (
            "rights/StatusXlet",
            include_bytes!("classes/rights/StatusXlet.class").to_vec(),
        ),
        (
            "rights/PermissionsXlet",
            include_bytes!("classes/rights/PermissionsXlet.class").to_vec(),
        ),
        (
            "rights/SandboxXlet",
            include_bytes!("classes/rights/SandboxXlet.class").to_vec(),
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

fn world() -> Harness {
    let h = Harness::new(all_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle: i64 = h.open(nav);
    h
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
    assert!(h.wait_state(ctx, PAUSED, WATCHDOG), "init did not reach PAUSED");
    h.start_app_with_args(ctx, &args);
    assert!(
        h.wait_state(ctx, STARTED, WATCHDOG),
        "start did not reach STARTED"
    );
    ctx
}

fn seed_prf(h: &Harness) {
    h.platform_vfs()
        .disc()
        .write_file(&prf_path("/bd/home"), include_bytes!("prf/request.prf"))
        .expect("disc seed");
}

/// The same gate as in `permissions.rs`.
fn permission_test_policy() -> bdj_platform::permissions::DiscPolicy {
    bdj_platform::permissions::DiscPolicy {
        gated: vec!["javax/tv/media/MediaSelectPermission".to_string()],
        require_valid_signature: true,
        ..bdj_platform::permissions::DiscPolicy::permissive()
    }
}

fn seed_disc(h: &Harness) {
    h.platform_vfs()
        .disc()
        .write_file("/BDMV/index.bdmv", b"abc")
        .expect("disc seed");
}

fn run_lifecycle() {
    let mut h = world();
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
    let mut h = world();
    let handle = h.open(Arc::new(Mutex::new(MockNavigator::new())));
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

    let s = spec("basics/EventXlet", 0x1234, 0x5678, &["shared"]);
    let ctx = start_xlet(&mut h, &s);
    wait_line(&mut h, &format!("registered:shared:{}", s.aid));
    h.release_app(ctx);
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
    assert!(calls.contains(&NavCall::TitleInfos), "trace: {calls:?}");
    assert!(
        calls.contains(&NavCall::PlaylistInfo { playlist: 0 }),
        "trace: {calls:?}"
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
    // Focus wraps from EXIT to PLAY.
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

/// No policy is installed, so storage is open.
fn run_storage() {
    let mut h = world();
    seed_disc(&h);
    let ctx = start_xlet(&mut h, &spec("basics/StorageXlet", 0x1234, 0x5678, &["local"]));
    for line in ["start", "local-root:/LOCAL", "local-read:3:6", "done"] {
        wait_line(&mut h, line);
    }
    h.release_app(ctx);
}

fn run_signing() {
    let mut h = world();
    let ctx = h
        .load_app_signed(
            &spec("rights/StatusXlet", 0x1, 0x1, &[]),
            include_bytes!("jars/valid.jar"),
            &TrustList::from_certs(vec![include_bytes!("trust/key1.der").to_vec()]),
        )
        .expect("valid.jar loads through the signed seam");
    let record = h.session.context(ctx).expect("context record");
    assert_eq!(record.signature, SignatureStatus::Valid);
    h.init_app(ctx);
    assert!(h.wait_state(ctx, PAUSED, WATCHDOG), "init");
    let lines: Vec<LogLine> = h
        .drain_log()
        .into_iter()
        .filter(|l| l.name == SIGNING_LOGGER)
        .collect();
    assert_eq!(lines.len(), 1, "ring: {lines:?}");
    assert_eq!(
        lines[0].msg,
        "signature status: Valid (00000001.00000001 rights/StatusXlet)"
    );
}

fn run_permission() {
    let mut h = world();
    h.install_policy(permission_test_policy());
    let ctx = h
        .load_app_signed(
            &spec("rights/PermissionsXlet", 0x1, 0x1, &[]),
            include_bytes!("jars/unsigned.jar"),
            &TrustList::from_certs(vec![include_bytes!("trust/key1.der").to_vec()]),
        )
        .expect("loads");
    h.init_app(ctx);
    wait_line(&mut h, "perm:denied:bdj permission denied: javax/tv/media/MediaSelectPermission");
    wait_line(&mut h, "perm:done");
    let lines: Vec<LogLine> = h
        .drain_log()
        .into_iter()
        .filter(|l| l.name == PERMISSION_LOGGER)
        .collect();
    assert!(
        lines.iter().any(|l| l.msg
            == "permission denied: javax/tv/media/MediaSelectPermission (00000001.00000001 rights/PermissionsXlet)"
            && l.level == "warn"),
        "ring: {lines:?}"
    );

    let mut h = world();
    seed_prf(&h);
    h.install_policy(permission_test_policy());
    let ctx = h
        .load_app_signed(
            &spec("rights/PermissionsXlet", 0x1, 0x1, &[]),
            include_bytes!("jars/valid.jar"),
            &TrustList::from_certs(vec![include_bytes!("trust/key1.der").to_vec()]),
        )
        .expect("loads");
    h.init_app(ctx);
    wait_line(&mut h, "perm:granted");
    wait_line(&mut h, "perm:done");
}

fn run_matrix() {
    let mut h = world();
    let ctx = h
        .load_app_derived(
            &spec("rights/SandboxXlet", 0x1, 0x1, &[]),
            include_bytes!("jars/unsigned.jar"),
            &TrustList::from_certs(vec![include_bytes!("trust/key1.der").to_vec()]),
            PSR31_PROFILE_1X,
        )
        .expect("loads");
    h.init_app(ctx);
    wait_line(&mut h, "sbx:cast:ok");
    wait_line(&mut h, "sbx:permission:denied:bdj permission denied: javax/tv/media/MediaSelectPermission");
    wait_line(&mut h, "sbx:network:java.lang.SecurityException:bdj network denied: javax/microedition/io/Connector.open(Ljava/lang/String;)Ljavax/microedition/io/Connection;");
    wait_line(&mut h, "sbx:local:/LOCAL");
    wait_line(&mut h, "sbx:persistent:java.lang.SecurityException");
    wait_line(&mut h, "sbx:done");

    // The network check passes, and the call then reaches the stub that throws.
    let mut h = world();
    seed_prf(&h);
    let ctx = h
        .load_app_derived(
            &spec("rights/SandboxXlet", 0x1, 0x1, &[]),
            include_bytes!("jars/valid.jar"),
            &TrustList::from_certs(vec![include_bytes!("trust/key1.der").to_vec()]),
            PSR31_PROFILE_20,
        )
        .expect("loads");
    h.init_app(ctx);
    wait_line(&mut h, "sbx:permission:granted");
    wait_line(&mut h, "sbx:network:java.lang.UnsupportedOperationException:bdj stub: javax/microedition/io/Connector.open(Ljava/lang/String;)Ljavax/microedition/io/Connection;");
    wait_line(&mut h, "sbx:local:/LOCAL");
    wait_line(&mut h, "sbx:persistent:/PERSISTENT");
    wait_line(&mut h, "sbx:done");
}

fn run_permissive_regression() {
    let mut h = world();
    let ctx = h
        .load_app_signed(
            &spec("rights/SandboxXlet", 0x1, 0x1, &[]),
            include_bytes!("jars/unsigned.jar"),
            &TrustList::from_certs(vec![include_bytes!("trust/key1.der").to_vec()]),
        )
        .expect("loads");
    h.init_app(ctx);
    wait_line(&mut h, "sbx:cast:ok");
    wait_line(&mut h, "sbx:permission:granted");
    wait_line(&mut h, "sbx:network:java.lang.UnsupportedOperationException:bdj stub: javax/microedition/io/Connector.open(Ljava/lang/String;)Ljavax/microedition/io/Connection;");
    wait_line(&mut h, "sbx:local:/LOCAL");
    wait_line(&mut h, "sbx:persistent:/PERSISTENT");
    wait_line(&mut h, "sbx:done");
}

#[test]
fn signing_permissions_and_storage_pass_in_one_run() {
    run_signing();
    run_permission();
    run_matrix();
    run_permissive_regression();
    run_lifecycle();
    run_events();
    run_playback();
    run_menu();
    run_storage();
}