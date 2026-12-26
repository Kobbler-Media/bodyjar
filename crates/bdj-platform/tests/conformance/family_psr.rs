//! The player registers as an application sees them.
//!
//! CONFORMANCE-CELL: family-psr
//! SPEC-SOURCE: libbluray register.c:454-465 (read-only set), player_settings.h:151-153
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: registers.rs mapped_event 102 to 101 reddens the ps:psr102 line

use bdj_disc::PlayerProfile;
use bdj_platform::navigator::{NavCall, Reg};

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

const FAMILY: Family = Family::Psr;

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("family_psr.rs"))
        .expect("this file carries a valid CONFORMANCE header");
    assert_eq!(header.cell, "family-psr");
    assert!(header.observes("lines") && header.observes("navcalls"));
    assert!(header.observes("media") && header.observes("psr31"));
    assert!(!header.reds.is_empty());
}

/// The PSR102 event goes straight to the listener, so the media queue stays empty.
#[test]
fn store_contract_on_the_2_0_world() {
    let launch = FAMILY.launch(false);

    assert_eq!(launch.spec.oid, 0x001C, "the BDJO's org id, read back");
    assert_eq!(launch.spec.xlet_class, "services/PsrXlet");

    let result = launch.ch.result();

    // PSR4 is outside the read-only set, so its write lands.
    let expected = vec![
        "ps:init".to_string(),
        "ps:start".to_string(),
        "ps:psr31:30200".to_string(),
        "ps:def:0=1 1=ff 4=ffff 13=ff".to_string(),
        "ps:gpr-default:0".to_string(),
        "ps:gpr-roundtrip:42".to_string(),
        "ps:psr31-refused:30200".to_string(),
        "ps:psr13-refused:ff".to_string(),
        "ps:psr4-wrote:7".to_string(),
        "ps:psr102:77".to_string(),
        "ps:done".to_string(),
    ];
    assert_eq!(result.lines, expected, "captured:\n{:?}", result.lines);

    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        vec![
            NavCall::Bdjo { name: "00001".to_string() },
            NavCall::ReadReg { kind: Reg::Psr, num: 31 },
            NavCall::ReadReg { kind: Reg::Psr, num: 0 },
            NavCall::ReadReg { kind: Reg::Psr, num: 1 },
            NavCall::ReadReg { kind: Reg::Psr, num: 4 },
            NavCall::ReadReg { kind: Reg::Psr, num: 13 },
            NavCall::ReadReg { kind: Reg::Gpr, num: 100 },
            NavCall::WriteReg { kind: Reg::Gpr, num: 100, value: 42, mask: u32::MAX },
            NavCall::ReadReg { kind: Reg::Gpr, num: 100 },
            NavCall::WriteReg { kind: Reg::Psr, num: 31, value: 0x0011_2233, mask: u32::MAX },
            NavCall::ReadReg { kind: Reg::Psr, num: 31 },
            NavCall::WriteReg { kind: Reg::Psr, num: 13, value: 5, mask: u32::MAX },
            NavCall::ReadReg { kind: Reg::Psr, num: 13 },
            NavCall::WriteReg { kind: Reg::Psr, num: 4, value: 7, mask: u32::MAX },
            NavCall::ReadReg { kind: Reg::Psr, num: 4 },
            NavCall::WriteReg { kind: Reg::Psr, num: 102, value: 77, mask: u32::MAX },
        ],
    );

    assert!(result.media_ring.is_empty(), "media: {:?}", result.media_ring);

    assert_eq!(launch.ch.profile, PlayerProfile::Profile2);
    assert_eq!(result.psr31, 0x0003_0200);
    assert_eq!(launch.ch.read_psr(31), 0x0003_0200);
    assert_eq!(launch.ch.read_psr(13), 0xff);
    assert_eq!(launch.ch.read_psr(4), 7);
}

/// Only the PSR31 word differs from the 2.0 disc.
#[test]
fn seeded_1_1_row_carries_the_seeded_word() {
    let launch = FAMILY.launch_seeded(0x0001_0110);
    let result = launch.ch.result();

    let expected = vec![
        "ps:init".to_string(),
        "ps:start".to_string(),
        "ps:psr31:10110".to_string(),
        "ps:def:0=1 1=ff 4=ffff 13=ff".to_string(),
        "ps:gpr-default:0".to_string(),
        "ps:gpr-roundtrip:42".to_string(),
        "ps:psr31-refused:10110".to_string(),
        "ps:psr13-refused:ff".to_string(),
        "ps:psr4-wrote:7".to_string(),
        "ps:psr102:77".to_string(),
        "ps:done".to_string(),
    ];
    assert_eq!(result.lines, expected, "captured:\n{:?}", result.lines);

    // No BDJO read: the seeded launch does not take its identity from the disc.
    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        vec![
            NavCall::ReadReg { kind: Reg::Psr, num: 31 },
            NavCall::ReadReg { kind: Reg::Psr, num: 0 },
            NavCall::ReadReg { kind: Reg::Psr, num: 1 },
            NavCall::ReadReg { kind: Reg::Psr, num: 4 },
            NavCall::ReadReg { kind: Reg::Psr, num: 13 },
            NavCall::ReadReg { kind: Reg::Gpr, num: 100 },
            NavCall::WriteReg { kind: Reg::Gpr, num: 100, value: 42, mask: u32::MAX },
            NavCall::ReadReg { kind: Reg::Gpr, num: 100 },
            NavCall::WriteReg { kind: Reg::Psr, num: 31, value: 0x0011_2233, mask: u32::MAX },
            NavCall::ReadReg { kind: Reg::Psr, num: 31 },
            NavCall::WriteReg { kind: Reg::Psr, num: 13, value: 5, mask: u32::MAX },
            NavCall::ReadReg { kind: Reg::Psr, num: 13 },
            NavCall::WriteReg { kind: Reg::Psr, num: 4, value: 7, mask: u32::MAX },
            NavCall::ReadReg { kind: Reg::Psr, num: 4 },
            NavCall::WriteReg { kind: Reg::Psr, num: 102, value: 77, mask: u32::MAX },
        ],
    );

    // The seed changes the register only, not the profile derived from the disc.
    assert_eq!(result.psr31, 0x0001_0110);
    assert_eq!(launch.ch.read_psr(31), 0x0001_0110);
    assert_eq!(launch.ch.profile, PlayerProfile::Profile2);
    let policy = launch
        .ch
        .harness
        .session
        .disc_policy()
        .expect("the load seam installed a derived policy");
    assert_eq!(policy.profile_family, 1, "the PSR31 decode's family");
}