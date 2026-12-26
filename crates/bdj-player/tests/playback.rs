//! Reading playlists: trimming, events, seeking, stills and damage.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use bdj_player::{
    Disc, Error, MarkKind, PacketFormat, PlaybackEvent as Event, PlayerRegisters, PlaylistReader,
    Psr, ReadOutcome, ReaderOptions, RegisterFile, Still, Ticks,
};
use common::*;

fn open(disc: &Arc<Disc>, playlist: u32) -> PlaylistReader {
    PlaylistReader::open(disc, playlist, ReaderOptions::default()).unwrap()
}

/// Clip 1 runs from 10 s to 18 s; clip 2 from 100 s to 106 s.
fn two_clips() -> DiscBuilder {
    DiscBuilder::default()
        .clip(Clip::new("00001", 10, 8))
        .clip(Clip::new("00002", 100, 6))
}

fn seconds(s: u32) -> Ticks {
    Ticks::from(s * SECOND)
}

#[test]
fn only_what_lies_between_in_and_out_times_is_played() {
    let disc = two_clips()
        .playlist(
            1,
            Playlist::new(vec![
                Item::new("00001", 12, 14),
                Item::new("00002", 101, 102),
            ]),
        )
        .build();
    let (bytes, _) = play(&mut open(&disc, 1), 4096);
    assert_eq!(times(&bytes, VIDEO), [120, 130, 140, 1010, 1020]);
    assert_eq!(times(&bytes, AUDIO), [125, 135, 1015]);
}

#[test]
fn the_place_read_to_moves_by_what_was_read_until_a_jump() {
    let items = vec![
        Item::new("00001", 12, 14),
        Item::new("00001", 14, 15),
        Item::new("00002", 101, 102),
    ];
    // The clip's clock passes the first item's end a unit before the last packet the item could need.
    let clock_at = |stream: &mut Vec<u8>, packet: usize, seconds: u64| {
        let mut mux = Mux::default();
        mux.pcr(seconds * 90_000 + 900);
        stream[packet * 192..][..192].copy_from_slice(&mux.out);
    };
    let disc = two_clips()
        .edit("/BDMV/STREAM/00001.m2ts", |stream| {
            clock_at(stream, 34, 13);
            clock_at(stream, 50, 14);
        })
        .playlist(1, Playlist::new(items))
        .build();
    let mut reader = open(&disc, 1);
    let mut buf = [0; 192 * 5];
    let mut last = None;
    loop {
        let read = match reader.read(&mut buf).unwrap() {
            ReadOutcome::Data(n) => n as u64,
            ReadOutcome::Event(_) => 0,
            _ => break,
        };
        let place = reader.position().read;
        // The program tables just ahead of a jump's target are read too.
        if let Some(last) = last {
            assert_eq!(place, last + read, "in item {}", reader.position().item);
        }
        if read > 0 || last.is_some() {
            last = Some(place);
        }
    }
    let end = reader.position();
    assert!(end.read < end.byte, "nothing was left out");
    reader.seek_item(1).unwrap();
    assert_eq!(reader.position().read, reader.position().byte);
}

#[test]
fn an_extracted_disc_plays_like_the_original() {
    let builder = two_clips().playlist(1, Playlist::new(vec![Item::new("00001", 12, 14)]));
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("extracted-disc");
    builder.extract_to(&root);
    let folder = Arc::new(Disc::open_folder(&root).unwrap());
    assert_eq!(folder.playlists().unwrap(), [1]);
    assert!(play(&mut open(&folder, 1), 4096).0 == play(&mut open(&builder.build(), 1), 4096).0);
}

#[test]
fn a_seamless_item_continues_from_the_very_start_of_its_clip() {
    let items = vec![
        Item::new("00001", 10, 17),
        Item::new("00002", 100, 105).seamless(),
    ];
    let disc = two_clips().playlist(1, Playlist::new(items)).build();
    let timeline = disc.timeline(1, 0).unwrap();
    let starts: Vec<_> = timeline
        .segments
        .iter()
        .map(|s| (s.start_packet, s.end_packet, s.title_packet))
        .collect();
    assert_eq!(starts, [(0, 128, 0), (0, 96, 128)]);
    assert_eq!(timeline.duration, seconds(12));
}

