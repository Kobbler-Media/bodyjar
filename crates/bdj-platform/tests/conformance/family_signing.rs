//! Signature status against player profile. /PERSISTENT depends on the profile only. The permission
//! needs a valid signature and a request in the PRF.
//!
//! CONFORMANCE-CELL: family-signing
//! SPEC-SOURCE: libbluray player_settings.h:151-153, Libbluray.java:321-327
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: policy.rs persistent_store >= 2 to >= 1 reddens the 1.0 and 1.1 rows

use bdj_platform::navigator::NavCall;
use bdj_platform::signing::TrustList;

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

use conformance_harness::ConformanceHarness;
use family_fixture::Family;

const FAMILY: Family = Family::Signing;

const VALID_JAR: &[u8] = include_bytes!("../rights/jars/valid.jar");
const UNSIGNED_JAR: &[u8] = include_bytes!("../rights/jars/unsigned.jar");
const TAMPERED_JAR: &[u8] = include_bytes!("../rights/jars/tampered.jar");
const UNKNOWN_JAR: &[u8] = include_bytes!("../rights/jars/unknown.jar");
const TRUST_KEY1: &[u8] = include_bytes!("../rights/trust/key1.der");

const PERMISSION_DENIED: &str =
    "sg:permission:denied:bdj permission denied: javax/tv/media/MediaSelectPermission";
const PERSISTENT_DENIED: &str =
    "sg:root-persistent:java.lang.SecurityException:bdj storage denied: /PERSISTENT";

struct Row {
    label: &'static str,
    /// `None` takes the profile from the disc.
    psr31: Option<i32>,
    jar: &'static [u8],
    valid: bool,
    /// Puts a PRF that requests the permission in the application's home.
    seed_prf: bool,
}

const ROWS: &[Row] = &[
    Row { label: "1.0-unsigned", psr31: Some(0x0000_0100), jar: UNSIGNED_JAR, valid: false, seed_prf: false },
    Row { label: "1.1-unsigned", psr31: Some(0x0001_0110), jar: UNSIGNED_JAR, valid: false, seed_prf: false },
    Row { label: "2.0-unsigned", psr31: None, jar: UNSIGNED_JAR, valid: false, seed_prf: false },
    Row { label: "2.0-valid", psr31: None, jar: VALID_JAR, valid: true, seed_prf: true },
    Row { label: "2.0-unknown", psr31: None, jar: UNKNOWN_JAR, valid: false, seed_prf: false },
    Row { label: "2.0-tampered", psr31: None, jar: TAMPERED_JAR, valid: false, seed_prf: false },
];

fn assert_row(row: &Row) {
    let launch = match row.psr31 {
        Some(psr31) => FAMILY.launch_seeded_with(psr31, row.jar, &[]),
        // Checked against key 1 only, so the JAR signed with key 2 has an unknown signer.
        None => {
            let ch = ConformanceHarness::new(&FAMILY.disc_image(), FAMILY.fixture_classes())
                .expect("the factory-minted image opens through the full path");
            let trust = TrustList::from_certs(vec![TRUST_KEY1.to_vec()]);
            FAMILY.drive_with(ch, row.seed_prf, row.jar, &trust)
        }
    };

    let result = launch.ch.result();

    let family_1x = row.psr31.is_some();
    let psr31_line = format!(
        "sg:psr31:{}",
        match row.psr31 {
            Some(0x0000_0100) => "100",
            Some(0x0001_0110) => "10110",
            _ => "30200",
        }
    );
    let mut expected = vec![
        psr31_line,
        if row.valid {
            "sg:permission:granted".to_string()
        } else {
            PERMISSION_DENIED.to_string()
        },
        "sg:root-local:/LOCAL".to_string(),
        "sg:local-roundtrip:2:13".to_string(),
    ];
    if family_1x {
        expected.push(PERSISTENT_DENIED.to_string());
    } else {
        expected.push("sg:root-persistent:/PERSISTENT".to_string());
        expected.push("sg:persistent-roundtrip:2:13".to_string());
    }
    expected.push("sg:done".to_string());
    assert_eq!(result.lines, expected, "row {} mismatch; captured:\n{:?}", row.label, result.lines);

    let policy = launch
        .ch
        .harness
        .session
        .disc_policy()
        .expect("the load seam installed a derived policy");
    assert_eq!(
        policy.profile_family,
        if family_1x { 1 } else { 2 },
        "row {}",
        row.label
    );
    assert_eq!(policy.persistent_store, !family_1x, "row {}", row.label);
    assert!(policy.local_store);
    assert_eq!(
        policy.requested.len(),
        usize::from(row.seed_prf),
        "row {} (the PRF half)",
        row.label
    );

    // Only the launch from the disc reads the BDJO.
    let mut trace = vec![NavCall::ReadReg {
        kind: bdj_platform::navigator::Reg::Psr,
        num: 31,
    }];
    if !family_1x {
        trace.insert(
            0,
            NavCall::Bdjo { name: "00001".to_string() },
        );
    }
    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        trace,
        "row {}",
        row.label
    );

    assert!(result.media_ring.is_empty(), "row {}: {:?}", row.label, result.media_ring);
    assert_eq!(
        result.psr31,
        row.psr31.unwrap_or(0x0003_0200),
        "row {}",
        row.label
    );
}

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("family_signing.rs"))
        .expect("this file carries a valid CONFORMANCE header");
    assert_eq!(header.cell, "family-signing");
    assert!(header.observes("lines") && header.observes("navcalls"));
    assert!(header.observes("media") && header.observes("psr31"));
    assert!(!header.reds.is_empty());
}

#[test]
fn unsigned_rows_under_every_profile() {
    for row in ROWS.iter().filter(|r| *r.jar == *UNSIGNED_JAR) {
        assert_row(row);
    }
}

#[test]
fn signed_rows_under_2_0() {
    for row in ROWS
        .iter()
        .filter(|r| *r.jar != *UNSIGNED_JAR)
    {
        assert_row(row);
    }
}