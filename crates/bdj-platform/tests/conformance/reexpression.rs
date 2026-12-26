//! Reads the disc of `tests/playback` through the UDF layer, which those tests skip.
//!
//! CONFORMANCE-CELL: through-udf
//! SPEC-SOURCE: libbluray bluray.c:1174-1185, register.c:537-616, player_settings.h:109-157
//! OBSERVABLES: lines,navcalls,media,psr31
//! REDS: open_disc skipping apply_disc_profile reddens every psr31 check
//! TICKET: the UDF reader is checked here against synthetic images only

use std::time::Duration;

use bdj_disc::PlayerProfile;
use bdj_platform::navigator::NavCall;
use bdj_platform::playback::disc::DiscStructure;
use bdj_platform::signing::TrustList;

#[path = "disc_factory.rs"]
mod disc_factory;
#[path = "conformance_harness.rs"]
mod conformance_harness;
#[path = "expectations.rs"]
mod expectations;
#[path = "../playback/fixture_disc.rs"]
mod fixture_disc;

use conformance_harness::ConformanceHarness;

const WATCHDOG: Duration = Duration::from_secs(60);
const PAUSED: i32 = 3;

fn fixture_bits() -> disc_factory::DiscProfileBits {
    disc_factory::DiscProfileBits::fixture_disc()
}

fn disc_files() -> Vec<(&'static str, Vec<u8>)> {
    let titles = ["00002", "00003", "00004", "00005", "00006"];
    let mut files: Vec<(&'static str, Vec<u8>)> = vec![
        (
            "BDMV/index.bdmv",
            fixture_disc::index_bytes("00001", "00001", &titles),
        ),
        ("BDMV/MovieObject.bdmv", disc_factory::movie_object_bytes()),
    ];
    let bdjos = [
        ("00001", vec!["00800"]),
        ("00002", vec!["00250"]),
        ("00003", vec!["00251"]),
        ("00004", vec!["00252"]),
        ("00005", vec!["00253"]),
        ("00006", vec!["00254"]),
    ];
    for (name, pls) in bdjos {
        let bytes = fixture_disc::bdjo_bytes(name, &pls, fixture_disc::XLET, 42);
        files.push((
            Box::leak(format!("BDMV/BDJO/{name}.bdjo").into_boxed_str()) as &str,
            bytes,
        ));
    }
    let playlists = [
        ("00800", fixture_disc::mpls_bytes(&[("00800", 0, 45_000), ("00801", 45_000, 495_000)], 2)),
        ("00250", fixture_disc::mpls_bytes(&[("00250", 0, 450_000)], 1)),
        ("00251", fixture_disc::mpls_bytes(&[("00251", 0, 450_000)], 1)),
        ("00252", fixture_disc::mpls_bytes(&[("00252", 0, 450_000)], 1)),
        ("00253", fixture_disc::mpls_bytes(&[("00253", 0, 450_000)], 1)),
        ("00254", fixture_disc::mpls_bytes(&[("00254", 0, 450_000)], 1)),
    ];
    for (num, bytes) in playlists {
        files.push((
            Box::leak(format!("BDMV/PLAYLIST/{num}.mpls").into_boxed_str()) as &str,
            bytes,
        ));
    }
    files
}

fn disc_image() -> Vec<u8> {
    disc_factory::build_image(&disc_files())
}

#[test]
fn the_disc_plays_the_same_through_udf() {
    let header = expectations::parse_cell_header(include_str!("reexpression.rs"))
        .expect("this file carries a valid CONFORMANCE header");
    assert_eq!(header.cell, "through-udf");
    assert!(header.observes("lines") && header.observes("navcalls"));
    assert!(header.observes("media") && header.observes("psr31"));
    assert!(header.ticket.is_some(), "the cell names what is unchecked");

    let image = disc_image();
    let mut ch = ConformanceHarness::new(&image, fixture_disc::fixture_classes())
        .expect("the factory-minted image opens through the full path");

    // The lines `playback/metadata.rs` expects.
    let mut expected_lines = vec!["init".to_string(), "start".to_string()];
    for (tnum, pl) in [(0, 800), (1, 250), (2, 251), (3, 252), (4, 253), (5, 254), (6, 800)] {
        expected_lines.push(format!("svc{tnum}:Title"));
        expected_lines.push(format!("title{tnum}:{pl}"));
        let items = if pl == 800 { 2 } else { 1 };
        expected_lines.push(format!("pl:{pl}:items={items}"));
    }
    expected_lines.push("done".to_string());

    let ctx = ch.harness.load_app(&fixture_disc::spec());
    ch.harness.init_app(ctx);
    assert!(
        ch.harness.wait_state(ctx, PAUSED, WATCHDOG),
        "init did not reach PAUSED"
    );
    ch.harness.start_app_with_args(ctx, &["titles"]);
    assert!(
        ch.harness.wait_for(
            |h| h.captured().lines().any(|l| l == "done"),
            WATCHDOG
        ),
        "the titles mode never finished; captured:\n{:?}",
        ch.harness.captured().lines().collect::<Vec<_>>()
    );

    let result = ch.result();

    assert_eq!(result.lines, expected_lines);

    let mut expected_calls = Vec::new();
    for pl in [800, 250, 251, 252, 253, 254, 800] {
        expected_calls.push(NavCall::TitleInfos);
        expected_calls.push(NavCall::PlaylistInfo { playlist: pl });
    }
    assert_eq!(
        result.nav_calls.expect("the in-process backend records the trace"),
        expected_calls,
        "the seam's call sequence"
    );

    assert!(result.media_ring.is_empty(), "metadata reads emit nothing");

    // Version "0200" with the content flag is a 3D disc to libbluray (bluray.c:1181-1184).
    assert_eq!(
        result.psr31,
        0x0013_0240,
        "PSR31 read-back at disc-open (the playback disc's derivation)"
    );
    assert_eq!(result.profile, PlayerProfile::Profile3D);
    assert_eq!(ch.read_psr(31), 0x0013_0240, "the trait's read path agrees");

    assert_eq!(result.titles.len(), 7);
    assert_eq!(result.titles[0], (0, vec![800]));
    assert_eq!(result.titles[6], (6, vec![800]));
    assert_eq!(
        result.playlists[0], (800, 2, 2),
        "00800: two clips, two marks"
    );
    let classes: Vec<&(String, String)> = result.bdjo_classes.iter().collect();
    assert_eq!(classes.len(), 6, "every disc-inventoried BDJO reads back");
    assert!(classes.iter().all(|(_, c)| c == fixture_disc::XLET));
}

