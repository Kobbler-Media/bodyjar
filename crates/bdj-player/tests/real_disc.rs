//! Differential tests against the system libbluray on a real disc image.
//!
//! Run with `cargo test -p bdj-player --release --test real_disc -- --ignored`.
//! They need the image, libbluray's headers, a C compiler and ffmpeg, and fail
//! without them. The image is only ever read.

#[path = "../../../tests/disc_image.rs"]
mod disc_image;

#[path = "real_disc/reference.rs"]
mod reference;

#[path = "real_disc/describe.rs"]
mod describe;

#[path = "../../bdj-disc/tests/common/range_server.rs"]
mod range_server;

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bdj_disc::{DiscSource, HttpRangeSource, LocalDiscSource};
use bdj_player::{
    Disc, PacketFormat, PlaylistReader, ReadOutcome, ReaderOptions, Still, Ticks, TitleFilter,
};
use reference::{fnv1a, iso, reference, Region};

const MIB: usize = 1 << 20;

fn open_local() -> Arc<Disc> {
    let source = LocalDiscSource::open(Path::new(&iso())).expect("the test disc image");
    Arc::new(Disc::open(Arc::new(source)).unwrap())
}

fn reader(disc: &Arc<Disc>, playlist: u32, format: PacketFormat) -> PlaylistReader {
    PlaylistReader::open(
        disc,
        playlist,
        ReaderOptions {
            format,
            ..Default::default()
        },
    )
    .unwrap()
}

/// Deterministic offsets spread over `0..end`.
fn scattered(end: u64, count: u64, seed: u64) -> Vec<u64> {
    let mut state = seed;
    let next = |_| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 16) % end
    };
    (0..count).map(next).collect()
}

