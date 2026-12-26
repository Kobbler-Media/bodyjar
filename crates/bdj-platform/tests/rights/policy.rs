//! The policy derived for a disc: permissions, network, storage and hidden packages, by player
//! profile and signature status.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::permissions::{prf_path, DiscPolicy, PERMISSION_LOGGER};
use bdj_platform::policy;
use bdj_platform::session::{CtxRecord, LogLine};
use bdj_platform::signing::{SignatureStatus, TrustList};
use bdj_platform::MockNavigator;
use bdj_vm::JavaFault;

const XLET: &str = "rights/SandboxXlet";
const HOME: &str = "/bd/home";
/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

/// Bits 16 to 23 hold the profile code (Libbluray.java:321-327).
const PSR31_PROFILE_1X: i32 = (0x01 << 16) | 0x0100;
const PSR31_PROFILE_20: i32 = (0x03 << 16) | 0x0200;

const VALID_JAR: &[u8] = include_bytes!("jars/valid.jar");
const UNSIGNED_JAR: &[u8] = include_bytes!("jars/unsigned.jar");
const TAMPERED_JAR: &[u8] = include_bytes!("jars/tampered.jar");
const PRF_REQUEST: &[u8] = include_bytes!("prf/request.prf");

/// Written out, so that a change to the message formatter fails these tests.
const NET_MEMBER: &str =
    "javax/microedition/io/Connector.open(Ljava/lang/String;)Ljavax/microedition/io/Connection;";
const NET_DENIED_LINE: &str =
    "sbx:network:java.lang.SecurityException:bdj network denied: javax/microedition/io/Connector.open(Ljava/lang/String;)Ljavax/microedition/io/Connection;";
const NET_STUB_LINE: &str =
    "sbx:network:java.lang.UnsupportedOperationException:bdj stub: javax/microedition/io/Connector.open(Ljava/lang/String;)Ljavax/microedition/io/Connection;";

fn expected_matrix_lines(cell: MatrixCell) -> Vec<String> {
    let permission = match cell.status {
        SignatureStatus::Valid => "sbx:permission:granted".to_string(),
        _ => "sbx:permission:denied:bdj permission denied: javax/tv/media/MediaSelectPermission"
            .to_string(),
    };
    let network = match cell.status {
        SignatureStatus::Valid => NET_STUB_LINE.to_string(),
        _ => NET_DENIED_LINE.to_string(),
    };
    let persistent = match cell.profile_family {
        2 => "sbx:persistent:/PERSISTENT".to_string(),
        _ => "sbx:persistent:java.lang.SecurityException".to_string(),
    };
    vec![
        "sbx:cast:ok".to_string(),
        permission,
        network,
        "sbx:local:/LOCAL".to_string(),
        persistent,
        "sbx:done".to_string(),
    ]
}

#[derive(Clone, Copy, Debug)]
struct MatrixCell {
    profile_family: u16,
    status: SignatureStatus,
    /// Puts a PRF that requests the permission in the application's home.
    seed_prf: bool,
}

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(XLET, include_bytes!("classes/rights/SandboxXlet.class").to_vec())]
}

fn spec() -> AppSpec {
    AppSpec {
        oid: 0x1,
        aid: 0x1,
        xlet_class: XLET.to_string(),
        home: HOME.to_string(),
        args: vec![],
        scope: None,
    }
}

fn trust_key1() -> TrustList {
    TrustList::from_certs(vec![include_bytes!("trust/key1.der").to_vec()])
}

fn world() -> Harness {
    let h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle: i64 = h.open(nav);
    h
}

fn seed_prf(h: &Harness, bytes: &[u8]) {
    h.platform_vfs()
        .disc()
        .write_file(&prf_path(HOME), bytes)
        .expect("disc seed");
}

fn load_cell(h: &mut Harness, _cell: MatrixCell, jar: &[u8], psr31: i32) -> bdj_vm::mem::JRef {
    h.load_app_derived(&spec(), jar, &trust_key1(), psr31)
        .expect("the app loads (status, not fault)")
}

fn drive_matrix(h: &mut Harness, ctx: bdj_vm::mem::JRef) -> String {
    h.init_app(ctx);
    assert!(
        h.wait_for(
            |h| h.captured().contains("sbx:done"),
            WATCHDOG
        ),
        "the xlet never reached its final line; captured:\n{}",
        h.captured()
    );
    h.captured()
}