#[test]
fn events_mark_exact_places_in_the_stream() {
    let mut last = Item::new("00002", 100, 105);
    last.still = (1, 9);
    let playlist = Playlist {
        marks: vec![(1, 0, 10), (1, 0, 15), (2, 0, 16), (1, 1, 102)],
        ..Playlist::new(vec![Item::new("00001", 10, 17), last])
    };
    let disc = two_clips().playlist(1, playlist).build();
    let (bytes, events) = play(&mut open(&disc, 1), 1000);
    let at = |packet: u32, event| (u64::from(packet) * 192, event);
    let second = 128 - TABLES;
    let item = |item, clip: &str| Event::ItemStarted {
        item,
        clip_id: clip.into(),
    };
    let mark = |mark, kind| Event::MarkReached { mark, kind };
    let events: Vec<_> = events
        .into_iter()
        .filter(|(_, e)| !matches!(e, Event::StreamsSelected(_)))
        .collect();
    assert_eq!(
        events,
        [
            at(0, Event::PlaylistStarted { playlist: 1 }),
            at(0, item(0, "00001")),
            at(
                0,
                Event::Discontinuity {
                    pts_offset: 900_000,
                    reset: true
                }
            ),
            at(0, Event::ChapterStarted { chapter: 0 }),
            at(3, mark(0, MarkKind::Chapter)),
            at(5 * GOP + 3, mark(1, MarkKind::Chapter)),
            at(5 * GOP + 3, Event::ChapterStarted { chapter: 1 }),
            at(6 * GOP + 3, mark(2, MarkKind::Link)),
            at(128, item(1, "00002")),
            at(
                128,
                Event::Discontinuity {
                    pts_offset: (100 - 7) * 90_000,
                    reset: true
                }
            ),
            at(second + 2 * GOP + 3, mark(3, MarkKind::Chapter)),
            at(second + 2 * GOP + 3, Event::ChapterStarted { chapter: 2 }),
            at(
                second + 6 * GOP,
                Event::Still(Still::For(Duration::from_secs(9)))
            ),
            at(second + 6 * GOP, Event::EndOfPlaylist),
        ]
    );
    assert_eq!(bytes.len() as u64, open(&disc, 1).len());
}

#[test]
fn any_buffer_size_and_format_yields_the_same_packets() {
    let items = vec![Item::new("00001", 11, 16), Item::new("00002", 101, 104)];
    let disc = two_clips()
        .playlist(
            1,
            Playlist::new(items).chapters(&[(0, 11), (0, 13), (1, 102)]),
        )
        .build();
    let (expected, expected_events) = play(&mut open(&disc, 1), 1 << 16);
    for size in [1, 100, 188, 192, 193, 5000] {
        let (bytes, events) = play(&mut open(&disc, 1), size);
        assert!(
            bytes == expected && events == expected_events,
            "{size}-byte reads"
        );
    }
    let ts: Vec<_> = expected
        .chunks(192)
        .flat_map(|p| &p[4..])
        .copied()
        .collect();
    for size in [1, 188, 1000] {
        let options = ReaderOptions {
            format: PacketFormat::Ts,
            ..Default::default()
        };
        let mut reader = PlaylistReader::open(&disc, 1, options).unwrap();
        assert!(
            play(&mut reader, size).0 == ts,
            "{size}-byte reads of plain packets"
        );
    }
}

