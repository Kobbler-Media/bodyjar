//! Signature status of each fixture JAR. gen.sh makes the JARs with two test keys.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_platform::harness::Harness;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::session::{BdjError, CtxRecord};
use bdj_platform::signing::{
    verify_jar, SignatureStatus, TrustList, SIGNING_LOGGER,
};
use bdj_platform::MockNavigator;
use bdj_vm::mem::JRef;

const XLET: &str = "rights/StatusXlet";
/// Value of `org.dvb.application.AppProxy.PAUSED`.
const PAUSED: i32 = 3;
/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![(
        "rights/StatusXlet",
        include_bytes!("classes/rights/StatusXlet.class").to_vec(),
    )]
}

fn spec() -> AppSpec {
    AppSpec {
        oid: 0x1,
        aid: 0x1,
        xlet_class: XLET.to_string(),
        home: "/bd/home".to_string(),
        args: vec![],
        scope: None,
    }
}

/// Holds only test key 1.
fn trust_key1() -> TrustList {
    TrustList::from_certs(vec![include_bytes!("trust/key1.der").to_vec()])
}

const VALID_JAR: &[u8] = include_bytes!("jars/valid.jar");
const TAMPERED_JAR: &[u8] = include_bytes!("jars/tampered.jar");
const TAMPERED2_JAR: &[u8] = include_bytes!("jars/tampered2.jar");
const UNKNOWN_JAR: &[u8] = include_bytes!("jars/unknown.jar");
const UNSIGNED_JAR: &[u8] = include_bytes!("jars/unsigned.jar");
const MALFORMED_JAR: &[u8] = include_bytes!("jars/malformed.jar");

fn world() -> Harness {
    let h = Harness::new(fixture_classes());
    let nav = Arc::new(Mutex::new(MockNavigator::new()));
    let _handle: i64 = h.open(nav);
    h
}

fn expected_line(status: &str) -> String {
    format!("signature status: {status} (00000001.00000001 rights/StatusXlet)")
}

fn load_signed(
    jar_bytes: &[u8],
    trust: &TrustList,
) -> (Harness, Result<JRef, BdjError>, Vec<bdj_platform::session::LogLine>) {
    let mut h = world();
    let result = h.load_app_signed(&spec(), jar_bytes, trust);
    let lines: Vec<_> = h
        .drain_log()
        .into_iter()
        .filter(|l| l.name == SIGNING_LOGGER)
        .collect();
    (h, result, lines)
}

#[test]
fn valid_jar_is_valid_and_loads() {
    let (mut h, result, lines) = load_signed(VALID_JAR, &trust_key1());
    let ctx = result.expect("valid.jar must load through the signed seam");

    let record: CtxRecord =
        h.session.context(ctx).expect("context record");
    assert_eq!(
        record.signature,
        SignatureStatus::Valid,
        "valid.jar under its own trust list must be Valid"
    );

    assert_eq!(
        lines.len(),
        1,
        "exactly one signing line, got {lines:?}"
    );
    assert_eq!(lines[0].level, "info");
    assert_eq!(lines[0].msg, expected_line("Valid"));

    h.init_app(ctx);
    assert!(
        h.wait_state(ctx, PAUSED, WATCHDOG),
        "the valid fixture must load and init like any app"
    );
}

/// One byte of an entry digest in the manifest is flipped.
#[test]
fn tampered_manifest_jar_is_tampered() {
    let (h, result, lines) = load_signed(TAMPERED_JAR, &trust_key1());
    let ctx = result.expect("tampered.jar must still load (status, not fault)");

    assert_eq!(
        lines.len(),
        1,
        "exactly one signing line, got {lines:?}"
    );
    assert_eq!(lines[0].msg, expected_line("Tampered"));
    let record: CtxRecord = h.session.context(ctx).expect("context record");
    assert_eq!(record.signature, SignatureStatus::Tampered);
}

/// One byte of the signature block is flipped.
#[test]
fn tampered_block_jar_is_tampered() {
    let (h, result, lines) = load_signed(TAMPERED2_JAR, &trust_key1());
    let ctx = result.expect("tampered2.jar must still load (status, not fault)");

    assert_eq!(
        lines.len(),
        1,
        "exactly one signing line, got {lines:?}"
    );
    assert_eq!(lines[0].msg, expected_line("Tampered"));
    let record: CtxRecord = h.session.context(ctx).expect("context record");
    assert_eq!(record.signature, SignatureStatus::Tampered);
}

