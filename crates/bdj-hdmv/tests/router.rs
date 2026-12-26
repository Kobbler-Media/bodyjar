//! Replays the fixtures' `index.bdmv` and `MovieObject.bdmv` against execution traces from
//! libbluray. `tests/fixtures/README.md` describes the files and the trace grammar.

#![forbid(unsafe_code)]

#[path = "../../../tests/disc_image.rs"]
mod disc_image;

use std::sync::Arc;

use bdj_disc::bdmv::{HdmvCommand, IndexFile, MovieObject, MovieObjectFile, ObjectRef};
use bdj_disc::source::LocalDiscSource;
use bdj_disc::udf::UdfImage;
use bdj_hdmv::vm::{
    boot, HdmvBootEntry, HdmvRunOutcome, HdmvTrace, HdmvVm, HdmvVmError,
};

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn fixture_index() -> IndexFile {
    let data = std::fs::read(format!("{FIXTURES}/index.bdmv")).expect("read fixture index.bdmv");
    IndexFile::parse(&data).expect("parse fixture index.bdmv")
}

fn fixture_movie() -> MovieObjectFile {
    let data =
        std::fs::read(format!("{FIXTURES}/MovieObject.bdmv")).expect("read fixture MovieObject.bdmv");
    MovieObjectFile::parse(&data).expect("parse fixture MovieObject.bdmv")
}

/// One expected trace line. The fixture writes the two operand changes of a command on separate
/// lines, so the VM's combined entries are split into `Cd` and `Cs` to match.
#[derive(Debug, Clone, PartialEq, Eq)]
enum L {
    W(u32, u32),
    J(u32),
    T(u32),
    S(u32, u32, u32, u32),
    Cd(u32, u32),
    Cs(u32, u32),
}

fn parse_trace(name: &str) -> Vec<L> {
    let path = format!("{FIXTURES}/{name}");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read fixture {path}: {e}"));
    let mut out = Vec::new();
    for (lineno, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let p: Vec<&str> = line.split_whitespace().collect();
        let hex = |s: &str| -> u32 {
            u32::from_str_radix(s.trim_start_matches("0x"), 16)
                .unwrap_or_else(|e| panic!("{path}:{}: bad hex {s:?}: {e}", lineno + 1))
        };
        let dec = |s: &str| -> u32 {
            s.parse::<u32>().unwrap_or_else(|e| {
                panic!("{path}:{}: bad decimal {s:?}: {e}", lineno + 1)
            })
        };
        match p[0] {
            "W" => out.push(L::W(dec(p[1]), hex(p[2]))),
            "J" => out.push(L::J(dec(p[1]))),
            "T" => out.push(L::T(dec(p[1]))),
            "S" => out.push(L::S(dec(p[1]), dec(p[2]), hex(p[3]), hex(p[4]))),
            "R" => out.push(L::Cd(hex(p[1]), hex(p[2]))),
            "Rs" => out.push(L::Cs(hex(p[1]), hex(p[2]))),
            other => panic!("{path}:{}: unknown directive {other:?}", lineno + 1),
        }
    }
    out
}

fn flatten(trace: &[HdmvTrace]) -> Vec<L> {
    let mut out = Vec::with_capacity(trace.len());
    for t in trace {
        match t {
            HdmvTrace::WritePsr { reg, value } => out.push(L::W(*reg, *value)),
            HdmvTrace::JumpObject { object } => out.push(L::J(*object)),
            HdmvTrace::JumpTitle { title } => out.push(L::T(*title)),
            HdmvTrace::CallTitle { title } => out.push(L::T(*title)),
            HdmvTrace::CallObject { object } => out.push(L::J(*object)),
            HdmvTrace::Step { object, pc, dst, src } => {
                out.push(L::S(object.unwrap() as u32, *pc as u32, *dst, *src))
            }
            HdmvTrace::OperandChanged { dst, src } => {
                if let Some((o, n)) = dst {
                    out.push(L::Cd(*o, *n));
                }
                if let Some((o, n)) = src {
                    out.push(L::Cs(*o, *n));
                }
            }
        }
    }
    out
}

/// Steps run in object 0 and in object 2.
fn per_object_steps(lines: &[L]) -> (u32, u32) {
    let mut o0 = 0u32;
    let mut o2 = 0u32;
    let mut other = 0u32;
    for l in lines {
        if let L::S(obj, ..) = l {
            match obj {
                0 => o0 += 1,
                2 => o2 += 1,
                _ => other += 1,
            }
        }
    }
    assert_eq!(other, 0, "the router ran objects outside 0/2");
    (o0, o2)
}