#[test]
fn seeks_land_on_the_access_point_before_the_target() {
    let items = vec![Item::new("00001", 10, 17), Item::new("00002", 100, 105)];
    let disc = two_clips()
        .playlist(1, Playlist::new(items).chapters(&[(0, 10), (1, 102)]))
        .build();
    let mut reader = open(&disc, 1);
    let second = 128 - TABLES;
    type Seek = fn(&mut PlaylistReader) -> bdj_player::Result<bdj_player::Position>;
    let cases: [(&str, Seek, usize, u32, u32); 8] = [
        (
            "time",
            |r| r.seek_time(Ticks(3 * 45_000 + 40_000)),
            0,
            3 * GOP + 3,
            3,
        ),
        (
            "time in the second item",
            |r| r.seek_time(Ticks(8 * 45_000 + 300)),
            1,
            second + GOP + 3,
            8,
        ),
        ("start", |r| r.seek_time(Ticks(0)), 0, 3, 0),
        ("chapter", |r| r.seek_chapter(1), 1, second + 2 * GOP + 3, 9),
        ("mark", |r| r.seek_mark(0), 0, 3, 0),
        ("item", |r| r.seek_item(1), 1, 128, 7),
        ("byte", |r| r.seek_byte(192 * 40), 0, 2 * GOP + 3, 2),
        (
            "byte in the second item",
            |r| r.seek_byte(192 * 200),
            1,
            second + 4 * GOP + 3,
            11,
        ),
    ];
    for (name, seek, item, packet, time) in cases {
        let position = seek(&mut reader).unwrap();
        assert_eq!(
            (position.item, position.byte),
            (item, u64::from(packet) * 192),
            "{name}"
        );
        // The EP map rounds times down to 256 ticks.
        assert!(
            seconds(time).0 - position.time.0 < 256,
            "{name}: {position:?}"
        );
        let mut packets = vec![0; 192 * 8];
        while !matches!(reader.read(&mut packets).unwrap(), ReadOutcome::Data(_)) {}
        let pid =
            |i: usize| u16::from_be_bytes([packets[i * 192 + 5] & 0x1F, packets[i * 192 + 6]]);
        assert_eq!(
            [pid(0), pid(1), pid(2), pid(3)],
            [0, 0x100, 0x1001, VIDEO],
            "{name} starts with the tables"
        );
    }
}

#[test]
fn seeking_outside_the_playlist_changes_nothing() {
    let disc = two_clips()
        .playlist(
            1,
            Playlist::new(vec![Item::new("00001", 10, 17)]).chapters(&[(0, 10)]),
        )
        .build();
    let mut reader = open(&disc, 1);
    reader.seek_time(seconds(3)).unwrap();
    let before = reader.position();
    let end = reader.len();
    for result in [
        reader.seek_time(seconds(7)),
        reader.seek_chapter(1),
        reader.seek_mark(1),
        reader.seek_item(1),
        reader.seek_byte(end),
    ] {
        assert!(
            matches!(result, Err(Error::OutOfRange { .. })),
            "{result:?}"
        );
    }
    assert_eq!(reader.position(), before);
}

#[test]
fn a_seek_drops_stale_events_but_not_news() {
    let items = vec![Item::new("00001", 10, 17), Item::new("00002", 100, 105)];
    let disc = two_clips()
        .playlist(1, Playlist::new(items).chapters(&[(0, 10), (0, 14)]))
        .build();
    let mut reader = open(&disc, 1);
    let take = |reader: &mut PlaylistReader| {
        let mut events = Vec::new();
        while let ReadOutcome::Event(event) = reader.read(&mut [0; 64]).unwrap() {
            events.push(event);
        }
        events
    };
    reader.seek_time(seconds(5)).unwrap();
    let events = take(&mut reader);
    assert_eq!(events[0], Event::PlaylistStarted { playlist: 1 });
    assert!(matches!(events[1], Event::Seeked { .. }));
    assert!(events.contains(&Event::ItemStarted {
        item: 0,
        clip_id: "00001".into()
    }));
    assert!(events.contains(&Event::ChapterStarted { chapter: 1 }));

    reader.seek_time(seconds(6)).unwrap();
    let events = take(&mut reader);
    assert_eq!(events.len(), 2, "same item, same chapter: {events:?}");
    assert_eq!(
        events[1],
        Event::Discontinuity {
            pts_offset: 900_000,
            reset: true
        }
    );
}

#[test]
fn stills_hold_until_released() {
    for (mode, still) in [
        ((1, 5), Still::For(Duration::from_secs(5))),
        ((2, 0), Still::Forever),
    ] {
        let mut first = Item::new("00001", 10, 17);
        first.still = mode;
        let disc = two_clips()
            .playlist(1, Playlist::new(vec![first, Item::new("00002", 100, 105)]))
            .build();
        let mut reader = open(&disc, 1);
        assert!(!reader.skip_still().unwrap());
        let mut buf = vec![0; 1 << 16];
        while reader.read(&mut buf).unwrap() != ReadOutcome::Event(Event::Still(still)) {}
        assert_eq!(reader.read(&mut buf).unwrap(), ReadOutcome::Still(still));
        assert_eq!(reader.read(&mut buf).unwrap(), ReadOutcome::Still(still));
        assert!(reader.skip_still().unwrap());
        let next = reader.read(&mut buf).unwrap();
        assert_eq!(
            next,
            ReadOutcome::Event(Event::ItemStarted {
                item: 1,
                clip_id: "00002".into()
            })
        );
        reader.seek_item(0).unwrap();
        assert!(matches!(
            reader.read(&mut buf).unwrap(),
            ReadOutcome::Event(Event::Seeked { .. })
        ));
    }
}

