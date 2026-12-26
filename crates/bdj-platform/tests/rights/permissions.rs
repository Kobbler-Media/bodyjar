//! Permission checks: a gated call needs a valid signature and a request in the permission request
//! file (PRF).

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::permissions::{
    check_permission, denial_message, parse_prf, prf_path, DiscPolicy, PrfError,
    PERMISSION_LOGGER,
};
use bdj_platform::session::{BdjError, CtxRecord, LogLine, Session};
use bdj_platform::signing::{SignatureStatus, TrustList, SIGNING_LOGGER};
use bdj_platform::MockNavigator;
use bdj_vm::mem::JRef;
use bdj_vm::{Value, VmError, JavaFault};

const GATED: &str = "javax/tv/media/MediaSelectPermission";
const XLET: &str = "rights/PermissionsXlet";
const HOME: &str = "/bd/home";
/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

const VALID_JAR: &[u8] = include_bytes!("jars/valid.jar");
const UNSIGNED_JAR: &[u8] = include_bytes!("jars/unsigned.jar");
const PRF_REQUEST: &[u8] = include_bytes!("prf/request.prf");

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(XLET, include_bytes!("classes/rights/PermissionsXlet.class").to_vec())]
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

fn policy() -> DiscPolicy {
    DiscPolicy {
        gated: vec![GATED.to_string()],
        require_valid_signature: true,
        ..DiscPolicy::permissive()
    }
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

fn drive_to_done(h: &mut Harness, ctx: JRef) {
    h.init_app(ctx);
    assert!(
        h.wait_for(|h| h.captured().contains("perm:done"), WATCHDOG),
        "the xlet never reached its final line; captured: {}",
        h.captured()
    );
}

fn permission_lines(h: &Harness) -> Vec<LogLine> {
    h.drain_log()
        .into_iter()
        .filter(|l| l.name == PERMISSION_LOGGER)
        .collect()
}

const IDENTITY: &str = "(00000001.00000001 rights/PermissionsXlet)";

#[test]
fn unsigned_without_prf_is_denied_at_the_seam() {
    let mut h = world();
    h.install_policy(policy());
    let ctx = h
        .load_app_signed(&spec(), UNSIGNED_JAR, &trust_key1())
        .expect("the unsigned app loads (status, not fault)");
    let record = h.session.context(ctx).expect("context record");
    assert_eq!(record.signature, SignatureStatus::Unsigned);
    assert!(record.prf.is_empty(), "no PRF → no requests");

    drive_to_done(&mut h, ctx);
    let captured = h.captured();
    assert!(captured.contains("perm:cast:ok"), "{captured}");
    // Written out, so that a change to `denial_message` fails this test.
    assert!(
        captured.contains(
            "perm:denied:bdj permission denied: javax/tv/media/MediaSelectPermission"
        ),
        "the pinned denial message must be observed verbatim, got {captured}"
    );
    assert!(
        !captured.contains("perm:escaped:"),
        "nothing but the SecurityException may cross the boundary, got {captured}"
    );
    assert!(
        !captured.contains("perm:granted"),
        "the gated call must not be granted, got {captured}"
    );

    let lines = permission_lines(&h);
    assert_eq!(lines.len(), 1, "exactly one permission line, got {lines:?}");
    assert_eq!(lines[0].level, "warn");
    assert_eq!(
        lines[0].msg,
        format!("permission denied: {GATED} {IDENTITY}")
    );
    h.release_app(ctx);
}

#[test]
fn valid_with_prf_is_granted_through() {
    let mut h = world();
    seed_prf(&h, PRF_REQUEST);
    h.install_policy(policy());
    let ctx = h
        .load_app_signed(&spec(), VALID_JAR, &trust_key1())
        .expect("valid.jar loads");
    let record = h.session.context(ctx).expect("context record");
    assert_eq!(record.signature, SignatureStatus::Valid);
    assert_eq!(
        record.prf,
        vec!["javax/tv/media/MediaSelectPermission".to_string()],
        "the dotted PRF line normalises to the internal form"
    );

    drive_to_done(&mut h, ctx);
    let captured = h.captured();
    assert!(captured.contains("perm:granted"), "{captured}");
    assert!(!captured.contains("perm:denied:"), "{captured}");

    let lines = permission_lines(&h);
    assert_eq!(lines.len(), 1, "exactly one permission line, got {lines:?}");
    assert_eq!(lines[0].level, "info");
    assert_eq!(lines[0].msg, format!("permission granted: {GATED} {IDENTITY}"));
    h.release_app(ctx);
}

#[test]
fn no_policy_is_permissive_by_default() {
    let mut h = world();
    let ctx = h
        .load_app_signed(&spec(), UNSIGNED_JAR, &trust_key1())
        .expect("loads");
    drive_to_done(&mut h, ctx);
    let captured = h.captured();
    assert!(
        captured.contains("perm:granted"),
        "the permissive default must allow the gated call, got {captured}"
    );
    let lines = permission_lines(&h);
    assert_eq!(lines.len(), 1, "got {lines:?}");
    assert_eq!(lines[0].level, "info");
    h.release_app(ctx);
}

#[test]
fn released_context_faults_clean_at_the_tier() {
    let mut h = world();
    h.install_policy(policy());
    let ctx = h
        .load_app_signed(&spec(), UNSIGNED_JAR, &trust_key1())
        .expect("loads");
    drive_to_done(&mut h, ctx);
    h.release_app(ctx);

    let r = h.machine.call_method(
        ctx,
        "checkPermission",
        "(Ljava/security/Permission;)V",
        &[Value::Ref(JRef::NULL)],
    );
    match r {
        Err(VmError::Java(JavaFault::IllegalStateException { what })) => {
            assert!(what.contains("no live context"), "{what}");
        }
        other => panic!("the released context must fault cleanly, got {other:?}"),
    }
}

#[test]
fn linkage_failure_is_a_distinct_clean_fault() {
    let mut h = world();
    let name = h
        .machine
        .new_string_obj("javax/tv/media/MediaSelectMissing")
        .expect("string object");
    match h.machine.invoke_static(
        "java/lang/Class",
        "forName",
        "(Ljava/lang/String;)Ljava/lang/Class;",
        &[Value::Ref(name)],
    ) {
        Err(VmError::Thrown(t)) => assert_eq!(t.class_name, "java/lang/ClassNotFoundException"),
        other => panic!("the missing class must fault cleanly, got {other:?}"),
    }
}

#[test]
fn prf_absent_is_not_an_error() {
    let mut h = world();
    let ctx = h.load_app(&spec());
    let record = h.session.context(ctx).expect("context record");
    assert!(record.prf.is_empty());
    h.release_app(ctx);
}

#[test]
fn malformed_prf_is_a_clean_err() {
    let mut h = world();
    seed_prf(&h, b"# a comment\nnot a name !!\n");
    let err = h
        .load_app_signed(&spec(), VALID_JAR, &trust_key1())
        .expect_err("the malformed PRF must fault the load");
    match &err {
        BdjError::Java(m) => {
            assert!(
                m.contains("malformed permission request file, line 2"),
                "{m}"
            );
            assert!(m.contains("not a permission class name"), "{m}");
        }
        other => panic!("expected the clean PRF fault, got {other:?}"),
    }
}

#[test]
fn parse_prf_contract() {
    assert_eq!(parse_prf(b"").unwrap(), Vec::<String>::new());
    assert_eq!(
        parse_prf(b"# only\n\n   \n# comments\n").unwrap(),
        Vec::<String>::new()
    );
    // Dots become slashes, spaces are trimmed and duplicates are dropped.
    assert_eq!(
        parse_prf(b"javax.tv.media.MediaSelectPermission  \njavax/tv/media/MediaSelectPermission\n")
            .unwrap(),
        vec![GATED.to_string()]
    );
    match parse_prf(b"ok/name\nbad name\n") {
        Err(PrfError { line, what }) => {
            assert_eq!(line, 2);
            assert!(what.contains("not a permission class name"), "{what}");
        }
        Ok(other) => panic!("expected the line-2 fault, got {other:?}"),
    }
    assert!(parse_prf(b"javax..tv\n").is_err());
    assert!(parse_prf(b"/javax/tv\n").is_err());
    // Reported for the whole file, as line 0.
    match parse_prf(&[0xff, 0xfe, 0x00]) {
        Err(PrfError { line, .. }) => assert_eq!(line, 0),
        Ok(other) => panic!("expected the encoding fault, got {other:?}"),
    }
    // One line over the limit.
    let mut many = Vec::new();
    for _ in 0..65 {
        many.extend_from_slice(b"n/a\n");
    }
    assert!(parse_prf(&many).is_err());
    // One byte over the limit.
    let big = vec![b'x'; 4097];
    match parse_prf(&big) {
        Err(PrfError { line, .. }) => assert_eq!(line, 0),
        Ok(other) => panic!("expected the size fault, got {other:?}"),
    }
}

#[test]
fn prf_placement() {
    assert_eq!(prf_path("/bd/home"), "/bd/home/xlet.prf");
    assert_eq!(prf_path("/bd/home/"), "/bd/home/xlet.prf");
    assert_eq!(prf_path(""), "/xlet.prf");
}

fn record_with(status: SignatureStatus, prf: &[&str]) -> CtxRecord {
    CtxRecord {
        oid: 0x1,
        aid: 0x1,
        group_name: CtxRecord::group_name_for(0x1, 0x1),
        home: HOME.to_string(),
        xlet_class: XLET.to_string(),
        args: vec![],
        scope: bdj_vm::resolve::ScopeId::ROOT,
        signature: status,
        prf: prf.iter().map(|s| s.to_string()).collect(),
        released: false,
        callback_q: JRef::NULL,
        media_q: JRef::NULL,
        user_q: JRef::NULL,
        awt_q: JRef::NULL,
        group: JRef::NULL,
        proxy: None,
        tv_timer: None,
        globals: vec![],
    }
}

#[test]
fn seam_default_is_permissive() {
    let session = Session::new();
    let rec = record_with(SignatureStatus::Unsigned, &[]);
    check_permission(&session, &rec, GATED).expect("the default must permit");
}

#[test]
fn seam_denial_carries_the_pinned_message() {
    let session = Session::new();
    session.set_disc_policy(Some(policy()));
    let rec = record_with(SignatureStatus::Unsigned, &[]);
    match check_permission(&session, &rec, GATED) {
        Err(JavaFault::SecurityException { what }) => {
            assert_eq!(what, "bdj permission denied: javax/tv/media/MediaSelectPermission");
            assert_eq!(what, denial_message(GATED));
        }
        other => panic!("expected the pinned SecurityException, got {other:?}"),
    }
}

#[test]
fn seam_grant_valid_and_requested() {
    let session = Session::new();
    session.set_disc_policy(Some(policy()));
    let rec = record_with(SignatureStatus::Valid, &[GATED]);
    check_permission(&session, &rec, GATED).expect("Valid + requested must grant");
}

/// A request alone is not enough: the signature must be valid too.
#[test]
fn seam_status_half_denies_tampered() {
    let session = Session::new();
    session.set_disc_policy(Some(policy()));
    let rec = record_with(SignatureStatus::Tampered, &[GATED]);
    assert!(check_permission(&session, &rec, GATED).is_err());
}

#[test]
fn seam_non_gated_names_pass() {
    let session = Session::new();
    session.set_disc_policy(Some(policy()));
    let rec = record_with(SignatureStatus::Unsigned, &[]);
    check_permission(&session, &rec, "org/dvb/user/UserPreferencePermission")
        .expect("a non-gated class passes under the fixture policy");
}

#[test]
fn vocabulary_is_linkable() {
    let mut h = world();
    for name in bdj_platform::permissions::PERMISSION_VOCAB {
        let obj = h.machine.new_string_obj(name).expect("string object");
        match h.machine.invoke_static(
            "java/lang/Class",
            "forName",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[Value::Ref(obj)],
        ) {
            Ok(_) => {}
            other => panic!("{} must link, got {other:?}", name),
        }
    }
}

#[test]
fn signing_channel_is_untouched() {
    let mut h = world();
    h.install_policy(policy());
    let _ctx = h
        .load_app_signed(&spec(), VALID_JAR, &trust_key1())
        .expect("loads");
    let signing: Vec<LogLine> = h
        .drain_log()
        .into_iter()
        .filter(|l| l.name == SIGNING_LOGGER)
        .collect();
    assert_eq!(signing.len(), 1, "got {signing:?}");
    assert_eq!(signing[0].msg, "signature status: Valid (00000001.00000001 rights/PermissionsXlet)");
}