fn replay_fixture(trace_name: &str, entry: HdmvBootEntry, expect_steps: u64) {
    let index = fixture_index();
    let movie = fixture_movie();
    let expected = parse_trace(trace_name);

    let outcome = boot(entry, &index, &movie)
        .unwrap_or_else(|e| panic!("boot {entry:?} failed: {e}"));

    assert_eq!(
        outcome.outcome,
        HdmvRunOutcome::LandedBdjo {
            title: 3,
            bdjo_name: "11110".to_string(),
        },
        "the router must land on title 3 / BDJO 11110"
    );
    assert_eq!(outcome.steps, expect_steps, "step count");
    assert_eq!(outcome.psr4, 3, "PSR4 settles at the landed title number");
    assert!(
        outcome.crit.is_empty(),
        "a healthy run records no complaints; got {:?}",
        outcome.crit
    );

    let got = flatten(&outcome.trace);
    let exp = expected.clone();
    let n = exp.len().min(got.len());
    for i in 0..n {
        assert_eq!(
            got[i], exp[i],
            "trace divergence at line {i} of {trace_name}"
        );
    }
    assert_eq!(
        got.len(),
        exp.len(),
        "{trace_name}: trace length {} != fixture {}",
        got.len(),
        exp.len()
    );
    let s_count = expected.iter().filter(|l| matches!(l, L::S(..))).count() as u64;
    assert_eq!(s_count, expect_steps, "{trace_name}: S-line count");
}

#[test]
fn first_play_replays_gt_trace() {
    let index = fixture_index();
    replay_fixture("gt-first-play.trace", HdmvBootEntry::FirstPlay, 430);

    let lines = parse_trace("gt-first-play.trace");
    assert_eq!(per_object_steps(&lines), (378, 52));

    let movie = fixture_movie();
    let vm = HdmvVm::new(index.clone(), movie.clone());
    assert!(vm.have_first_play(), "the fixture index carries a first play");
    let t3 = &index.titles[2];
    assert!(
        matches!(&t3.object, ObjectRef::Bdj(b) if b.name == "11110"),
        "title 3 must be BD-J BDJO 11110, got {:?}",
        t3.object
    );
}

#[test]
fn top_menu_replays_gt_trace() {
    replay_fixture("gt-top-menu.trace", HdmvBootEntry::TopMenu, 56);
    let lines = parse_trace("gt-top-menu.trace");
    assert_eq!(per_object_steps(&lines), (3, 53));
}

#[test]
fn unsupported_command_fails_loudly() {
    let index = fixture_index();
    let movie = MovieObjectFile {
        version: 0x0100,
        extension_data_start: 0,
        objects: vec![MovieObject {
            resume_intention_flag: false,
            menu_call_mask: true,
            title_search_mask: true,
            commands: vec![bdj_disc::bdmv::HdmvCommand {
                // The instruction set has groups 0 to 2 only.
                operand_count: 2,
                group: 3,
                subgroup: 7,
                dst_is_value: true,
                src_is_value: true,
                branch: 0,
                compare: 0,
                set: 0,
                dst: 1,
                src: 2,
            }],
        }],
    };
    let err = boot(HdmvBootEntry::FirstPlay, &index, &movie)
        .expect_err("group 3 must fail loudly");
    assert_eq!(
        err,
        HdmvVmError::UnsupportedCommand {
            group: 3,
            subgroup: 7,
            opt: 0,
            object: Some(0),
            pc: 0,
        },
        "the error must carry the located command"
    );
    assert!(err.to_string().contains("unsupported command group 3"));
}

#[test]
fn resume_without_playlist_is_the_named_error() {
    let index = fixture_index();
    let movie = fixture_movie();
    let mut vm = HdmvVm::new(index.clone(), movie.clone());
    assert_eq!(vm.resume_after_playlist().unwrap_err(), HdmvVmError::NotPlayingPlaylist);
}

#[test]
fn run_without_entry_is_the_named_error() {
    let index = fixture_index();
    let movie = fixture_movie();
    let mut vm = HdmvVm::new(index.clone(), movie.clone());
    assert_eq!(vm.run().unwrap_err(), HdmvVmError::NoObjectSelected);
}