fn read_up_to(reader: &mut PlaylistReader, len: usize) -> Vec<u8> {
    let mut data = Vec::new();
    reader
        .bytes(|_| ())
        .take(len as u64)
        .read_to_end(&mut data)
        .unwrap();
    data
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO"]
fn title_info_matches_libbluray() {
    let disc = open_local();
    let ours: Vec<_> = disc
        .playlists()
        .unwrap()
        .into_iter()
        .map(|playlist| describe::title(&disc.title_info(playlist, 0).unwrap()))
        .collect();
    let theirs = reference::playlists();
    assert_eq!(ours.len(), theirs.len());
    for (ours, theirs) in ours.iter().zip(&theirs) {
        for (a, b) in ours.lines().zip(theirs.lines()) {
            assert_eq!(a, b, "in {}", theirs.lines().next().unwrap());
        }
        assert_eq!(ours.lines().count(), theirs.lines().count());
    }
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO"]
fn main_title_matches_libbluray() {
    let titles = open_local().titles(TitleFilter::default()).unwrap();
    assert!(titles.unreadable.is_empty());
    assert_eq!(
        format!("main {}\n", titles.main.unwrap()),
        reference(&["main"])
    );
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO"]
fn byte_regions_match_libbluray() {
    let disc = open_local();
    for playlist in [800, 20, 11, 100, 105, 1000] {
        let mut reader = reader(&disc, playlist, PacketFormat::M2ts);
        let mut offsets = vec![0];
        offsets.extend(scattered(reader.len(), 8, playlist.into()));
        let theirs = Region::read("read", playlist, MIB, &offsets);
        assert_eq!(theirs.size, reader.len(), "size of {playlist}");
        for (&offset, theirs) in offsets.iter().zip(&theirs.regions) {
            let landed = reader.seek_byte(offset).unwrap();
            assert_eq!(
                (landed.byte, landed.time.as_90k()),
                (theirs.landed, theirs.time),
                "{playlist} at {offset}"
            );
            let skipped = compare_bytes(
                &mut reader,
                theirs.end,
                &reference::dump(playlist, MIB, offset),
            );
            println!("playlist {playlist} at {offset}: identical, {skipped} packets skipped after an out time");
        }
    }
}

/// Read until `end` and compare with `expected`, the bytes just before it. Returns how many packets
/// the reader left out. It may skip what follows an item's out time, which older libbluray versions
/// deliver, but only if no stream has data there.
fn compare_bytes(reader: &mut PlaylistReader, end: u64, expected: &[u8]) -> usize {
    let start = end - expected.len() as u64;
    let mut at = start;
    let mut skipped = 0;
    let mut buf = vec![0; 1 << 16];
    let mut first = true;
    while at < end {
        // The first read may step back to pick up the program tables.
        let from = if std::mem::take(&mut first) {
            start
        } else {
            reader.position().byte
        };
        match reader.read(&mut buf).unwrap() {
            ReadOutcome::Data(n) => {
                let gap = &expected[(at - start) as usize..(from.min(end) - start) as usize];
                for packet in gap.chunks(192) {
                    let pid = u16::from_be_bytes([packet[5] & 0x1F, packet[6]]);
                    assert!(
                        pid == 0x1FFF || pid <= 0x1001,
                        "skipped data of pid {pid:#x}"
                    );
                    skipped += 1;
                }
                at = from + n as u64;
                let n = (at.min(end) - from.min(end)) as usize;
                let theirs = &expected[(from.min(end) - start) as usize..][..n];
                assert!(buf[..n] == *theirs, "bytes differ after {from}");
            }
            ReadOutcome::Event(_) => first = at == start,
            ReadOutcome::Still(Still::For(_)) => assert!(reader.skip_still().unwrap()),
            ReadOutcome::Still(_) | ReadOutcome::End => break,
        }
    }
    assert!(at >= end, "stopped at {at} of {end}");
    skipped
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO"]
fn time_seeks_land_where_libbluray_does() {
    let disc = open_local();
    for (playlist, count) in [(800, 20), (105, 20), (252, 5)] {
        let mut reader = reader(&disc, playlist, PacketFormat::M2ts);
        let times = scattered(reader.timeline().duration.as_90k(), count, 7);
        let theirs = Region::read("time", playlist, MIB / 8, &times);
        for (&time, theirs) in times.iter().zip(&theirs.regions) {
            let landed = reader.seek_time(Ticks::from_90k(time)).unwrap();
            let data = read_up_to(&mut reader, MIB / 8);
            assert_eq!(
                (landed.byte, landed.time.as_90k(), fnv1a(&data)),
                (theirs.landed, theirs.time, theirs.hash),
                "playlist {playlist} at {time}"
            );
            assert!(landed.time <= Ticks::from_90k(time));
        }
    }
}

/// Pipe part of a playlist into a program and return its output.
fn pipe(reader: &mut PlaylistReader, len: usize, program: &str, args: &[&str]) -> (String, String) {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let data = read_up_to(reader, len);
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || {
        // The program may stop reading once it has seen enough.
        let _ = stdin.write_all(&data);
    });
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    let text = |bytes| String::from_utf8_lossy(bytes).into_owned();
    (text(&output.stdout), text(&output.stderr))
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO"]
fn ffmpeg_plays_the_byte_stream() {
    let disc = open_local();
    for format in [PacketFormat::Ts, PacketFormat::M2ts] {
        let mut reader = reader(&disc, 800, format);
        let probe = [
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "csv=p=0",
            "-",
        ];
        let (streams, _) = pipe(&mut reader, 24 * MIB, "ffprobe", &probe);
        assert!(
            streams.contains("h264") && streams.contains("truehd") && streams.contains("ac3"),
            "{streams}"
        );

        for time in [Ticks(0), Ticks::from_millis(3_600_000)] {
            reader.seek_time(time).unwrap();
            let decode = [
                "-v", "error", "-i", "-", "-map", "0:v:0", "-map", "0:a:0", "-t", "3", "-f",
                "framecrc", "-",
            ];
            let (frames, errors) = pipe(&mut reader, 24 * MIB, "ffmpeg", &decode);
            let video = frames.lines().filter(|l| l.starts_with("0,")).count();
            let audio = frames.lines().filter(|l| l.starts_with("1,")).count();
            let pts = |line: &str| {
                line.split(',')
                    .nth(2)
                    .unwrap()
                    .trim()
                    .parse::<i64>()
                    .unwrap()
            };
            let shown: Vec<_> = frames
                .lines()
                .filter(|l| l.starts_with("0,"))
                .map(pts)
                .collect();
            assert!(
                shown.windows(2).all(|w| w[1] == w[0] + 1),
                "pictures missing: {shown:?}"
            );
            println!(
                "{format:?} at {} ms: {video} pictures, {audio} audio frames",
                time.as_millis()
            );
            assert!(
                video >= 48 && audio > 1000,
                "{format:?} at {time:?}: {video} pictures, {audio} audio frames"
            );
            assert_eq!(errors, "", "{format:?} at {time:?}");
        }
    }
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO"]
fn a_tap_delivers_subtitles_from_the_film() {
    let disc = open_local();
    let mut reader = reader(&disc, 800, PacketFormat::Ts);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    reader.add_tap(reader.streams().pg[0].pid, move |pes| {
        sink.lock().unwrap().push(pes)
    });
    reader.seek_time(Ticks::from_millis(600_000)).unwrap();
    read_up_to(&mut reader, 256 * MIB);
    let seen = seen.lock().unwrap();
    println!("{} subtitle segments", seen.len());
    assert!(!seen.is_empty());
    for pes in seen.iter() {
        // Each PES packet carries one segment: a type, a length, that much data.
        let length = usize::from(u16::from_be_bytes([pes.data[1], pes.data[2]]));
        assert!(
            matches!(pes.data[0], 0x14..=0x17 | 0x80),
            "segment type {:#x}",
            pes.data[0]
        );
        assert_eq!(pes.data.len(), 3 + length);
    }
}

/// Adds a network's round trip to every read.
struct Distant(Arc<dyn DiscSource>, Duration);

impl DiscSource for Distant {
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> bdj_disc::Result<()> {
        std::thread::sleep(self.1);
        self.0.read_at(offset, buf)
    }

    fn len(&self) -> u64 {
        self.0.len()
    }
}

#[test]
#[ignore = "needs a real disc in BODYJAR_DISC_ISO"]
fn http_and_local_reads_agree_and_report_their_cost() {
    let server = range_server::RangeServer::start(Path::new(&iso()));
    let local: Arc<dyn DiscSource> = Arc::new(LocalDiscSource::open(Path::new(&iso())).unwrap());
    let http: Arc<dyn DiscSource> = Arc::new(HttpRangeSource::new(&server.url()).unwrap());
    let distant = Arc::new(Distant(http.clone(), Duration::from_millis(20)));
    let mut hashes = Vec::new();
    for (name, source) in [("local", local), ("http", http), ("http+20ms", distant)] {
        reference::forget_cached_pages();
        let start = Instant::now();
        let disc = Arc::new(Disc::open(source).unwrap());
        let log = |what: &str| {
            let stats = disc.cache_stats().unwrap();
            println!(
                "{name:9} {what:26} {:9.1?} {:4} requests {:6} KiB",
                start.elapsed(),
                stats.requests,
                stats.bytes >> 10
            );
        };
        log("disc open");
        let mut reader = reader(&disc, 800, PacketFormat::Ts);
        log("playlist 800 open");
        let mut hash = vec![fnv1a(&read_up_to(&mut reader, 188))];
        log("first packet");
        hash.push(fnv1a(&read_up_to(&mut reader, 32 * MIB)));
        log("32 MiB read");
        reader.seek_time(Ticks::from_millis(3_600_000)).unwrap();
        hash.push(fnv1a(&read_up_to(&mut reader, 188)));
        log("seek to 1 h, first packet");
        disc.titles(TitleFilter::default()).unwrap();
        log("all playlists listed");
        hashes.push(hash);
    }
    assert!(hashes.windows(2).all(|w| w[0] == w[1]));
}