/// Correctly signed, but with key 2, which is not trusted.
#[test]
fn unknown_signer_jar_is_unknown() {
    let (h, result, lines) = load_signed(UNKNOWN_JAR, &trust_key1());
    let ctx = result.expect("unknown.jar must load (status, not fault)");

    assert_eq!(
        lines.len(),
        1,
        "exactly one signing line, got {lines:?}"
    );
    assert_eq!(lines[0].msg, expected_line("UnknownSigner"));
    let record: CtxRecord = h.session.context(ctx).expect("context record");
    assert_eq!(record.signature, SignatureStatus::UnknownSigner);
}

#[test]
fn unsigned_jar_is_unsigned() {
    let (h, result, lines) = load_signed(UNSIGNED_JAR, &trust_key1());
    let ctx = result.expect("unsigned.jar must load");

    assert_eq!(
        lines.len(),
        1,
        "exactly one signing line, got {lines:?}"
    );
    assert_eq!(lines[0].msg, expected_line("Unsigned"));
    let record: CtxRecord = h.session.context(ctx).expect("context record");
    assert_eq!(record.signature, SignatureStatus::Unsigned);
}

#[test]
fn plain_load_defaults_to_unsigned() {
    let mut h = world();
    let ctx = h.load_app(&spec());
    let record: CtxRecord = h.session.context(ctx).expect("context record");
    assert_eq!(
        record.signature,
        SignatureStatus::Unsigned,
        "the plain load must default to Unsigned"
    );
}

/// The .SF file has no `Key: Value` line.
#[test]
fn malformed_meta_inf_is_a_clean_error() {
    let mut h = world();
    let result = h.load_app_signed(&spec(), MALFORMED_JAR, &trust_key1());
    let err = result.expect_err("the garbage .SF must fault cleanly");
    let msg = format!("{err}");
    assert!(
        msg.contains("jar signature"),
        "the fault must name the signing seam: {msg}"
    );
    assert!(
        h.drain_log()
            .iter()
            .all(|l| l.name != SIGNING_LOGGER),
        "a malformed JAR must not produce a status line"
    );
}

#[test]
fn empty_trust_list_fails_closed() {
    let status = verify_jar(VALID_JAR, &TrustList::empty())
        .expect("the structure is well-formed; only trust is missing");
    assert_ne!(
        status,
        SignatureStatus::Valid,
        "an empty trust list must never yield Valid"
    );
    assert_eq!(status, SignatureStatus::UnknownSigner);

    let (h, result, lines) = load_signed(VALID_JAR, &TrustList::empty());
    let ctx = result.expect("must load");
    let record: CtxRecord = h.session.context(ctx).expect("context record");
    assert_eq!(record.signature, SignatureStatus::UnknownSigner);
    assert_eq!(lines[0].msg, expected_line("UnknownSigner"));
}

#[test]
fn verify_jar_status_table_on_fixtures() {
    let trust = trust_key1();
    assert_eq!(verify_jar(VALID_JAR, &trust).unwrap(), SignatureStatus::Valid);
    assert_eq!(
        verify_jar(TAMPERED_JAR, &trust).unwrap(),
        SignatureStatus::Tampered
    );
    assert_eq!(
        verify_jar(TAMPERED2_JAR, &trust).unwrap(),
        SignatureStatus::Tampered
    );
    assert_eq!(
        verify_jar(UNKNOWN_JAR, &trust).unwrap(),
        SignatureStatus::UnknownSigner
    );
    assert_eq!(
        verify_jar(UNSIGNED_JAR, &trust).unwrap(),
        SignatureStatus::Unsigned
    );
    assert!(verify_jar(MALFORMED_JAR, &trust).is_err());
}

#[test]
fn truncated_and_flipped_jars_never_panic() {
    let trust = trust_key1();
    for jar in [
        VALID_JAR,
        TAMPERED_JAR,
        TAMPERED2_JAR,
        UNKNOWN_JAR,
        UNSIGNED_JAR,
        MALFORMED_JAR,
    ] {
        let len = jar.len();
        for cut in [0, 1, len / 4, len / 2, len - 1, len] {
            let _ = verify_jar(&jar[..cut], &trust);
        }
        for pos in [0, len / 3, (2 * len) / 3, len - 1] {
            let mut flipped = jar.to_vec();
            flipped[pos] ^= 0x01;
            let _ = verify_jar(&flipped, &trust);
        }
    }
}

