mod common;

use std::sync::Arc;

use bdj_player::{
    Disc, Error, PlaybackEvent as Event, PlaylistReader, ReadOutcome, ReaderOptions, Ticks,
};
use common::*;

/// Two angles over 0-7 s, then a shared clip. `points` controls whether the
/// first angle's clip allows switching mid-way.
fn disc(points: bool) -> Arc<Disc> {
    let mut first = Clip::new("00001", 0, 8);
    first.angle_points = points;
    let mut item = Item::new("00001", 0, 7);
    item.clips.push("00002");
    DiscBuilder::default()
        .clip(first)
        .clip(Clip::new("00002", 0, 8))
        .clip(Clip::new("00003", 50, 4))
        .playlist(1, Playlist::new(vec![item, Item::new("00003", 50, 53)]))
        .build()
}

fn open(disc: &Arc<Disc>, angle: u8) -> PlaylistReader {
    PlaylistReader::open(
        disc,
        1,
        ReaderOptions {
            angle,
            ..Default::default()
        },
    )
    .unwrap()
}

/// (clip, second) of every picture.
fn pictures(bytes: &[u8]) -> Vec<(char, u64)> {
    let pes = pes_packets(bytes, VIDEO);
    pes.iter()
        .map(|p| (p.data[0].into(), p.pts.unwrap() / 90_000))
        .collect()
}

fn read_packets(reader: &mut PlaylistReader, packets: usize) -> Vec<u8> {
    let mut out = Vec::new();
    while out.len() < packets * 192 {
        let mut buf = vec![0; packets * 192 - out.len()];
        if let ReadOutcome::Data(n) = reader.read(&mut buf).unwrap() {
            out.extend(&buf[..n]);
        }
    }
    out
}

fn shown(clips: &str) -> Vec<(char, u64)> {
    clips
        .chars()
        .zip([0, 1, 2, 3, 4, 5, 6, 7, 50, 51, 52, 53])
        .collect()
}

#[test]
fn a_playlist_opens_at_the_requested_angle() {
    let disc = disc(false);
    assert_eq!(disc.title_info(1, 0).unwrap().angle_count, 2);
    assert_eq!(
        pictures(&play(&mut open(&disc, 1), 4096).0),
        shown("222222223333")
    );
    let too_high = PlaylistReader::open(
        &disc,
        1,
        ReaderOptions {
            angle: 2,
            ..Default::default()
        },
    );
    assert!(matches!(too_high.err(), Some(Error::OutOfRange { .. })));
}

#[test]
fn an_immediate_change_resumes_at_the_current_time() {
    let disc = disc(false);
    let mut reader = open(&disc, 0);
    reader.seek_time(Ticks::from(3 * SECOND)).unwrap();
    reader.set_angle(1).unwrap();
    assert_eq!(reader.angle(), 1);
    let (bytes, events) = play(&mut reader, 4096);
    assert_eq!(pictures(&bytes), shown("222222223333")[3..]);
    assert!(events.contains(&(0, Event::AngleChanged { angle: 1 })));
}

#[test]
fn a_seamless_change_waits_for_a_switching_point() {
    // The third case asks while the next switching point is already loaded.
    for (points, read, expected) in [
        (true, 2 * GOP, "112222223333"),
        (false, 2 * GOP, "111111113333"),
        (true, 2 * GOP + 1, "111122223333"),
    ] {
        let disc = disc(points);
        let mut reader = open(&disc, 0);
        let mut bytes = read_packets(&mut reader, read as usize);
        reader.set_angle_seamlessly(1).unwrap();
        let (rest, events) = play(&mut reader, 4096);
        bytes.extend(rest);
        let flushed = events
            .iter()
            .any(|(at, e)| *at < 64 * 192 && matches!(e, Event::Seeked { .. }));
        assert!(!flushed);
        let changed = events
            .iter()
            .filter(|(_, e)| *e == Event::AngleChanged { angle: 1 })
            .count();
        assert_eq!(
            (pictures(&bytes), changed),
            (shown(expected), 1),
            "switching points: {points}, {read} packets read"
        );
    }
}

#[test]
fn a_pending_change_is_applied_by_a_seek_and_cancelled_by_reselecting() {
    let disc = disc(true);
    let mut reader = open(&disc, 0);
    reader.set_angle_seamlessly(1).unwrap();
    reader.seek_time(Ticks(0)).unwrap();
    assert_eq!(pictures(&play(&mut reader, 4096).0), shown("222222223333"));

    let mut reader = open(&disc, 0);
    reader.set_angle_seamlessly(1).unwrap();
    reader.set_angle(0).unwrap();
    assert_eq!(pictures(&play(&mut reader, 4096).0), shown("111111113333"));
}
