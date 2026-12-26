//! Runs `tools/player-diff/bdref.c`, compiled on first use.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use super::disc_image::disc_image;

pub fn iso() -> String {
    disc_image().into_os_string().into_string().unwrap()
}

fn tool() -> &'static Path {
    static TOOL: OnceLock<PathBuf> = OnceLock::new();
    TOOL.get_or_init(|| {
        let source = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/player-diff/bdref.c"
        );
        let tool = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bdref");
        let status = Command::new("cc")
            .args(["-O2", "-o"])
            .arg(&tool)
            .args([source, "-lbluray"])
            .status()
            .unwrap();
        assert!(status.success(), "bdref does not compile");
        tool
    })
}

fn run(args: &[&str]) -> Vec<u8> {
    let output = Command::new(tool()).arg(iso()).args(args).output().unwrap();
    assert!(output.status.success(), "bdref {args:?} failed");
    output.stdout
}

pub fn reference(args: &[&str]) -> String {
    String::from_utf8(run(args)).unwrap()
}

/// The bytes libbluray delivers after seeking to `offset`.
pub fn dump(playlist: u32, len: usize, offset: u64) -> Vec<u8> {
    run(&[
        "dump",
        &playlist.to_string(),
        &len.to_string(),
        &offset.to_string(),
    ])
}

/// Ask the kernel to drop the image from its page cache, for honest timing.
pub fn forget_cached_pages() {
    let image = format!("if={}", iso());
    let status = Command::new("dd")
        .args([&image, "iflag=nocache", "count=0", "status=none"])
        .status()
        .unwrap();
    assert!(status.success());
}

/// libbluray's description of every playlist, by playlist number.
pub fn playlists() -> Vec<String> {
    let text = reference(&["info"]);
    let mut all: Vec<_> = text
        .split("playlist ")
        .skip(1)
        .map(|p| format!("playlist {p}"))
        .collect();
    all.sort_by_key(|p| p.split(' ').nth(1).unwrap().parse::<u32>().unwrap());
    all
}

#[derive(Debug, PartialEq, Eq)]
pub struct Region {
    pub landed: u64,
    pub time: u64,
    pub end: u64,
    pub len: usize,
    pub hash: u64,
}

pub struct Regions {
    pub size: u64,
    pub regions: Vec<Region>,
}

impl Region {
    pub fn read(mode: &str, playlist: u32, len: usize, targets: &[u64]) -> Regions {
        let mut args = vec![mode.to_string(), playlist.to_string(), len.to_string()];
        args.extend(targets.iter().map(u64::to_string));
        let text = reference(&args.iter().map(String::as_str).collect::<Vec<_>>());
        let mut lines = text.lines();
        let regions = |line: &str| {
            let field = |name: &str| line.split(' ').find_map(|f| f.strip_prefix(name)).unwrap();
            Region {
                landed: field("landed=").parse().unwrap(),
                time: field("time=").parse().unwrap(),
                end: field("end=").parse().unwrap(),
                len: field("n=").parse().unwrap(),
                hash: u64::from_str_radix(field("fnv="), 16).unwrap(),
            }
        };
        Regions {
            size: lines
                .next()
                .unwrap()
                .strip_prefix("size ")
                .unwrap()
                .parse()
                .unwrap(),
            regions: lines.map(regions).collect(),
        }
    }
}

pub fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}