fn assert_matrix_cell(cell: MatrixCell) {
    let mut h = world();
    if cell.seed_prf {
        seed_prf(&h, PRF_REQUEST);
    }
    let psr31 = match cell.profile_family {
        2 => PSR31_PROFILE_20,
        _ => PSR31_PROFILE_1X,
    };
    let jar = match cell.status {
        SignatureStatus::Unsigned => UNSIGNED_JAR,
        SignatureStatus::Valid => VALID_JAR,
        SignatureStatus::Tampered => TAMPERED_JAR,
        SignatureStatus::UnknownSigner => unreachable!("no UnknownSigner cell in the matrix"),
    };
    let ctx = load_cell(&mut h, cell, jar, psr31);
    let installed = h.session.disc_policy().expect("policy installed");
    assert_eq!(installed.profile_family, cell.profile_family);
    assert_eq!(
        installed.network_available,
        cell.status == SignatureStatus::Valid
    );
    assert_eq!(installed.persistent_store, cell.profile_family >= 2);
    assert!(installed.local_store);
    assert_eq!(installed.requested, if cell.seed_prf { vec![
        "javax/tv/media/MediaSelectPermission".to_string()
    ] } else {
        vec![]
    });
    let captured = drive_matrix(&mut h, ctx);
    let lines: Vec<&str> = captured.lines().collect();
    let expected = expected_matrix_lines(cell);
    assert_eq!(
        lines,
        expected.iter().map(|s| s.as_str()).collect::<Vec<_>>(),
        "matrix cell {cell:?} mismatch; captured:\n{captured}"
    );
}

/// Without the 2.0 bit (0x02) the stricter family 1 applies.
#[test]
fn psr31_profile_decode() {
    assert_eq!(policy::profile_family_from_psr31((0x01 << 16) | 0x0100), 1);
    assert_eq!(policy::profile_family_from_psr31(0x02 << 16), 2);
    assert_eq!(policy::profile_family_from_psr31((0x03 << 16) | 0x0200), 2);
    assert_eq!(policy::profile_family_from_psr31(0), 1);
    assert_eq!(policy::profile_family_from_psr31(-1), 2); // 0xff & 0x02 set
}

#[test]
fn derive_table_is_the_hand_authored_matrix() {
    let no_prf: Vec<String> = vec![];
    let p = DiscPolicy::derive(1, SignatureStatus::Unsigned, &no_prf);
    assert_eq!(p.gated, vec![
        "javax/tv/service/selection/SelectPermission",
        "javax/tv/service/selection/ServiceContextPermission",
        "javax/tv/media/MediaSelectPermission",
        "org/dvb/application/AppsControlPermission",
    ]);
    assert!(p.require_valid_signature);
    assert_eq!(p.profile_family, 1);
    assert!(!p.network_available);
    assert!(p.local_store);
    assert!(!p.persistent_store);
    assert_eq!(p.hidden_packages, vec!["org.blurayx.uhd".to_string()]);
    assert!(p.requested.is_empty());
    // /PERSISTENT depends on the profile, not on the signature.
    let p = DiscPolicy::derive(1, SignatureStatus::Valid, &no_prf);
    assert!(p.network_available);
    assert!(!p.persistent_store);
    let p = DiscPolicy::derive(2, SignatureStatus::Unsigned, &no_prf);
    assert!(!p.network_available);
    assert!(p.persistent_store);
    let p = DiscPolicy::derive(2, SignatureStatus::Valid, &no_prf);
    assert!(p.network_available);
    assert!(p.persistent_store);
    // Kept for logging only. The check reads the requests on the context record.
    let p = DiscPolicy::derive(
        2,
        SignatureStatus::Unsigned,
        &["javax.tv.media.MediaSelectPermission".to_string()],
    );
    assert_eq!(p.requested, vec!["javax.tv.media.MediaSelectPermission"]);
    for st in [SignatureStatus::Tampered, SignatureStatus::UnknownSigner] {
        let p = DiscPolicy::derive(2, st, &no_prf);
        assert!(!p.network_available, "{st}");
    }
    let p = DiscPolicy::derive(3, SignatureStatus::Unsigned, &no_prf);
    assert!(p.hidden_packages.is_empty());
    assert!(p.persistent_store);
}

#[test]
fn matrix_unsigned_profile_1x() {
    assert_matrix_cell(MatrixCell {
        profile_family: 1,
        status: SignatureStatus::Unsigned,
        seed_prf: false,
    });
}