#[test]
fn a_finished_playlist_can_be_rewound() {
    let disc = two_clips()
        .playlist(1, Playlist::new(vec![Item::new("00001", 10, 17)]))
        .build();
    let mut reader = open(&disc, 1);
    let (first, _) = play(&mut reader, 4096);
    assert_eq!(reader.read(&mut [0; 192]).unwrap(), ReadOutcome::End);
    reader.seek_time(Ticks(0)).unwrap();
    assert!(play(&mut reader, 4096).0 == first);
}

#[test]
fn missing_files_are_errors() {
    let disc = two_clips()
        .playlist(
            1,
            Playlist::new(vec![Item::new("00001", 10, 17), Item::new("00009", 0, 5)]),
        )
        .playlist(2, Playlist::default())
        .build();
    let error = |playlist| {
        PlaylistReader::open(&disc, playlist, ReaderOptions::default())
            .err()
            .unwrap()
    };
    assert!(matches!(error(3), Error::PlaylistMissing(3)));
    assert!(matches!(
        disc.title_info(3, 0),
        Err(Error::PlaylistMissing(3))
    ));
    assert!(matches!(error(2), Error::PlaylistEmpty(2)));

    let mut reader = open(&disc, 1);
    let mut buf = vec![0; 1 << 16];
    let mut read = 0;
    let error = loop {
        match reader.read(&mut buf) {
            Ok(ReadOutcome::Data(n)) => read += n,
            Ok(_) => {}
            Err(error) => break error,
        }
    };
    assert_eq!(read, 128 * 192, "the first item is delivered in full");
    assert!(matches!(&error, Error::ClipMissing(clip) if clip == "00009"));
}

#[test]
fn damage_is_skipped_and_reported() {
    let path = "/BDMV/STREAM/00001.m2ts";
    let playlist = || Playlist::new(vec![Item::new("00001", 10, 17)]);
    let lost = |clip_packet| Event::DataLost {
        item: 0,
        clip_packet,
    };

    let disc = two_clips()
        .playlist(1, playlist())
        .edit(path, |m2ts| m2ts[32 * 192..33 * 192].fill(0))
        .build();
    let (bytes, events) = play(&mut open(&disc, 1), 4096);
    assert_eq!(bytes.len(), 96 * 192);
    assert!(events.contains(&(32 * 192, lost(64))));

    let disc = two_clips()
        .playlist(1, playlist())
        .edit(path, |m2ts| m2ts.truncate(96 * 192))
        .build();
    let (bytes, events) = play(&mut open(&disc, 1), 4096);
    assert_eq!(bytes.len(), 96 * 192);
    assert!(events.contains(&(96 * 192, lost(96))));
}

#[test]
fn scrambled_streams_are_refused() {
    let disc = DiscBuilder::default()
        .clip(Clip::new("00001", 0, 30))
        .playlist(1, Playlist::new(vec![Item::new("00001", 0, 29)]))
        .edit("/BDMV/STREAM/00001.m2ts", |m2ts| {
            for unit in m2ts.chunks_mut(32 * 192) {
                unit[16..].fill(0xA5);
            }
        })
        .build();
    let mut reader = open(&disc, 1);
    let error = std::iter::from_fn(|| Some(reader.read(&mut [0; 4096]))).find_map(Result::err);
    assert!(matches!(error, Some(Error::Encrypted)));
}

