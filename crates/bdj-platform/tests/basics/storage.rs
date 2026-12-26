//! Local and persistent storage, file permissions, preferences and `VirtualFileSystem`, as an xlet
//! sees them.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::navigator::NavCall;
use bdj_platform::MockNavigator;
use bdj_vm::mem::JRef;

/// `org.dvb.application.AppProxy` states.
const STARTED: i32 = 0;
const PAUSED: i32 = 3;

const XLET: &str = "basics/StorageXlet";

/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

const DISC_INDEX: &[u8] = b"abc";

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(
        "basics/StorageXlet",
        include_bytes!("classes/basics/StorageXlet.class").to_vec(),
    )]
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

fn disc() -> MockNavigator {
    let mut m = MockNavigator::new();
    m.psrs.insert(16, 101);
    m.psrs.insert(13, 3);
    m.psrs.insert(19, 840);
    m
}

fn start_mode(h: &mut Harness, mode: &str) -> JRef {
    let ctx = h.load_app(&spec(XLET, 0x1234, 0x5678));
    h.init_app(ctx);
    assert!(h.wait_state(ctx, PAUSED, WATCHDOG), "init did not reach PAUSED");
    h.start_app_with_args(ctx, &[mode]);
    assert!(h.wait_state(ctx, STARTED, WATCHDOG), "start did not reach STARTED");
    ctx
}

fn wait_line(h: &mut Harness, line: &str) -> bool {
    h.wait_for(|h| h.captured().lines().any(|l| l == line), WATCHDOG)
}

/// The fixture prints on its own thread before it reaches STARTED, so all its lines are there.
fn assert_lines(h: &Harness, want: &[&str]) {
    let got: Vec<String> = h
        .captured()
        .lines()
        .map(|l| l.to_string())
        .collect();
    assert_eq!(
        got,
        want.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
        "captured lines wrong"
    );
}

fn seed_disc(h: &Harness) {
    h.platform_vfs()
        .disc()
        .write_file("/BDMV/index.bdmv", DISC_INDEX)
        .expect("disc seed");
}

#[test]
fn local_store() {
    let mut h = Harness::new(fixture_classes());
    seed_disc(&h);
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, "local");
    assert_lines(
        &h,
        &[
            "start",
            "local-root:/LOCAL",
            "local-exists:true",
            // Reads print the length and the sum of the bytes.
            "local-read:3:6",
            "local-list:note.txt",
            "local-delete:true",
            "local-gone:false",
            // The disc is read-only.
            "disc-read:3:294",
            "disc-delete:false",
            "shadow-list:extra.txt,index.bdmv",
            // A written file hides the disc's file of the same name until it is deleted, as in
            // libbluray.
            "shadow-read:2:14",
            "shadow-delete:true",
            "shadow-fallback:3:294",
            "done",
        ],
    );
    h.release_app(ctx);
    let _ = handle;
}

#[test]
fn persistent_store() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, "persistent");
    assert_lines(
        &h,
        &[
            "start",
            "persist-path:/PERSISTENT/data.bin",
            "persist-exists:true",
            "persist-len:3",
            "persist-read:3:24",
            "persist-nested-path:/PERSISTENT/sub/dir/x.bin",
            "persist-nested-exists:true",
            "persist-delete:true",
            "persist-delete-nested:true",
            "persist-gone:false",
            "done",
        ],
    );
    h.release_app(ctx);
    let _ = handle;
}

#[test]
fn value_classes() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, "permissions");
    assert_lines(
        &h,
        &[
            "start",
            "perm-rw:true",
            "perm-ww:false",
            "perm-ro:false",
            "perm-wo:true",
            "perm-ra:false",
            "perm-wa:false",
            "perm2-ww:true",
            "perm2-ro:true",
            "perm2-wa:true",
            "attr-prio:1",
            "attr-prio2:3",
            "attr-perms0:false",
            "attr-perms1:true",
            "attr-perms-rw:false",
            "done",
        ],
    );
    h.release_app(ctx);
    let _ = handle;
}