#[test]
fn matrix_unsigned_profile_20() {
    assert_matrix_cell(MatrixCell {
        profile_family: 2,
        status: SignatureStatus::Unsigned,
        seed_prf: false,
    });
}

#[test]
fn matrix_tampered_profile_20() {
    assert_matrix_cell(MatrixCell {
        profile_family: 2,
        status: SignatureStatus::Tampered,
        seed_prf: false,
    });
}

/// The network check passes, and the call then reaches the stub that throws.
#[test]
fn matrix_valid_profile_20_with_prf() {
    assert_matrix_cell(MatrixCell {
        profile_family: 2,
        status: SignatureStatus::Valid,
        seed_prf: true,
    });
}

#[test]
fn matrix_unsigned_profile_20_x5_stable() {
    let mut first: Option<Vec<String>> = None;
    for _ in 0..5 {
        let mut h = world();
        let ctx = load_cell(
            &mut h,
            MatrixCell {
                profile_family: 2,
                status: SignatureStatus::Unsigned,
                seed_prf: false,
            },
            UNSIGNED_JAR,
            PSR31_PROFILE_20,
        );
        let captured = drive_matrix(&mut h, ctx);
        let lines: Vec<String> = captured.lines().map(str::to_string).collect();
        if let Some(prev) = &first {
            assert_eq!(&lines, prev, "run diverged");
        } else {
            first = Some(lines);
        }
    }
}

#[test]
fn no_policy_installed_leaves_every_gate_open() {
    let mut h = world();
    let ctx = h
        .load_app_signed(&spec(), UNSIGNED_JAR, &trust_key1())
        .expect("the app loads");
    assert!(h.session.disc_policy().is_none(), "no policy installed");
    let captured = drive_matrix(&mut h, ctx);
    let expected = vec![
        "sbx:cast:ok",
        "sbx:permission:granted",
        // Allowed, then thrown by the stub.
        NET_STUB_LINE,
        "sbx:local:/LOCAL",
        "sbx:persistent:/PERSISTENT",
        "sbx:done",
    ];
    let lines: Vec<&str> = captured.lines().collect();
    assert_eq!(
        lines,
        expected,
        "permissive default mismatch; captured:\n{captured}"
    );
}

#[test]
fn policy_derivation_is_observed_on_the_logger_channel() {
    let mut h = world();
    let ctx = load_cell(
        &mut h,
        MatrixCell {
            profile_family: 2,
            status: SignatureStatus::Unsigned,
            seed_prf: false,
        },
        UNSIGNED_JAR,
        PSR31_PROFILE_20,
    );
    let _ = ctx;
    let lines: Vec<LogLine> = h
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
         (00000001.00000001 rights/SandboxXlet)"
    );
    assert_eq!(derived[0].level, "info");
}

fn record() -> CtxRecord {
    CtxRecord {
        oid: 0x1,
        aid: 0x1,
        group_name: "00000001.00000001".to_string(),
        home: HOME.to_string(),
        xlet_class: XLET.to_string(),
        args: vec![],
        scope: bdj_vm::resolve::ScopeId::ROOT,
        signature: SignatureStatus::Unsigned,
        prf: vec![],
        released: false,
        callback_q: bdj_vm::mem::JRef::NULL,
        media_q: bdj_vm::mem::JRef::NULL,
        user_q: bdj_vm::mem::JRef::NULL,
        awt_q: bdj_vm::mem::JRef::NULL,
        group: bdj_vm::mem::JRef::NULL,
        proxy: None,
        tv_timer: None,
        globals: vec![],
    }
}

#[test]
fn visibility_gate_denies_hidden_packages_cleanly() {
    let h = world();
    let rec = record();
    assert!(policy::check_visibility(&h.session, &rec, "org/blurayx/uhd/ti/UHDCodingType").is_ok());
    h.session.set_disc_policy(Some(DiscPolicy::derive(
        2,
        SignatureStatus::Unsigned,
        &[],
    )));
    let err = policy::check_visibility(&h.session, &rec, "org/blurayx/uhd/ti/UHDCodingType")
        .expect_err("hidden package denied");
    match err {
        JavaFault::SecurityException { what } => {
            assert_eq!(what, "bdj package denied: org.blurayx.uhd");
        }
        other => panic!("expected SecurityException, got {other:?}"),
    }
    assert!(policy::check_visibility(&h.session, &rec, "org/blurayx/uhd/ui").is_err());
    assert!(policy::check_visibility(&h.session, &rec, "org/blurayx/uhd").is_err());
    assert!(policy::check_visibility(&h.session, &rec, "org/bluray/ti/Title").is_ok());
    let lines: Vec<LogLine> = h
        .drain_log()
        .into_iter()
        .filter(|l| l.name == PERMISSION_LOGGER)
        .collect();
    assert!(
        lines
            .iter()
            .any(|l| l.msg == "package denied: org.blurayx.uhd (00000001.00000001 rights/SandboxXlet)"
                && l.level == "warn"),
        "ring: {lines:?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.msg == "package exposed: org.bluray.ti (00000001.00000001 rights/SandboxXlet)"
                && l.level == "info"),
        "ring: {lines:?}"
    );
}

