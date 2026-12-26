mod common;

use std::sync::Arc;

use bdj_player::{Disc, Error, PacketFormat, SubPathKind, SubPathReader, Ticks};
use common::*;

fn disc() -> Arc<Disc> {
    let mut item = Item::new("00001", 0, 7);
    item.menu = Some(Some((0, 0)));
    let playlist = Playlist {
        sub_paths: vec![
            SubPath {
                kind: 3,
                items: vec![("00005", 1, 2)],
            },
            SubPath {
                kind: 6,
                items: vec![("00006", 21, 23), ("00007", 40, 41)],
            },
        ],
        ..Playlist::new(vec![item])
    };
    let mut text = Clip::new("00005", 0, 4).with(MENU);
    text.application = 6;
    DiscBuilder::default()
        .clip(Clip::new("00001", 0, 8))
        .clip(text)
        .clip(Clip::new("00006", 20, 6))
        .clip(Clip::new("00007", 40, 4))
        .playlist(1, playlist)
        .build()
}

fn read_all(reader: &mut SubPathReader, size: usize) -> Vec<u8> {
    let (mut out, mut buf) = (Vec::new(), vec![0; size]);
    loop {
        match reader.read(&mut buf).unwrap() {
            0 => return out,
            n => out.extend(&buf[..n]),
        }
    }
}

fn open(sub_path: u8) -> SubPathReader {
    SubPathReader::open(&disc(), 1, sub_path, 0, PacketFormat::M2ts).unwrap()
}

#[test]
fn a_menu_is_read_whole() {
    let disc = disc();
    let info = disc.title_info(1, 0).unwrap();
    let menu = &info.clips[0].streams.ig[0];
    let (sub_path, sub_clip) = (menu.sub_path_id.unwrap(), menu.sub_clip_id.unwrap());
    let mut reader = SubPathReader::open(&disc, 1, sub_path, sub_clip, PacketFormat::M2ts).unwrap();
    assert_eq!(reader.kind(), SubPathKind::Menu);
    let bytes = read_all(&mut reader, 1000);
    assert!(bytes == Clip::new("00005", 0, 4).with(MENU).stream());
    assert_eq!(times(&bytes, MENU), [0, 10, 20, 30]);
    assert_eq!(
        reader.segments()[0].clip.as_ref().unwrap().text_fonts,
        ["00001"]
    );
}

#[test]
fn picture_in_picture_is_trimmed_to_its_times() {
    let mut reader = open(1);
    assert_eq!(reader.kind(), SubPathKind::AsyncPip);
    assert_eq!(
        times(&read_all(&mut reader, 4096), VIDEO),
        [210, 220, 230, 400, 410]
    );
    assert_eq!(reader.item(), 1);
    let odd_reads = read_all(&mut open(1), 77);
    assert!(odd_reads == read_all(&mut open(1), 4096));
}

#[test]
fn a_sub_path_seeks_on_its_own_timeline() {
    let mut reader = open(1);
    reader.read(&mut [0; 100]).unwrap();
    for (time, expected) in [
        (2 * SECOND + 500, &[400, 410][..]),
        (SECOND + 500, &[220, 230, 400, 410]),
    ] {
        reader.seek_time(Ticks::from(time)).unwrap();
        assert_eq!(times(&read_all(&mut reader, 4096), VIDEO), expected);
    }
    assert!(matches!(
        reader.seek_time(Ticks::from(3 * SECOND)),
        Err(Error::OutOfRange { .. })
    ));
}

#[test]
fn unknown_sub_paths_are_errors() {
    for (sub_path, sub_clip) in [(2, 0), (0, 1)] {
        let result = SubPathReader::open(&disc(), 1, sub_path, sub_clip, PacketFormat::Ts);
        assert!(matches!(result.err(), Some(Error::OutOfRange { .. })));
    }
}
