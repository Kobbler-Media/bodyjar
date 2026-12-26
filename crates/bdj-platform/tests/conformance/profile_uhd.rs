//! Profile 6 (UHD), derived from index version "0300".
//!
//! CONFORMANCE-CELL: profile-uhd
//! SPEC-SOURCE: libbluray bluray.c:1174-1185, register.c:579-616, player_settings.h:157
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: policy.rs hidden_packages >= 3 to > 3 reddens the visibility check
//! TICKET: the 4K registers hold libbluray's placeholders, not a real player's values

use bdj_disc::PlayerProfile;

use bdj_platform::navigator::{NavCall, Reg};
use bdj_platform::permissions::PERMISSION_LOGGER;
use bdj_platform::session::LogLine;

#[path = "disc_factory.rs"]
mod disc_factory;
#[path = "conformance_harness.rs"]
mod conformance_harness;
#[path = "expectations.rs"]
mod expectations;
#[path = "../playback/fixture_disc.rs"]
mod fixture_disc;
#[path = "../formats/fixture.rs"]
mod profile_fixture;

use conformance_harness::ConformanceHarness;
use profile_fixture::Row;

const ROW: Row = Row::Uhd;

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("profile_uhd.rs"))
        .expect("this file carries a valid CONFORMANCE header");
    assert_eq!(header.cell, "profile-uhd");
    assert!(header.observes("lines") && header.observes("navcalls"));
    assert!(header.observes("media") && header.observes("psr31"));
    assert!(header.ticket.is_some(), "the cell names what is unchecked");
    assert!(!header.reds.is_empty());
}

#[test]
fn disc_open_row_lands_the_uhd_register_set() {
    let ch = ConformanceHarness::new(
        &ROW.disc_image_with(&ROW.disc_bits()),
        ROW.fixture_classes(),
    )
    .expect("the factory-minted image opens through the full path");

    let result = ch.result();

    assert_eq!(result.psr31, 0x0000_0310, "the UHD profile word");
    assert_eq!(ch.read_psr(31), 0x0000_0310, "the trait's read path agrees");
    assert_eq!(result.profile, PlayerProfile::ProfileUHD);

    // libbluray writes 0xffffffff to PSR25 to PSR27, marked TODO (register.c:597-604).
    assert_eq!(ch.read_psr(25), -1, "PSR25 the 0xffffffff placeholder");
    assert_eq!(ch.read_psr(26), -1, "PSR26 the 0xffffffff placeholder");
    assert_eq!(ch.read_psr(27), -1, "PSR27 the 0xffffffff placeholder");
    assert_eq!(ch.read_psr(28), 0, "PSR28 the SDR-conversion preference");

    // Written only for a 2.x index (bluray.c:1181-1182).
    for num in 21..=24 {
        assert_eq!(ch.read_psr(num), 0, "PSR{num} stays at its default");
    }

    assert!(result.lines.is_empty(), "lines: {:?}", result.lines);
    assert!(result.media_ring.is_empty(), "media: {:?}", result.media_ring);
    assert_eq!(
        result.nav_calls.as_deref(),
        Some(&[][..]),
        "the disc-open path rides the settings channel, not the navigator"
    );

    assert_eq!(result.titles.len(), 3, "titles: {:?}", result.titles);
    assert!(
        result.titles.iter().all(|(_, pls)| pls == &vec![800]),
        "every title spans the disc's one playlist: {:?}",
        result.titles
    );
    assert_eq!(result.playlists, vec![(800, 1, 1)], "the 00800 geometry");
    let classes: Vec<&(String, String)> = result.bdjo_classes.iter().collect();
    assert_eq!(classes.len(), 1);
    assert_eq!(classes[0], &("00001".to_string(), ROW.xlet().to_string()));
}

/// The 3D check needs '2' as the second version digit, so a "0300" disc never gets the 3D registers
/// (bluray.c:1181-1182).
#[test]
fn uhd_with_content_flag_is_uhd_only() {
    let bits = disc_factory::DiscProfileBits {
        index_version: 0x3033_3030, // "0300"
        content_exist_flag: true,
        initial_output_mode: true,
    };
    let opened = conformance_harness::open_disc(&ROW.disc_image_with(&bits))
        .expect("the disc opens");

    assert_eq!(opened.profile, PlayerProfile::ProfileUHD);
    assert_eq!(opened.psr(31), 0x0000_0310);

    assert_eq!(opened.psr(25), -1);
    assert_eq!(opened.psr(28), 0);

    for num in 21..=24 {
        assert_eq!(opened.psr(num), 0, "PSR{num}");
    }
}