#[test]
fn a_damaged_file_costs_only_itself() {
    let structure = |damaged: &str, missing: &str| {
        let mut files = disc_files();
        files.retain(|(path, _)| *path != missing);
        for (path, bytes) in &mut files {
            if *path == damaged {
                bytes.truncate(12);
            }
        }
        let image = disc_factory::open_bdmv(&disc_factory::build_image(&files)).expect("image");
        DiscStructure::from_bdmv(&image.bdmv()).expect("structure")
    };
    let playlists = ["BDMV/PLAYLIST/00251.mpls", "BDMV/PLAYLIST/00252.mpls"];
    let disc = structure(playlists[0], playlists[1]);
    assert_eq!(disc.playlist_numbers(), vec![250, 253, 254, 800]);
    assert_eq!(disc.bdjo_names().len(), 6);

    let disc = structure("BDMV/BDJO/00003.bdjo", "BDMV/BDJO/00004.bdjo");
    assert_eq!(disc.bdjo_names(), ["00001", "00002", "00005", "00006"]);
    assert_eq!(disc.title_infos().len(), 7);
}

#[test]
fn both_index_builders_write_the_same_bytes() {
    let titles = ["00002", "00003", "00004", "00005", "00006"];
    let factory =
        disc_factory::index_bytes_ex(&fixture_bits(), "00001", "00001", &titles);
    let fixture = fixture_disc::index_bytes("00001", "00001", &titles);
    assert_eq!(factory, fixture, "both builders write the same index");
}

struct DerivationExpectation {
    psr31: i32,
    profile: PlayerProfile,
    /// PSR number and value.
    registers: Vec<(i32, i32)>,
}

fn derivation_disc(bits: &disc_factory::DiscProfileBits) -> Vec<u8> {
    let index = disc_factory::index_bytes_ex(bits, "00001", "00001", &["00002"]);
    disc_factory::build_image(&[("BDMV/index.bdmv", index)])
}

#[test]
fn derivation_pinned_on_three_index_versions() {
    // Values from libbluray: bluray.c:1174-1185, player_settings.h:151-157, register.c:537-616.
    let cells: [(&disc_factory::DiscProfileBits, DerivationExpectation); 3] = [
        (
            &disc_factory::DiscProfileBits::standard_2_0(),
            DerivationExpectation {
                psr31: 0x0003_0200,
                profile: PlayerProfile::Profile2,
                registers: vec![(21, 0), (22, 0), (23, 0), (24, 0), (25, 0), (26, 0), (27, 0), (28, 0)],
            },
        ),
        (
            &disc_factory::DiscProfileBits::three_d(),
            DerivationExpectation {
                psr31: 0x0013_0240,
                profile: PlayerProfile::Profile3D,
                // PSR24 is libbluray's 0xffffffff placeholder.
                registers: vec![(21, 1), (22, 1), (23, 0x0f), (24, -1), (25, 0), (26, 0), (27, 0), (28, 0)],
            },
        ),
        (
            &disc_factory::DiscProfileBits::uhd(),
            DerivationExpectation {
                psr31: 0x0000_0310,
                profile: PlayerProfile::ProfileUHD,
                // PSR25 to PSR27 are libbluray's 0xffffffff placeholders.
                registers: vec![(21, 0), (22, 0), (23, 0), (24, 0), (25, -1), (26, -1), (27, -1), (28, 0)],
            },
        ),
    ];
    for (bits, expect) in cells {
        let image = derivation_disc(bits);
        let opened = conformance_harness::open_disc(&image)
            .unwrap_or_else(|e| panic!("disc opens: {}", e));
        assert_eq!(opened.profile, expect.profile);
        let psr31 = opened.psr(31);
        assert_eq!(psr31, expect.psr31, "PSR31 for the {:?}", expect.profile);
        for (num, value) in expect.registers {
            assert_eq!(
                opened.psr(num as u32),
                value,
                "PSR{num} for the {:?}",
                expect.profile
            );
        }
    }
}

