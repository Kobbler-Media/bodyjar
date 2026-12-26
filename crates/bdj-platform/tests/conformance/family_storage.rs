//! Local and persistent storage, and how the profile limits them.
//!
//! CONFORMANCE-CELL: family-storage
//! SPEC-SOURCE: the storage table of policy.rs, tests/basics/storage.rs
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: policy.rs persistent_store >= 2 to >= 3 reddens the 2.0 row
//! TICKET: libbluray's _overlay_open_dir disc_root handling is not checked against a real disc

use bdj_disc::PlayerProfile;
use bdj_platform::navigator::NavCall;
use bdj_vm::Vfs;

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

use family_fixture::Family;

const FAMILY: Family = Family::Storage;

/// Bytes 1 to 32, so the sum below can be checked by hand.
const DISC_SEED: &[u8] = &[1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32];

const SEED_SUM: i32 = 528;

fn disc_view() -> Vec<(&'static str, Vec<u8>)> {
    vec![("/BDMV/index.bdmv", DISC_SEED.to_vec())]
}

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("family_storage.rs"))
        .expect("this file carries a valid CONFORMANCE header");
    assert_eq!(header.cell, "family-storage");
    assert!(header.observes("lines") && header.observes("navcalls"));
    assert!(header.observes("media") && header.observes("psr31"));
    assert!(header.ticket.is_some(), "the cell feeds the disc_root quirk ticket");
    assert!(!header.reds.is_empty());
}

#[test]
fn path_policy_is_observable_when_the_root_is_open() {
    let launch = FAMILY.drive(
        conformance_harness::ConformanceHarness::new(
            &FAMILY.disc_image(),
            FAMILY.fixture_classes(),
        )
        .expect("the factory-minted image opens through the full path"),
        false,
        &disc_view(),
    );

    assert_eq!(launch.spec.oid, 0x001C, "the BDJO's org id, read back");
    assert_eq!(launch.spec.xlet_class, "services/StoreXlet");

    let result = launch.ch.result();

    let expected = vec![
        "st:root-local:/LOCAL".to_string(),
        "st:local-roundtrip:3:6:true".to_string(),
        "st:root-persistent:/PERSISTENT".to_string(),
        "st:persist-path:/PERSISTENT/data.bin".to_string(),
        "st:persist-roundtrip:3:24".to_string(),
        "st:path-escape:iae".to_string(),
        "st:path-absolute:iae".to_string(),
        "st:path-empty:iae".to_string(),
        "st:path-clean:/PERSISTENT/a/b.bin".to_string(),
        format!("st:disc-read:32:{SEED_SUM}"),
        "st:disc-delete:false".to_string(),
        "st:done".to_string(),
    ];
    assert_eq!(result.lines, expected, "captured:\n{:?}", result.lines);

    // Storage never asks the navigator. The one call is the launch.
    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        vec![NavCall::Bdjo { name: "00001".to_string() }],
    );

    assert!(result.media_ring.is_empty(), "media: {:?}", result.media_ring);
    assert_eq!(launch.ch.profile, PlayerProfile::Profile2);
    assert_eq!(result.psr31, 0x0003_0200);

    assert!(
        !launch
            .ch
            .harness
            .platform_vfs()
            .overlay()
            .exists("/LOCAL/note.txt"),
        "the local round-trip deleted its file"
    );
}

/// A closed root is refused before its path is checked.
#[test]
fn the_denial_gate_sits_above_the_path_policy() {
    let launch = FAMILY.launch_seeded_with(
        0x0001_0110,
        &FAMILY.unsigned_jar(),
        &disc_view(),
    );
    let result = launch.ch.result();

    let expected = vec![
        "st:root-local:/LOCAL".to_string(),
        "st:local-roundtrip:3:6:true".to_string(),
        "st:root-persistent:java.lang.SecurityException:bdj storage denied: /PERSISTENT".to_string(),
        "st:path-escape:java.lang.SecurityException:bdj storage denied: /PERSISTENT".to_string(),
        "st:path-absolute:java.lang.SecurityException:bdj storage denied: /PERSISTENT".to_string(),
        "st:path-empty:java.lang.SecurityException:bdj storage denied: /PERSISTENT".to_string(),
        "st:path-clean:java.lang.SecurityException:bdj storage denied: /PERSISTENT".to_string(),
        format!("st:disc-read:32:{SEED_SUM}"),
        "st:disc-delete:false".to_string(),
        "st:done".to_string(),
    ];
    assert_eq!(result.lines, expected, "captured:\n{:?}", result.lines);

    let policy = launch
        .ch
        .harness
        .session
        .disc_policy()
        .expect("the load seam installed a derived policy");
    assert_eq!(policy.profile_family, 1);
    assert!(!policy.persistent_store, "family 1 shuts /PERSISTENT");
    assert!(policy.local_store);

    assert_eq!(result.psr31, 0x0001_0110);
}