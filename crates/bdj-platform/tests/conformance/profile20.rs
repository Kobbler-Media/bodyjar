//! Profile 2.0: the default, and the first with /PERSISTENT.
//!
//! CONFORMANCE-CELL: profile-2-0
//! SPEC-SOURCE: libbluray player_settings.h:153, bluray.c:1174-1185, Libbluray.java:321-327
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: policy.rs persistent_store >= 2 to >= 3 reddens the /PERSISTENT line
//! TICKET: not checked against a real 2.0 disc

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
#[path = "../profiles/fixture.rs"]
mod profile_fixture;

use conformance_harness::ConformanceHarness;
use profile_fixture::Axis;

const AXIS: Axis = Axis::P20;

#[test]
fn cell_header_is_machine_checked() {
    let header = expectations::parse_cell_header(include_str!("profile20.rs"))
        .expect("this file carries a valid CONFORMANCE header");
    assert_eq!(header.cell, "profile-2-0");
    assert!(header.observes("lines") && header.observes("navcalls"));
    assert!(header.observes("media") && header.observes("psr31"));
    assert!(header.ticket.is_some(), "the cell names what is unchecked");
    assert!(!header.reds.is_empty());
}

#[test]
fn disc_open_row_holds_the_2_0_word() {
    let ch = ConformanceHarness::new(
        &AXIS.disc_image(),
        AXIS.fixture_classes(),
    )
    .expect("the factory-minted image opens through the full path");

    let result = ch.result();

    assert_eq!(result.psr31, 0x0003_0200, "the 2.0 baseline word");
    assert_eq!(ch.read_psr(31), 0x0003_0200, "the trait's read path agrees");
    assert_eq!(result.profile, PlayerProfile::Profile2);

    for num in 21..=28 {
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
    assert_eq!(classes[0], &("00001".to_string(), AXIS.xlet().to_string()));
}

#[test]
fn seeded_profile_2_0_gates_and_reads_back() {
    let (ch, _ctx) = profile_fixture::drive(AXIS);
    let result = ch.result();

    let expected_lines = vec![
        "p20:start".to_string(),
        "p20:psr31:30200".to_string(),
        "p20:local:/LOCAL".to_string(),
        "p20:persistent:/PERSISTENT".to_string(),
        "p20:done".to_string(),
    ];
    assert_eq!(result.lines, expected_lines);

    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        vec![NavCall::ReadReg { kind: Reg::Psr, num: 31 }],
        "the seam's call sequence"
    );

    assert!(result.media_ring.is_empty(), "the probe emits no media");

    assert_eq!(result.psr31, AXIS.psr31());
    assert_eq!(ch.read_psr(31), AXIS.psr31());

    // The seed changes the register only, not the profile derived from the disc.
    assert_eq!(ch.profile, PlayerProfile::Profile2);

    // Profile code 3 has the 2.0 bit, 0x02 (Libbluray.java:321-327).
    let policy = ch
        .harness
        .session
        .disc_policy()
        .expect("the load seam installed a derived policy");
    assert_eq!(policy.profile_family, 2);
    assert!(policy.persistent_store, "family 2 opens /PERSISTENT");
    assert!(policy.local_store);

    let lines: Vec<LogLine> = ch
        .harness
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
         (0000110b.00000001 profiles/Profile20Xlet)"
    );
    assert_eq!(derived[0].level, "info");
}

#[test]
fn visibility_seam_keys_on_the_seeded_profile() {
    let (ch, ctx) = profile_fixture::drive(AXIS);
    let rec = ch
        .harness
        .session
        .context(ctx)
        .expect("the context record exists");

    let err = bdj_platform::policy::check_visibility(
        &ch.harness.session,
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
            &ch.harness.session,
            &rec,
            "org/blurayx/uhd",
        )
        .is_err()
    );
    assert!(
        bdj_platform::policy::check_visibility(
            &ch.harness.session,
            &rec,
            "org/blurayx/s3d/ti/S3DCodingType",
        )
        .is_ok()
    );
    assert!(
        bdj_platform::policy::check_visibility(
            &ch.harness.session,
            &rec,
            "org/bluray/ti/Title",
        )
        .is_ok()
    );

    let lines: Vec<LogLine> = ch
        .harness
        .drain_log()
        .into_iter()
        .filter(|l| l.name == PERMISSION_LOGGER)
        .collect();
    assert!(
        lines.iter().any(
            |l| l.msg == "package denied: org.blurayx.uhd \
                       (0000110b.00000001 profiles/Profile20Xlet)"
                && l.level == "warn"
        ),
        "ring: {lines:?}"
    );
    assert!(
        lines.iter().any(
            |l| l.msg == "package exposed: org.blurayx.s3d.ti \
                       (0000110b.00000001 profiles/Profile20Xlet)"
                && l.level == "info"
        ),
        "ring: {lines:?}"
    );
}

#[test]
fn seed_and_derivation_stages_are_separate() {
    let opened = conformance_harness::open_disc(&AXIS.disc_image())
        .expect("the disc opens");
    assert_eq!(
        opened.psr(31),
        0x0003_0200,
        "the derivation's word stands before any seed"
    );
    let mut ch = ConformanceHarness::new(
        &AXIS.disc_image(),
        AXIS.fixture_classes(),
    )
    .expect("the world opens");
    ch.seed_psr_setting(31, AXIS.psr31());
    assert_eq!(ch.read_psr(31), AXIS.psr31());
    assert_eq!(ch.profile, PlayerProfile::Profile2, "the decision is unchanged");
}