#[test]
fn an_overlong_clip_ends_with_its_item() {
    // Without a later access point, the clip's packets run on to its end.
    let clip = Clip::new("00001", 0, 60);
    let disc = DiscBuilder::default()
        .clip(clip)
        .playlist(1, Playlist::new(vec![Item::new("00001", 0, 5)]))
        .edit("/BDMV/CLIPINF/00001.clpi", |clpi| clpi[16..20].fill(0))
        .build();
    let mut reader = open(&disc, 1);
    assert_eq!(reader.len(), 960 * 192);
    let (bytes, _) = play(&mut reader, 4096);
    assert_eq!(times(&bytes, VIDEO), [0, 10, 20, 30, 40, 50]);
    assert_eq!(
        bytes.len(),
        128 * 192,
        "up to the end of the unit where the clock passes 5 s"
    );
}

#[test]
fn registers_follow_playback() {
    let registers = Arc::new(RegisterFile::default());
    let items = vec![Item::new("00001", 10, 17), Item::new("00002", 100, 105)];
    let disc = two_clips()
        .playlist(7, Playlist::new(items).chapters(&[(0, 10), (1, 102)]))
        .build();
    let options = ReaderOptions {
        registers: registers.clone(),
        ..Default::default()
    };
    let mut reader = PlaylistReader::open(&disc, 7, options).unwrap();
    let read = |psr| registers.read(psr);
    assert_eq!(
        [
            read(Psr::PLAYLIST),
            read(Psr::PLAY_ITEM),
            read(Psr::CHAPTER),
            read(Psr::ANGLE)
        ],
        [7, 0, 1, 1]
    );
    assert_eq!(read(Psr::TIME), 10 * SECOND);
    reader.seek_chapter(1).unwrap();
    assert_eq!([read(Psr::PLAY_ITEM), read(Psr::CHAPTER)], [1, 2]);
    assert_eq!(read(Psr::TIME), (102 * SECOND) & !0xFF);
    reader.report_presented(103 * 90_000);
    assert_eq!(read(Psr::TIME), 103 * SECOND);
}

#[test]
fn taps_receive_whole_pes_packets_while_reading() {
    let mut item = Item::new("00001", 11, 14);
    item.menu = Some(None);
    let disc = DiscBuilder::default()
        .clip(Clip::new("00001", 10, 8).with(MENU))
        .playlist(1, Playlist::new(vec![item]))
        .build();
    let mut reader = open(&disc, 1);
    let seen = Arc::new(Mutex::new(Vec::new()));
    for pid in [MENU, VIDEO] {
        let seen = seen.clone();
        reader.add_tap(pid, move |pes| {
            seen.lock()
                .unwrap()
                .push((pes.pid, pes.pts.unwrap() / 90_000, pes.data))
        });
    }
    reader.remove_taps(VIDEO);
    let (bytes, _) = play(&mut reader, 777);
    let seen = seen.lock().unwrap();
    // Graphics due exactly at the out time are never shown.
    assert_eq!(
        seen.iter().map(|s| (s.0, s.1)).collect::<Vec<_>>(),
        [(MENU, 11), (MENU, 12), (MENU, 13)]
    );
    assert!(seen.iter().all(|s| s.2 == [b'1'; 50]));
    assert_eq!(pes_packets(&bytes, MENU).len(), 3);
}

#[test]
fn time_does_not_run_backwards_with_frames_stored_out_of_order() {
    let clip = Clip::new("00001", 10, 8);
    let mut mux = Mux::default();
    for second in 10..18 {
        let (begin, pts) = (mux.out.len(), second * 90_000);
        mux.section(0x0000);
        mux.section(0x0100);
        mux.pcr(pts - 45_000);
        mux.pes(VIDEO, Some(pts), 1000);
        mux.pes(VIDEO, Some(pts - 9_000), 100);
        while mux.out.len() < begin + GOP as usize * 192 {
            mux.section(0x1FFF);
        }
    }
    let disc = DiscBuilder::default()
        .clip(clip)
        .file("/BDMV/STREAM/00001.m2ts", mux.out)
        .playlist(1, Playlist::new(vec![Item::new("00001", 10, 17)]))
        .build();
    let mut reader = open(&disc, 1);
    reader.seek_time(seconds(3)).unwrap();
    let mut buf = [0; 192];
    let mut last = reader.position().time;
    while !matches!(reader.read(&mut buf).unwrap(), ReadOutcome::End) {
        let time = reader.position().time;
        assert!(time >= last, "{time:?} after {last:?}");
        last = time;
    }
}