/// `index.bdmv` marks an absent entry with HDMV object 0xffff.
#[test]
fn missing_first_play_is_the_named_error() {
    let mut index = fixture_index();
    index.first_play.object = bdj_disc::bdmv::ObjectRef::Hdmv(bdj_disc::bdmv::HdmvRef {
        playback_type: bdj_disc::bdmv::PlaybackType::Interactive,
        object_id: 0xffff,
    });
    let movie = fixture_movie();
    assert_eq!(
        boot(HdmvBootEntry::FirstPlay, &index, &movie).unwrap_err(),
        HdmvVmError::MissingFirstPlay
    );
}

fn set_command(
    set: u8,
    dst: u32,
    src: u32,
    dst_is_value: bool,
    src_is_value: bool,
) -> HdmvCommand {
    HdmvCommand {
        operand_count: 2,
        group: 2,
        subgroup: 0,
        dst_is_value,
        src_is_value,
        branch: 0,
        compare: 0,
        set,
        dst,
        src,
    }
}

fn movie_with_commands(commands: Vec<HdmvCommand>) -> MovieObjectFile {
    MovieObjectFile {
        version: 0x0100,
        extension_data_start: 0,
        objects: vec![MovieObject {
            resume_intention_flag: false,
            menu_call_mask: true,
            title_search_mask: true,
            commands,
        }],
    }
}

/// Runs one SET command on a register holding `initial`. Returns the register and the complaints.
fn run_set_case(set: u8, initial: u32, operand: u32) -> (u32, Vec<String>) {
    const REG: u32 = 7;
    let index = fixture_index();
    let movie = movie_with_commands(vec![
        set_command(0x01, REG, initial, false, true), // SET/MOVE
        set_command(set, REG, operand, false, true),
    ]);
    let mut vm = HdmvVm::new(index.clone(), movie.clone());
    vm.enter_first_play().expect("first-play entry");
    assert_eq!(vm.run().expect("SET object runs"), HdmvRunOutcome::Terminated);
    (vm.gpr(REG), vm.crit().to_vec())
}

#[test]
fn set_arithmetic_bit_and_shift_variants_match_their_register_results() {
    let cases = [
        ("move", 0x01, 20, 3, 3),
        ("add", 0x03, 20, 3, 23),
        ("add-saturates", 0x03, 0xffff_fffe, 5, u32::MAX),
        ("sub", 0x04, 20, 3, 17),
        ("sub-saturates", 0x04, 3, 5, 0),
        ("mul", 0x05, 20, 3, 60),
        ("mul-saturates", 0x05, 0x8000_0000, 3, u32::MAX),
        ("div", 0x06, 20, 3, 6),
        ("div-by-zero", 0x06, 20, 0, u32::MAX),
        ("mod", 0x07, 20, 3, 2),
        ("mod-by-zero", 0x07, 20, 0, u32::MAX),
        ("and", 0x09, 0xf0, 0x3c, 0x30),
        ("or", 0x0a, 0xf0, 0x0f, 0xff),
        ("xor", 0x0b, 0xff, 0x0f, 0xf0),
        ("bitset", 0x0c, 0, 3, 0x08),
        ("bitset-out-of-range", 0x0c, 0x10, 32, 0x10),
        ("bitclr", 0x0d, 0xff, 3, 0xf7),
        ("bitclr-out-of-range", 0x0d, 0xff, 32, 0xff),
        ("shl", 0x0e, 3, 4, 48),
        ("shl-out-of-range", 0x0e, 3, 32, 0),
        ("shr", 0x0f, 0x80, 3, 16),
        ("shr-out-of-range", 0x0f, 0x80, 32, 0),
    ];
    for (name, opt, initial, operand, expected) in cases {
        let (got, crit) = run_set_case(opt, initial, operand);
        assert_eq!(got, expected, "{name}: wrong destination register");
        assert!(crit.is_empty(), "{name}: unexpected complaints: {crit:?}");
    }
}

#[test]
fn set_swap_exchanges_two_register_operands() {
    const A: u32 = 7;
    const B: u32 = 8;
    let index = fixture_index();
    let movie = movie_with_commands(vec![
        set_command(0x01, A, 0x1234, false, true),
        set_command(0x01, B, 0xabcd, false, true),
        set_command(0x02, A, B, false, false), // SET/SWAP
    ]);
    let mut vm = HdmvVm::new(index.clone(), movie.clone());
    vm.enter_first_play().expect("first-play entry");
    assert_eq!(vm.run().expect("SWAP object runs"), HdmvRunOutcome::Terminated);
    assert_eq!(vm.gpr(A), 0xabcd);
    assert_eq!(vm.gpr(B), 0x1234);
    assert!(vm.crit().is_empty(), "SWAP complaints: {:?}", vm.crit());
}