#[test]
fn visibility_gate_uhd_era_exposes_everything() {
    let h = world();
    let rec = record();
    h.session
        .set_disc_policy(Some(DiscPolicy::derive(3, SignatureStatus::Valid, &[])));
    assert!(policy::check_visibility(&h.session, &rec, "org/blurayx/uhd/ti/UHDCodingType").is_ok());
}

#[test]
fn network_gate_pins_the_denial_contract() {
    let h = world();
    assert!(policy::check_net(&h.session, "javax/microedition/io/Connector.open").is_ok());
    let mut shut = DiscPolicy::derive(2, SignatureStatus::Unsigned, &[]);
    shut.network_available = false;
    h.session.set_disc_policy(Some(shut));
    let err = policy::check_net(&h.session, NET_MEMBER).expect_err("denied");
    match err {
        JavaFault::SecurityException { what } => {
            assert_eq!(
                what,
                format!("bdj network denied: {NET_MEMBER}")
            );
        }
        other => panic!("expected SecurityException, got {other:?}"),
    }
    let mut open = DiscPolicy::derive(2, SignatureStatus::Valid, &[]);
    open.network_available = true;
    h.session.set_disc_policy(Some(open));
    assert!(policy::check_net(&h.session, NET_MEMBER).is_ok());
    let lines: Vec<LogLine> = h
        .drain_log()
        .into_iter()
        .filter(|l| l.name == PERMISSION_LOGGER)
        .collect();
    assert!(
        lines.iter().any(|l| l.msg == "network gate allowed: javax/microedition/io/Connector.open"
            && l.level == "info"),
        "ring: {lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.msg == format!("network gate denied: {NET_MEMBER}")
            && l.level == "warn"),
        "ring: {lines:?}"
    );
}

#[test]
fn storage_gates_pin_per_profile_root_availability() {
    let h = world();
    assert!(policy::check_storage_root(&h.session, "/LOCAL").is_ok());
    assert!(policy::check_storage_root(&h.session, "/PERSISTENT").is_ok());
    h.session.set_disc_policy(Some(DiscPolicy::derive(
        1,
        SignatureStatus::Unsigned,
        &[],
    )));
    assert!(policy::check_storage_root(&h.session, "/LOCAL").is_ok());
    let err = policy::check_storage_root(&h.session, "/PERSISTENT").expect_err("denied");
    match err {
        JavaFault::SecurityException { what } => {
            assert_eq!(what, "bdj storage denied: /PERSISTENT");
        }
        other => panic!("expected SecurityException, got {other:?}"),
    }
    h.session.set_disc_policy(Some(DiscPolicy::derive(
        2,
        SignatureStatus::Unsigned,
        &[],
    )));
    assert!(policy::check_storage_root(&h.session, "/PERSISTENT").is_ok());
    let lines: Vec<LogLine> = h
        .drain_log()
        .into_iter()
        .filter(|l| l.name == PERMISSION_LOGGER)
        .collect();
    assert!(
        lines.iter().any(|l| l.msg == "storage gate denied: /PERSISTENT"
            && l.level == "warn"),
        "ring: {lines:?}"
    );
}

#[test]
fn a_permission_needs_a_signature_and_a_request() {
    let p = DiscPolicy::derive(2, SignatureStatus::Unsigned, &[]);
    let gated = "javax/tv/media/MediaSelectPermission";
    assert!(!p.permits(gated, SignatureStatus::Unsigned, &[]));
    assert!(!p.permits(gated, SignatureStatus::Unsigned, &[gated.to_string()]));
    assert!(p.permits(gated, SignatureStatus::Valid, &[gated.to_string()]));
    assert!(p.permits("org/bluray/vfs/VFSPermission", SignatureStatus::Unsigned, &[]));
}