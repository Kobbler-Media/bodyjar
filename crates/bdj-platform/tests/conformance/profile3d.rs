//! Profile 5 (3D), derived from the disc's content flag. No policy rule depends on 3D.
//!
//! CONFORMANCE-CELL: profile-3d
//! SPEC-SOURCE: libbluray bluray.c:1174-1185, register.c:537-577, player_settings.h:109-155
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: profile.rs ignoring content_exist_flag reddens the register checks
//! TICKET: not checked against a real 3D disc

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

const ROW: Row = Row::ThreeD;

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("profile3d.rs"))
        .expect("this file carries a valid CONFORMANCE header");
    assert_eq!(header.cell, "profile-3d");
    assert!(header.observes("lines") && header.observes("navcalls"));
    assert!(header.observes("media") && header.observes("psr31"));
    assert!(header.ticket.is_some(), "the cell names what is unchecked");
    assert!(!header.reds.is_empty());
}

#[test]
fn disc_open_row_lands_the_3d_register_set() {
    let ch = ConformanceHarness::new(
        &ROW.disc_image_with(&ROW.disc_bits()),
        ROW.fixture_classes(),
    )
    .expect("the factory-minted image opens through the full path");

    let result = ch.result();

    assert_eq!(result.psr31, 0x0013_0240, "the 3D profile word");
    assert_eq!(ch.read_psr(31), 0x0013_0240, "the trait's read path agrees");
    assert_eq!(result.profile, PlayerProfile::Profile3D);

    // The values `psr_init_3D` writes (register.c:557-575).
    assert_eq!(ch.read_psr(21), 1, "PSR21 output-preferred-3D");
    // The four 3D bits, 0x01 to 0x08 (player_settings.h:119-122).
    assert_eq!(ch.read_psr(23), 0x0f, "PSR23 the 3D display-cap bits");
    // libbluray writes 0xffffffff here, marked TODO (register.c:567-568).
    assert_eq!(ch.read_psr(24), -1, "PSR24 the 0xffffffff placeholder");
    // The disc's output mode preference (bluray.c:1183).
    assert_eq!(ch.read_psr(22), 1, "PSR22 3D status from the preference");

    // Written only for a "0300" index (bluray.c:1176-1180).
    for num in 25..=28 {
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

/// The content flag alone makes a disc 3D. The output preference only moves PSR22
/// (bluray.c:1181-1184).
#[test]
fn psr3d_status_tracks_the_output_preference() {
    let bits = profile_fixture::Row::two_d_output_bits();
    let opened = conformance_harness::open_disc(&ROW.disc_image_with(&bits))
        .expect("the disc opens");

    assert_eq!(opened.profile, PlayerProfile::Profile3D);
    assert_eq!(opened.psr(31), 0x0013_0240);

    assert_eq!(opened.psr(22), 0, "2D preference");
    assert_eq!(opened.psr(21), 1, "PSR21 still 3D-preferred");
    assert_eq!(opened.psr(23), 0x0f);
    assert_eq!(opened.psr(24), -1);
}

#[test]
fn the_3d_probe_reads_the_derived_register_set() {
    let launch = ROW.launch(&ROW.disc_bits());
    let result = launch.ch.result();

    let expected_lines = vec![
        "p3d:start".to_string(),
        "p3d:psr31:130240".to_string(),
        "p3d:psr21:1".to_string(),
        "p3d:psr22:1".to_string(),
        "p3d:psr23:f".to_string(),
        "p3d:psr24:ffffffff".to_string(),
        "p3d:local:/LOCAL".to_string(),
        "p3d:persistent:/PERSISTENT".to_string(),
        "p3d:done".to_string(),
    ];
    assert_eq!(result.lines, expected_lines);

    // The first call is the launch reading the application from the disc.
    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        vec![
            NavCall::Bdjo { name: "00001".to_string() },
            NavCall::ReadReg { kind: Reg::Psr, num: 31 },
            NavCall::ReadReg { kind: Reg::Psr, num: 21 },
            NavCall::ReadReg { kind: Reg::Psr, num: 22 },
            NavCall::ReadReg { kind: Reg::Psr, num: 23 },
            NavCall::ReadReg { kind: Reg::Psr, num: 24 },
        ],
        "the seam's call sequence"
    );

    assert!(result.media_ring.is_empty(), "the probe emits no media");

    assert_eq!(result.psr31, 0x0013_0240);
    assert_eq!(launch.ch.read_psr(31), 0x0013_0240);

    // Family 2, because 0x13 has the 2.0 bit (Libbluray.java:321-327).
    assert_eq!(launch.ch.profile, PlayerProfile::Profile3D);
    let policy = launch
        .ch
        .harness
        .session
        .disc_policy()
        .expect("the load seam installed a derived policy");
    assert_eq!(policy.profile_family, 2, "3D decodes to family 2");
    assert!(policy.persistent_store, "family 2 opens /PERSISTENT");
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
        "policy derived: family 2, status Unsigned, prf 0, gated 4, \
         network no, /LOCAL yes, /PERSISTENT yes \
         (0000001c.00000001 formats/Profile3DXlet)"
    );
    assert_eq!(derived[0].level, "info");
}

#[test]
fn the_2d_output_variant_reaches_the_xlet_channel() {
    let bits = profile_fixture::Row::two_d_output_bits();
    let launch = ROW.launch(&bits);
    let result = launch.ch.result();

    let expected_lines = vec![
        "p3d:start".to_string(),
        "p3d:psr31:130240".to_string(),
        "p3d:psr21:1".to_string(),
        "p3d:psr22:0".to_string(),
        "p3d:psr23:f".to_string(),
        "p3d:psr24:ffffffff".to_string(),
        "p3d:local:/LOCAL".to_string(),
        "p3d:persistent:/PERSISTENT".to_string(),
        "p3d:done".to_string(),
    ];
    assert_eq!(result.lines, expected_lines);
}

/// `org.blurayx.s3d` is visible on every disc, 3D or not.
#[test]
fn visibility_on_a_3d_disc_keys_on_family_not_3d() {
    let launch = ROW.launch(&ROW.disc_bits());

    let rec = launch
        .ch
        .harness
        .session
        .context(launch.ctx)
        .expect("the context record exists");

    let err = bdj_platform::policy::check_visibility(
        &launch.ch.harness.session,
        &rec,
        "org/blurayx/uhd/ti/UHDCodingType",
    )
    .expect_err("uhd is hidden below the UHD era");
    match err {
        bdj_vm::JavaFault::SecurityException { what } => {
            assert_eq!(what, "bdj package denied: org.blurayx.uhd");
        }
        other => panic!("expected SecurityException, got {other:?}"),
    }
    assert!(
        bdj_platform::policy::check_visibility(
            &launch.ch.harness.session,
            &rec,
            "org/blurayx/s3d/ti/S3DCodingType",
        )
        .is_ok()
    );
    assert!(
        bdj_platform::policy::check_visibility(
            &launch.ch.harness.session,
            &rec,
            "org/bluray/ti/Title",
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
            |l| l.msg == "package denied: org.blurayx.uhd \
                       (0000001c.00000001 formats/Profile3DXlet)"
                && l.level == "warn"
        ),
        "ring: {lines:?}"
    );
    assert!(
        lines.iter().any(
            |l| l.msg == "package exposed: org.blurayx.s3d.ti \
                       (0000001c.00000001 formats/Profile3DXlet)"
                && l.level == "info"
        ),
        "ring: {lines:?}"
    );
}