#[test]
fn disc_derived_policy_family_wires_the_load_seam() {
    // The home has no PRF, so nothing is requested.
    let unsigned = include_bytes!("../rights/jars/unsigned.jar").to_vec();
    let empty_trust = TrustList::from_certs(vec![]);
    let cells: [(&disc_factory::DiscProfileBits, &str, u16); 3] = [
        (
            &disc_factory::DiscProfileBits::standard_2_0(),
            "policy derived: family 2, status Unsigned, prf 0, gated 4, network no, /LOCAL yes, /PERSISTENT yes (",
            2,
        ),
        (
            &disc_factory::DiscProfileBits::three_d(),
            "policy derived: family 2, status Unsigned, prf 0, gated 4, network no, /LOCAL yes, /PERSISTENT yes (",
            2,
        ),
        (
            &disc_factory::DiscProfileBits::uhd(),
            "policy derived: family 3, status Unsigned, prf 0, gated 4, network no, /LOCAL yes, /PERSISTENT yes (",
            3,
        ),
    ];
    for (bits, expected_prefix, family) in cells {
        let image = derivation_disc(bits);
        let mut ch = ConformanceHarness::new(&image, fixture_disc::fixture_classes())
            .expect("the disc opens");
        assert_eq!(ch.profile.profile_family(), family);
        let ctx = ch
            .load_app_disc_policy(&fixture_disc::spec(), &unsigned, &empty_trust)
            .expect("the unsigned app loads");
        let derived: Vec<String> = ch
            .harness
            .drain_log()
            .into_iter()
            .filter(|l| l.name == bdj_platform::permissions::PERMISSION_LOGGER)
            .map(|l| l.msg)
            .collect();
        assert_eq!(derived.len(), 1, "exactly one policy-derived line");
        assert!(
            derived[0].starts_with(expected_prefix),
            "expected {expected_prefix:?}\n  got {derived:?}",
        );
        let _ = ctx;
    }
}

#[test]
fn expectation_format_parses_and_rejects() {
    // The quote before each `//!` keeps these lines out of this file's own header scan.
    let join = |lines: &[&str]| format!("{}\n", lines.join("\n"));
    let good = join(&[
        "//! prose",
        "//! CONFORMANCE-CELL: profile20",
        "//! SPEC-SOURCE: Libbluray.java:321-327",
        "//! OBSERVABLES: lines,psr31",
        "//! REDS: mut-x reddens the psr31 row",
    ]);
    let header = expectations::parse_cell_header(&good).expect("a well-formed cell parses");
    assert_eq!(header.cell, "profile20");
    assert_eq!(header.spec_source, "Libbluray.java:321-327");
    assert_eq!(header.observables, vec!["lines", "psr31"]);
    assert_eq!(
        header.reds,
        vec![("mut-x".to_string(), "reddens the psr31 row".to_string())]
    );
    assert!(header.ticket.is_none());

    let cases: [(Vec<&str>, &str); 6] = [
        (vec!["//! OBSERVABLES: lines"], "missing CONFORMANCE-CELL"),
        (
            vec!["//! CONFORMANCE-CELL: p20"],
            "missing SPEC-SOURCE",
        ),
        (
            vec!["//! CONFORMANCE-CELL: Profile20", "//! SPEC-SOURCE: s", "//! OBSERVABLES: lines", "//! REDS: m reddens a"],
            "not kebab/underscore-case",
        ),
        (
            vec!["//! CONFORMANCE-CELL: p20", "//! SPEC-SOURCE: s", "//! OBSERVABLES: lines,haptics", "//! REDS: m reddens a"],
            "not one of the four channels",
        ),
        (
            vec!["//! CONFORMANCE-CELL: p20", "//! SPEC-SOURCE: s", "//! OBSERVABLES: lines", "//! REDS: mut-x does things"],
            "\"<mutation> reddens <assertion>\" shape",
        ),
        (
            vec!["//! CONFORMANCE-CELL: p20", "//! SPEC-SOURCE: s", "//! OBSERVABLES: lines", "//! WIDGETS: nope"],
            "unknown header key",
        ),
    ];
    for (lines, what) in cases {
        let src = join(&lines);
        let err = expectations::parse_cell_header(&src).expect_err(what);
        assert!(
            err.what.contains(what),
            "expected {what:?}, got {err:?}"
        );
    }
}