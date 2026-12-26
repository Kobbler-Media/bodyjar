//! A disc built in memory. Title 0 (top menu) and first play run a menu app on playlist 00800, with
//! two items and two marks; titles 1 to 5 have the one-item playlists 00250 to 00254. The bytes go
//! through bdj-disc's parsers.
#![allow(dead_code)]

use std::collections::BTreeMap;

use bdj_disc::bdmv::{BdjoFile, IndexFile};
use bdj_disc::bits::BitWriter;
use bdj_disc::mpls::MplsPlaylist;
use bdj_platform::lifecycle::AppSpec;
use bdj_platform::playback::disc::DiscStructure;
use bdj_platform::ClockPlayer;

pub const XLET: &str = "playback/MetadataXlet";

/// gen.sh rebuilds these.
pub fn fixture_classes() -> Vec<(&'static str, Vec<u8>)> {
    vec![("playback/MetadataXlet", include_bytes!("classes/playback/MetadataXlet.class").to_vec())]
}

pub fn spec() -> AppSpec {
    AppSpec {
        oid: 0x1234,
        aid: 0x5678,
        xlet_class: XLET.to_string(),
        home: "/bd/home".to_string(),
        args: vec![],
        scope: None,
    }
}

pub fn patch_u32(bytes: &mut [u8], at: usize, v: u32) {
    bytes[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

fn write_bdj_ref(w: &mut BitWriter, name: &str) {
    w.write(2, 2); // object type: BD-J
    w.skip(30);
    write_bdj_payload(w, name);
}

/// The part after the object type, which titles write with an access field.
fn write_bdj_payload(w: &mut BitWriter, name: &str) {
    w.write(2, 2); // playback type: movie
    w.skip(14);
    w.write_string(name, 5);
    w.skip(8);
}

pub fn index_bytes(top: &str, first: &str, titles: &[&str]) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x494E_4458, 32); // "INDX"
    w.write(0x3032_3030, 32); // version "0200"
    w.write(78, 32); // index table starts after the app-info record
    w.write(0, 32); // no extension data
    w.skip(24 * 8); // padding up to byte 40

    // App-info record at byte 40: length 34, then the flags.
    w.write(34, 32);
    w.skip(1);
    w.write(0, 1); // 2D output
    w.write(1, 1); // movie objects exist
    w.skip(1);
    w.write(1, 4); // SDR
    w.write(6, 4); // 1080p
    w.write(2, 4); // 24 fps
    for i in 0..32u32 {
        w.write(0xA0 + i, 8);
    }
    w.align(); // lands on byte 78

    let index_at = w.len_bytes();
    w.write(0, 32); // index_len (patched)
    write_bdj_ref(&mut w, top);
    write_bdj_ref(&mut w, first);
    w.write(titles.len() as u32, 16);
    for t in titles {
        w.write(2, 2); // object type: BD-J
        w.write(0, 2); // access: permitted
        w.skip(28);
        write_bdj_payload(&mut w, t);
    }
    let mut bytes = w.into_vec();
    let index_len = (bytes.len() - index_at - 4) as u32;
    patch_u32(&mut bytes, index_at, index_len);
    bytes
}

/// One autostart app on the given playlists, named by their five digits.
pub fn bdjo_bytes(name: &str, playlists: &[&str], class: &str, aid: u16) -> Vec<u8> {
    bdjo_bytes_ex(name, playlists, class, aid, false, true)
}

pub fn bdjo_bytes_ex(
    name: &str,
    playlists: &[&str],
    class: &str,
    aid: u16,
    access_all: bool,
    autostart: bool,
) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x4244_4A4F, 32); // "BDJO"
    w.write(0x3032_3030, 32); // version "0200"
    w.skip(8 * 40); // address table

    // Terminal info.
    w.skip(32); // length
    w.write_string("*****", 5); // no default font
    w.write(1, 4); // initial HAVi config id
    w.write(1, 1); // menu call allowed
    w.write(0, 1);
    w.skip(34);

    // App cache: one JAR entry.
    w.skip(32); // length
    w.write(1, 8); // num items
    w.skip(8);
    w.write(1, 8); // type: JAR file
    w.write_string(name, 5);
    w.write_string("*.*", 3); // always cached
    w.skip(24);

    // Accessible playlists.
    w.skip(32); // length
    w.write(playlists.len() as u32, 11);
    w.write(u32::from(access_all), 1);
    w.write(u32::from(autostart), 1);
    w.skip(19);
    for pl in playlists {
        w.write_string(pl, 5);
        w.skip(8);
    }

    // Application management table: one autostart app.
    w.skip(32); // length
    w.write(1, 8);
    w.skip(8);
    w.write(1, 8); // control code: autostart
    w.write(1, 4); // app type: BD-J app
    w.skip(4);
    w.write(0x001C, 32); // org id: industry standard
    w.write(u32::from(aid), 16);
    w.skip(80); // descriptor tag + length
    w.write(1, 4); // one profile
    w.skip(12);
    w.write(2, 16); // BD-J profile 2.0
    w.write(1, 8); // major
    w.write(0, 8); // minor
    w.write(0, 8); // micro
    w.skip(8);
    w.write(3, 8); // priority
    w.write(0, 2); // binding: primary
    w.write(0, 2); // visibility: visible
    w.skip(4);
    // Application names: one "eng" entry, 12 bytes of name data.
    w.write(12, 16);
    w.write_string("eng", 3);
    w.write(8, 8);
    w.write_string("Test App", 8);
    // Icon locator: an odd length needs no padding byte.
    w.write(5, 8);
    w.write_string("icon1", 5);
    w.write(0, 16); // icon flags
    // Base directory.
    w.write(5, 8);
    w.write_string(name, 5);
    // Classpath extension: an even length, here 0, is followed by a padding byte.
    w.write(0, 8);
    w.skip(8);
    // Initial class.
    let class_len = class.len();
    w.write(class_len as u32, 8);
    w.write_string(class, class_len);
    if class_len.is_multiple_of(2) {
        w.skip(8);
    }
    // No application parameters; the length 0 is even, so a padding byte follows.
    w.write(0, 8);
    w.skip(8);

    // Key interest: PLAY and STOP.
    w.write(1, 1);
    w.write(1, 1);
    w.write(0, 9);
    w.skip(21);

    // File access: "." is the whole disc.
    w.write(1, 16);
    w.write_string(".", 1);
    w.into_vec()
}