#[test]
fn set_rnd_is_deterministic_and_reports_a_zero_range() {
    const A: u32 = 7;
    const B: u32 = 8;
    let index = fixture_index();
    let movie = movie_with_commands(vec![
        set_command(0x01, A, 0, false, true),
        set_command(0x01, B, 0, false, true),
        set_command(0x08, A, 10, false, true), // first LCG result: 4
        set_command(0x08, B, 10, false, true), // second LCG result: 2
    ]);
    let mut vm = HdmvVm::new(index.clone(), movie.clone());
    vm.enter_first_play().expect("first-play entry");
    assert_eq!(vm.run().expect("RND object runs"), HdmvRunOutcome::Terminated);
    assert_eq!(vm.gpr(A), 4, "first RAND_u32 result from seed 1");
    assert_eq!(vm.gpr(B), 2, "second RAND_u32 result from seed 1");
    assert!(vm.crit().is_empty(), "RND complaints: {:?}", vm.crit());

    let (got, crit) = run_set_case(0x08, 0, 0);
    assert_eq!(got, 1, "zero range returns the reference fallback");
    assert!(
        crit.iter().any(|line| line.contains("invalid range (0)")),
        "zero range must be reported, got {crit:?}"
    );
}

#[test]
fn entry_policy_writes_psr4() {
    let index = fixture_index();
    let movie = fixture_movie();

    let mut vm = HdmvVm::new(index.clone(), movie.clone());
    vm.enter_first_play().expect("first-play entry");
    assert_eq!(vm.psr(4), 0xffff, "the BLURAY_TITLE_FIRST_PLAY arm");

    let mut vm = HdmvVm::new(index.clone(), movie.clone());
    vm.enter_top_menu().expect("top-menu entry");
    assert_eq!(vm.psr(4), 0, "the BLURAY_TITLE_TOP_MENU arm");
}

#[test]
fn play_pl_emits_and_suspends() {
    let index = fixture_index();
    let movie = MovieObjectFile {
        version: 0x0100,
        extension_data_start: 0,
        objects: vec![MovieObject {
            resume_intention_flag: false,
            menu_call_mask: true,
            title_search_mask: true,
            commands: vec![bdj_disc::bdmv::HdmvCommand {
                operand_count: 1,
                group: 0,
                subgroup: 2,
                dst_is_value: true,
                src_is_value: false,
                branch: 0, // PLAY_PL
                compare: 0,
                set: 0,
                dst: 0x32,
                src: 0,
            }],
        }],
    };
    let mut vm = HdmvVm::new(index.clone(), movie.clone());
    vm.record();
    vm.enter_first_play().expect("entry");
    let outcome = vm.run().expect("run to the suspension");
    assert_eq!(
        outcome,
        HdmvRunOutcome::SuspendedAtPlaylist { pl_ref: 0x32 },
        "PLAY_PL suspends with its reference"
    );
    assert!(
        matches!(vm.events().last(), Some(bdj_hdmv::vm::HdmvEvent::PlayPl { pl_ref: 0x32, playitem: None, mark: None })),
        "the PLAY_PL event is emitted, not executed"
    );
    vm.resume_after_playlist().expect("resume");
    let outcome = vm.run().expect("run after resume");
    assert_eq!(outcome, HdmvRunOutcome::Terminated, "one past the PLAY_PL ends the object");
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO"]
fn real_disc_router_lands_bdjo_11110() {
    let source = LocalDiscSource::open(&disc_image::disc_image()).expect("open the image");
    let udf = UdfImage::open(Arc::new(source)).expect("read the file system");
    let bdmv = bdj_disc::bdmv::Bdmv::new(&udf);
    let index = bdmv.index().expect("parse the disc's index.bdmv");
    let movie = bdmv.movie_object().expect("parse the disc's MovieObject.bdmv");

    let outcome = boot(HdmvBootEntry::FirstPlay, &index, &movie)
        .expect("the real disc's first-play chain must run");
    eprintln!(
        "real disc: {} steps, landing {:?}, PSR4 {}",
        outcome.steps, outcome.outcome, outcome.psr4
    );
    assert_eq!(
        outcome.outcome,
        HdmvRunOutcome::LandedBdjo {
            title: 3,
            bdjo_name: "11110".to_string(),
        }
    );
    assert_eq!(outcome.steps, 1447, "libbluray takes as many steps on this disc");
    assert_eq!(outcome.psr4, 3);
}