#[test]
fn preference_reads() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, "prefs");
    assert_lines(
        &h,
        &[
            "start",
            "pref-name:User Language",
            // Nothing has a value until UserPreferenceManager.read fills it in.
            "pref-hasvalue:false",
            "pref-userlang:null",
            "pref-favs-len:0",
            "pref-country:null",
            "pref-parental:null",
            "pref-username-hasvalue:false",
            "pref-username:null",
            "pref-bogus:iae",
            "done",
        ],
    );
    h.release_app(ctx);
    let _ = handle;
}

#[test]
fn path_policy() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, "policy");
    assert_lines(
        &h,
        &[
            "start",
            "policy-escape:iae",
            "policy-absolute:iae",
            "policy-empty:iae",
            "policy-clean:/PERSISTENT/a/b.bin",
            "done",
        ],
    );
    h.release_app(ctx);
    let _ = handle;
}

#[test]
fn vfs_natives() {
    let mut h = Harness::new(fixture_classes());
    seed_disc(&h);
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, "vfs");
    assert_lines(
        &h,
        &[
            "start",
            "vfs-cache-rc:0",
            "vfs-cache-read:3:294",
            "vfs-cache-missing:-1",
            "vfs-cache-empty:-1",
            // libbluray treats an empty path as a directory and reports success.
            "vfs-cache-empty-rel:0",
            "vfs-list-rom:index.bdmv",
            "vfs-list-merged:extra.txt,index.bdmv",
            "vfs-list-missing:null",
            "vfs-vp:0",
            "done",
        ],
    );
    let calls = nav.lock().unwrap().calls.clone();
    assert!(
        calls.contains(&NavCall::SetVirtualPackage {
            path: "/LOCAL/vp".to_string(),
            backup: true
        }),
        "setVirtualPackage must route through the navigator: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::CacheBdRomFile {
            path: "BDMV/index.bdmv".to_string(),
            cache: "/LOCAL/cache/index.bdmv".to_string()
        }),
        "cacheBdRomFile must record the attempt: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::ListBdFiles {
            path: "/BDMV".to_string(),
            bd_rom_only: true
        }),
        "listBdFiles(disc-only) must record: {calls:?}"
    );
    assert!(
        calls.contains(&NavCall::ListBdFiles {
            path: "/BDMV".to_string(),
            bd_rom_only: false
        }),
        "listBdFiles(merged) must record: {calls:?}"
    );
    h.release_app(ctx);
    let _ = handle;
}

#[test]
fn storage_manager_surface() {
    let mut h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(disc()));
    let handle = h.open(nav.clone());
    let ctx = start_mode(&mut h, "storage");
    assert_lines(
        &h,
        &[
            "start",
            "storage-instance:true",
            "storage-local:/LOCAL",
            "storage-persistent:/PERSISTENT",
            "storage-total:1024000",
            "storage-free:1024000",
            "storage-bu-total:1024000",
            "done",
        ],
    );
    h.release_app(ctx);
    let _ = handle;
}

#[test]
fn storage_xlet_scenario() {
    for round in 0..5 {
        run_scenario(round);
    }
}

fn run_scenario(round: u32) {
    for mode in ["local", "persistent", "permissions", "prefs", "policy", "vfs", "storage"] {
        let mut h = Harness::new(fixture_classes());
        seed_disc(&h);
        let nav = Arc::new(Mutex::new(disc()));
        let handle = h.open(nav.clone());
        let ctx = start_mode(&mut h, mode);
        assert!(
            wait_line(&mut h, "done"),
            "round {round} mode {mode}: no completion line in {:?}",
            h.captured()
        );
        assert!(
            !h.captured().contains("caught:"),
            "round {round} mode {mode}: unexpected fault in {:?}",
            h.captured()
        );
        h.release_app(ctx);
        let _ = handle;
    }
}