/// One clip with a video and an audio stream; the times are in 45 kHz units.
fn write_playitem(w: &mut BitWriter, clip_id: &str, in_time: u32, out_time: u32) {
    // The record after the length field: 12 + 8 + 8 + 4 + 16 + 24 = 72.
    w.write(72, 16); // playitem_len
    w.write_string(clip_id, 5);
    w.write_string("M2TS", 4);
    w.skip(11); // reserved
    w.write(0, 1); // is_multi_angle
    w.write(5, 4); // connection_condition
    w.write(0, 8); // stc_id
    w.write(in_time, 32);
    w.write(out_time, 32);
    w.write(0xA5, 8); // uo mask
    for _ in 1..8 {
        w.write(0, 8);
    }
    w.write(1, 1); // random_access_flag
    w.skip(7); // reserved
    w.write(0, 8); // still_mode: off
    w.skip(16); // still_time (reserved when still is off)
    // Stream table: one video and one audio entry.
    w.write(14 + 24, 16); // stn_len
    w.skip(16); // reserved
    w.write(1, 8); // num_video
    w.write(1, 8); // num_audio
    w.write(0, 8);
    w.write(0, 8);
    w.write(0, 8);
    w.write(0, 8);
    w.write(0, 8);
    w.write(0, 8);
    w.skip(32); // reserved
    for (pid, coding_type) in [(0x1011, 0x1b), (0x1100, 0x81)] {
        w.write(5, 8);
        w.write(1, 8);
        w.write(pid, 16);
        w.skip(16);
        w.write(5, 8);
        w.write(coding_type, 8);
        w.write(0x61, 8);
        w.write_string("eng", 3);
    }
}

fn write_mark(w: &mut BitWriter, mark_type: u8, pi_ref: u16, time: u32) {
    w.skip(8); // reserved
    w.write(u32::from(mark_type), 8);
    w.write(u32::from(pi_ref), 16);
    w.write(time, 32);
    w.write(0x1011, 16); // entry ES PID
    w.write(0, 32); // duration
}

/// Play items as `(clip, in, out)`, with a mark at each boundary between items and one at the end.
/// `marks` must be that number, or 0 for a single item without marks.
pub fn mpls_bytes(items: &[(&str, u32, u32)], marks: usize) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x4D50_4C53, 32); // "MPLS"
    w.write(0x3032_3030, 32); // version "0200"
    let list_field = w.len_bytes();
    w.write(0, 32); // list_pos (patched)
    let mark_field = w.len_bytes();
    w.write(0, 32); // mark_pos (patched)
    w.write(0, 32); // ext_pos: none
    w.skip(160); // reserved
    // App info.
    w.write(14, 32);
    w.skip(8); // reserved
    w.write(1, 8); // playback_type: movie-only
    w.skip(16); // reserved (no playback_count)
    for _ in 0..8 {
        w.write(0, 8); // UO mask
    }
    w.write(1, 1); // random_access_flag
    w.write(0, 1); // audio_mix_flag
    w.write(0, 1); // lossless_bypass_flag
    w.write(0, 1); // mvc_base_view_r_flag
    w.write(0, 1); // sdr_conversion_notification_flag
    w.skip(11); // reserved tail

    // The play items.
    let list_pos = w.len_bytes() as u32;
    let playlist_at = w.len_bytes();
    w.write(0, 32); // playlist_len (patched)
    w.skip(16); // reserved
    w.write(items.len() as u32, 16); // list_count
    w.write(0, 16); // sub_count: none
    for (clip, in_t, out_t) in items {
        write_playitem(&mut w, clip, *in_t, *out_t);
    }
    let playlist_len = (w.len_bytes() - playlist_at - 4) as u32;

    // The marks.
    let mark_pos = w.len_bytes() as u32;
    let marks_at = w.len_bytes();
    w.write(0, 32); // mark-table len (patched)
    w.write(marks as u32, 16);
    for (i, (clip, _, out_t)) in items.iter().enumerate() {
        let _ = clip;
        if i + 1 < items.len() {
            write_mark(&mut w, 0, i as u16, *out_t); // chapter at the seam
        }
    }
    if marks > 0 {
        let last_out = items.last().map(|(_, _, o)| *o).unwrap_or(0);
        write_mark(&mut w, 1, (items.len().saturating_sub(1)) as u16, last_out);
    }
    let marks_len = (w.len_bytes() - marks_at - 4) as u32;

    let mut bytes = w.into_vec();
    patch_u32(&mut bytes, list_field, list_pos);
    patch_u32(&mut bytes, mark_field, mark_pos);
    patch_u32(&mut bytes, playlist_at, playlist_len);
    patch_u32(&mut bytes, marks_at, marks_len);
    bytes
}