#[test]
fn the_uhd_probe_reads_the_derived_register_set() {
    let launch = ROW.launch(&ROW.disc_bits());
    let result = launch.ch.result();

    let expected_lines = vec![
        "p4k:start".to_string(),
        "p4k:psr31:310".to_string(),
        "p4k:psr25:ffffffff".to_string(),
        "p4k:psr26:ffffffff".to_string(),
        "p4k:psr27:ffffffff".to_string(),
        "p4k:psr28:0".to_string(),
        "p4k:local:/LOCAL".to_string(),
        "p4k:persistent:/PERSISTENT".to_string(),
        "p4k:done".to_string(),
    ];
    assert_eq!(result.lines, expected_lines);

    // The first call is the launch reading the application from the disc.
    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        vec![
            NavCall::Bdjo { name: "00001".to_string() },
            NavCall::ReadReg { kind: Reg::Psr, num: 31 },
            NavCall::ReadReg { kind: Reg::Psr, num: 25 },
            NavCall::ReadReg { kind: Reg::Psr, num: 26 },
            NavCall::ReadReg { kind: Reg::Psr, num: 27 },
            NavCall::ReadReg { kind: Reg::Psr, num: 28 },
        ],
        "the seam's call sequence"
    );

    assert!(result.media_ring.is_empty(), "the probe emits no media");

    assert_eq!(result.psr31, 0x0000_0310);
    assert_eq!(launch.ch.read_psr(31), 0x0000_0310);

    // The family comes from the index. Decoding PSR31 would give family 1, because its profile code
    // is 0.
    assert_eq!(launch.ch.profile, PlayerProfile::ProfileUHD);
    let policy = launch
        .ch
        .harness
        .session
        .disc_policy()
        .expect("the load seam installed a derived policy");
    assert_eq!(policy.profile_family, 3, "UHD is the family-3 era");
    assert!(policy.persistent_store, "family 3 opens /PERSISTENT");
    assert!(policy.local_store);

    let derived: Vec<LogLine> = launch
        .ch
        .harness
        .drain_log()
        .into_iter()
        .filter(|l| l.name == PERMISSION_LOGGER && l.msg.starts_with("policy derived:"))
        .collect();
    assert_eq!(derived.len(), 1, "ring: {:?}", derived);
    assert_eq!(
        derived[0].msg,
        "policy derived: family 3, status Unsigned, prf 0, gated 4, \
         network no, /LOCAL yes, /PERSISTENT yes \
         (0000001c.00000001 formats/ProfileUHDXlet)"
    );
    assert_eq!(derived[0].level, "info");
}

#[test]
fn family_3_visibility_exposes_uhd() {
    let launch = ROW.launch(&ROW.disc_bits());

    let rec = launch
        .ch
        .harness
        .session
        .context(launch.ctx)
        .expect("the context record exists");

    assert!(
        bdj_platform::policy::check_visibility(
            &launch.ch.harness.session,
            &rec,
            "org/blurayx/uhd/ti/UHDCodingType",
        )
        .is_ok(),
        "the UHD era exposes org.blurayx.uhd"
    );
    assert!(
        bdj_platform::policy::check_visibility(
            &launch.ch.harness.session,
            &rec,
            "org/blurayx/s3d/ti/S3DCodingType",
        )
        .is_ok()
    );

    let lines: Vec<LogLine> = launch
        .ch
        .harness
        .drain_log()
        .into_iter()
        .filter(|l| l.name == PERMISSION_LOGGER)
        .collect();
    assert!(
        lines.iter().any(
            |l| l.msg == "package exposed: org.blurayx.uhd.ti \
                       (0000001c.00000001 formats/ProfileUHDXlet)"
                && l.level == "info"
        ),
        "ring: {lines:?}"
    );
}