pub fn disc_playlists() -> BTreeMap<u32, MplsPlaylist> {
    [
        (
            800u32,
            mpls_bytes(
                &[
                    ("00800", 0, 45_000),
                    ("00801", 45_000, 495_000),
                ],
                2,
            ),
        ),
        (250, mpls_bytes(&[("00250", 0, 450_000)], 1)),
        (251, mpls_bytes(&[("00251", 0, 450_000)], 1)),
        (252, mpls_bytes(&[("00252", 0, 450_000)], 1)),
        (253, mpls_bytes(&[("00253", 0, 450_000)], 1)),
        (254, mpls_bytes(&[("00254", 0, 450_000)], 1)),
    ]
    .into_iter()
    .map(|(n, bytes)| (n, MplsPlaylist::parse(&bytes).expect("fixture MPLS parses")))
    .collect()
}

pub fn disc_bdjos() -> BTreeMap<String, BdjoFile> {
    let mut bdjos = BTreeMap::new();
    let entries = [
        ("00001", vec!["00800"]),
        ("00002", vec!["00250"]),
        ("00003", vec!["00251"]),
        ("00004", vec!["00252"]),
        ("00005", vec!["00253"]),
        ("00006", vec!["00254"]),
    ];
    for (name, playlists) in entries {
        let bytes = bdjo_bytes(name, &playlists, XLET, 42);
        bdjos.insert(name.to_string(), BdjoFile::parse(&bytes).expect("fixture BDJO parses"));
    }
    bdjos
}

pub fn disc_index() -> IndexFile {
    let bytes = index_bytes(
        "00001",
        "00001",
        &["00002", "00003", "00004", "00005", "00006"],
    );
    IndexFile::parse(&bytes).expect("fixture index parses")
}

/// Title 1 is an HDMV title, title 2 is BD-J.
pub fn mixed_index_bytes() -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x494E_4458, 32); // "INDX"
    w.write(0x3032_3030, 32); // version "0200"
    w.write(78, 32); // index table starts after the app-info record
    w.write(0, 32); // no extension data
    w.skip(24 * 8); // padding up to byte 40
    w.write(34, 32);
    w.skip(1);
    w.write(0, 1);
    w.write(1, 1);
    w.skip(1);
    w.write(1, 4);
    w.write(6, 4);
    w.write(2, 4);
    for i in 0..32u32 {
        w.write(0xA0 + i, 8);
    }
    w.align();
    let index_at = w.len_bytes();
    w.write(0, 32); // index_len (patched)
    write_bdj_ref(&mut w, "00001"); // first play
    write_bdj_ref(&mut w, "00001"); // top menu
    w.write(2, 16); // two titles
    // Title 1: HDMV movie, MovieObject 1.
    w.write(1, 2); // object type: HDMV
    w.write(0, 2); // access: permitted
    w.skip(28);
    w.write(0, 2); // playback type: movie
    w.skip(14);
    w.write(1, 16); // object id
    w.skip(32);
    // Title 2: BD-J "00002".
    w.write(2, 2);
    w.write(0, 2);
    w.skip(28);
    write_bdj_payload(&mut w, "00002");
    let mut bytes = w.into_vec();
    let index_len = (bytes.len() - index_at - 4) as u32;
    patch_u32(&mut bytes, index_at, index_len);
    bytes
}

pub fn disc_structure() -> DiscStructure {
    DiscStructure::from_parts(&disc_index(), &disc_bdjos(), &disc_playlists())
        .expect("fixture structure assembles")
}

pub fn disc_player() -> ClockPlayer {
    ClockPlayer::open(disc_structure(), &disc_index())
}
