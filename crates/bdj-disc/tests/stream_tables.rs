//! Stream tables, extension blocks, EP maps and the lookups built on them.

use bdj_disc::bits::BitWriter;
use bdj_disc::clpi::{ClpiClip, EpEntry, EpMap};
use bdj_disc::mpls::MplsPlaylist;

fn patch(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_be_bytes());
}

fn entry(w: &mut BitWriter, location: &[u8], attributes: &[u8]) {
    for block in [location, attributes] {
        w.write(block.len() as u32, 8);
        for byte in block {
            w.write(u32::from(*byte), 8);
        }
    }
}

fn stn(counts: [u8; 8], entries: impl FnOnce(&mut BitWriter)) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.skip(16);
    for count in counts {
        w.write(u32::from(count), 8);
    }
    w.skip(32);
    entries(&mut w);
    let body = w.into_vec();
    let mut out = (body.len() as u16).to_be_bytes().to_vec();
    out.extend(body);
    out
}

/// A one-item playlist around `stn`, with optional extension blocks.
fn playlist(stn: &[u8], extensions: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write_string("MPLS0300", 8);
    w.skip(32 * 8);
    w.write(14, 32);
    w.skip(14 * 8);
    let list_at = w.len_bytes();
    w.write((2 + 2 + 2 + 2 + 32 + stn.len()) as u32, 32);
    w.skip(16);
    w.write(1, 16);
    w.write(0, 16);
    w.write((32 + stn.len()) as u32, 16);
    w.write_string("00001M2TS", 9);
    w.skip(12);
    w.write(1, 4);
    w.write(0, 8);
    w.write(90_000, 32);
    w.write(180_000, 32);
    w.skip(12 * 8);
    for byte in stn {
        w.write(u32::from(*byte), 8);
    }
    let ext_at = w.len_bytes();
    let mut bytes = w.into_vec();
    patch(&mut bytes, 8, list_at as u32);
    if !extensions.is_empty() {
        patch(&mut bytes, 16, ext_at as u32);
        bytes.extend(extension_data(extensions));
    }
    bytes
}

fn extension_data(blocks: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut table = Vec::new();
    let mut data: Vec<u8> = Vec::new();
    let data_at = 12 + 12 * blocks.len();
    for (id1, id2, body) in blocks {
        table.extend(id1.to_be_bytes());
        table.extend(id2.to_be_bytes());
        table.extend(((data_at + data.len()) as u32).to_be_bytes());
        table.extend((body.len() as u32).to_be_bytes());
        data.extend(body);
    }
    let mut out = ((8 + table.len() + data.len()) as u32)
        .to_be_bytes()
        .to_vec();
    out.extend((data_at as u32).to_be_bytes());
    out.extend([0, 0, 0, blocks.len() as u8]);
    out.extend(table);
    out.extend(data);
    out
}

#[test]
fn every_stream_kind_is_read_from_the_stn_table() {
    let table = stn([1, 1, 1, 1, 1, 1, 1, 1], |w| {
        entry(w, &[1, 0x10, 0x11, 0, 0], &[0x24, 0x81, 0x12, 0x40, 0]);
        entry(w, &[1, 0x11, 0x00, 0, 0], &[0x83, 0x61, b'e', b'n', b'g']);
        entry(w, &[1, 0x12, 0x00, 0, 0], &[0x90, b'f', b'r', b'a', 0]);
        entry(w, &[2, 1, 0, 0x18, 0x00], &[0x92, 1, b'd', b'e', b'u']);
        entry(w, &[2, 0, 3, 0x14, 0x00], &[0x91, b'e', b'n', b'g', 0]);
        entry(w, &[3, 2, 0x1a, 0x00, 0], &[0xa1, 0x31, b'e', b'n', b'g']);
        w.write(0x0100_0100, 32);
        entry(w, &[3, 2, 0x1b, 0x00, 0], &[0x1b, 0x61, 0, 0, 0]);
        w.write(0x0100_0100, 32);
        w.write(0x0000, 16);
        entry(w, &[4, 5, 0x10, 0x15, 0], &[0x24, 0x61, 0x22, 0, 0]);
    });
    let list = MplsPlaylist::parse(&playlist(&table, &[])).unwrap();
    let s = &list.play_items[0].streams;
    assert_eq!(s.total(), 8);

    let hevc = &s.video[0];
    assert_eq!((hevc.stream_type, hevc.pid), (1, 0x1011));
    let a = &hevc.attributes;
    assert_eq!((a.coding_type, a.format, a.rate), (0x24, 8, 1));
    assert_eq!((a.dynamic_range, a.color_space), (1, 2));
    assert!(!a.cr_flag && a.hdr10_plus);

    assert_eq!(s.audio[0].attributes.lang, "eng");
    assert_eq!(s.pg[0].attributes.lang, "fra");
    let text = &s.pip_pg[0];
    assert_eq!(
        (
            text.attributes.char_code,
            text.sub_path_id,
            text.sub_clip_id
        ),
        (1, Some(1), Some(0))
    );
    assert_eq!(
        (s.ig[0].pid, s.ig[0].sub_path_id, s.ig[0].sub_clip_id),
        (0x1400, Some(0), Some(3))
    );
    assert_eq!(
        (s.secondary_audio[0].pid, s.secondary_audio[0].sub_path_id),
        (0x1a00, Some(2))
    );
    assert_eq!(s.secondary_audio[0].audio_refs, [1]);
    assert_eq!(
        (
            s.secondary_video[0].pid,
            s.secondary_video[0].audio_refs.as_slice()
        ),
        (0x1b00, &[1u8][..])
    );
    assert!(s.secondary_video[0].pip_pg_refs.is_empty());
    let dv = &s.dolby_vision[0];
    assert_eq!(
        (dv.pid, dv.attributes.dynamic_range, dv.sub_path_id),
        (0x1015, 2, Some(5))
    );
}

#[test]
fn stream_entries_past_the_stn_block_are_rejected() {
    let table = stn([2, 0, 0, 0, 0, 0, 0, 0], |w| {
        entry(w, &[1, 0x10, 0x11, 0, 0], &[0x1b, 0x61, 0, 0, 0]);
    });
    assert!(MplsPlaylist::parse(&playlist(&table, &[])).is_err());
}

fn sub_path_extension() -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(1, 32);
    w.write(1, 16);
    w.write(5 + 2 + 28 + 1, 32);
    w.skip(8);
    w.write(8, 8);
    w.skip(24);
    w.write(1, 8);
    w.write(28, 16);
    w.write_string("00002M2TS", 9);
    w.skip(27);
    w.write(5, 4);
    w.skip(1);
    w.write(0, 8);
    w.write(90_000, 32);
    w.write(180_000, 32);
    w.skip(48);
    w.into_vec()
}

fn pip_extension() -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(64, 32);
    w.write(1, 16);
    w.write(0, 16);
    w.write(1, 8);
    w.skip(8);
    w.write(1, 4);
    w.write(1, 1);
    w.write(0, 1);
    w.skip(10);
    w.skip(8);
    w.write(40, 8);
    w.skip(16);
    let data_at = w.len_bytes() as u32 + 4;
    w.write(data_at, 32);
    w.write(1, 16);
    w.write(90_000, 32);
    w.write(100, 12);
    w.write(200, 12);
    w.write(3, 4);
    w.skip(4);
    w.into_vec()
}

fn hdr_extension() -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(32, 32);
    w.write(1, 8);
    w.skip(24);
    w.write(1, 4);
    w.skip(28);
    for value in [
        13250, 34500, 7500, 3000, 34000, 16000, 15635, 16450, 1000, 50, 900, 400,
    ] {
        w.write(value, 16);
    }
    w.into_vec()
}

#[test]
fn playlist_extensions_are_read() {
    let blocks = [
        (2, 2, sub_path_extension()),
        (1, 1, pip_extension()),
        (3, 5, hdr_extension()),
        (9, 9, vec![1]),
    ];
    let list = MplsPlaylist::parse(&playlist(&stn([0; 8], |_| {}), &blocks)).unwrap();

    assert_eq!(list.extension.sub_paths.len(), 1);
    assert_eq!(list.extension.sub_paths[0].kind, 8);
    assert_eq!(
        list.extension.sub_paths[0].sub_play_items[0].clip_id,
        "00002"
    );

    let pip = &list.extension.pip_metadata[0];
    assert_eq!((pip.timeline_type, pip.luma_key), (1, Some(40)));
    let at = pip.positions[0];
    assert_eq!((at.time, at.x, at.y, at.scale), (90_000, 100, 200, 3));

    let hdr = &list.extension.hdr_metadata[0];
    assert_eq!(
        hdr.display_primaries,
        [(13250, 34500), (7500, 3000), (34000, 16000)]
    );
    assert_eq!((hdr.max_cll, hdr.max_fall), (900, 400));
}

#[test]
fn a_damaged_extension_does_not_lose_the_playlist() {
    for body in [vec![], vec![0xFF; 5], sub_path_extension()[..20].to_vec()] {
        let list = MplsPlaylist::parse(&playlist(&stn([0; 8], |_| {}), &[(2, 2, body)])).unwrap();
        assert!(list.extension.sub_paths.is_empty());
    }
}

/// STC sequences as `(first packet, start, end)`; EP entries as
/// `(packet, coarse pts, fine pts, angle change)`, one coarse entry each.
fn clip(
    stcs: &[(u32, u32, u32)],
    entries: &[(u32, u32, u32, bool)],
    extensions: &[(u16, u16, Vec<u8>)],
) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write_string("HDMV0200", 8);
    w.skip(32 * 8);
    w.write(144, 32);
    w.skip(16);
    w.write(0x0101, 16);
    w.skip(32);
    w.write(6_000_000, 32);
    w.write(10_000, 32);
    w.skip(128 * 8);
    w.write(0, 16);

    let sequence_at = w.len_bytes();
    w.skip(40);
    w.write(1, 8);
    w.write(0, 32);
    w.write(stcs.len() as u32, 8);
    w.write(0, 8);
    for (packet, start, end) in stcs {
        w.write(0x1001, 16);
        w.write(*packet, 32);
        w.write(*start, 32);
        w.write(*end, 32);
    }

    let program_at = w.len_bytes();
    w.skip(40);
    w.write(1, 8);
    w.write(0, 32);
    w.write(0x0100, 16);
    w.write(1, 8);
    w.write(0, 8);
    w.write(0x1011, 16);
    let attributes = [0x24, 0x81, 0x30, 0x12, 0x80];
    w.write(attributes.len() as u32 + 16, 8);
    for byte in attributes {
        w.write(byte, 8);
    }
    w.skip(16 * 8);

    let cpi_at = w.len_bytes();
    for byte in cpi(entries) {
        w.write(u32::from(byte), 8);
    }
    let ext_at = w.len_bytes();
    let mut bytes = w.into_vec();
    patch(&mut bytes, 8, sequence_at as u32);
    patch(&mut bytes, 12, program_at as u32);
    patch(&mut bytes, 16, cpi_at as u32);
    if !extensions.is_empty() {
        patch(&mut bytes, 24, ext_at as u32);
        bytes.extend(extension_data(extensions));
    }
    bytes
}

fn cpi(entries: &[(u32, u32, u32, bool)]) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(1, 32);
    w.skip(12);
    w.write(1, 4);
    w.skip(8);
    w.write(1, 8);
    w.write(0x1011, 16);
    w.skip(10);
    w.write(1, 4);
    w.write(entries.len() as u32, 16);
    w.write(entries.len() as u32, 18);
    w.write(14, 32);
    w.write(4 + 8 * entries.len() as u32, 32);
    for (i, (packet, coarse, _, _)) in entries.iter().enumerate() {
        w.write(i as u32, 18);
        w.write(*coarse, 14);
        w.write(*packet, 32);
    }
    for (packet, _, fine, angle) in entries {
        w.write(u32::from(*angle), 1);
        w.write(1, 3);
        w.write(*fine, 11);
        w.write(packet & 0x1FFFF, 17);
    }
    w.into_vec()
}

const SECOND: u32 = 45_000;

/// Two STC sequences whose clocks overlap: 0-4 s at packet 0, 1-3 s at 5000.
fn two_clock_clip() -> ClpiClip {
    let at = |packet, ticks: u32, angle| (packet, (ticks >> 18) & !1, (ticks >> 8) & 0x7FF, angle);
    let entries = [
        at(4, 0, false),
        at(1000, SECOND, true),
        at(2000, 2 * SECOND, false),
        at(3000, 3 * SECOND, true),
        at(5004, SECOND, false),
        at(6000, 2 * SECOND, false),
    ];
    ClpiClip::parse(&clip(
        &[(0, 0, 4 * SECOND), (5000, SECOND, 3 * SECOND)],
        &entries,
        &[],
    ))
    .unwrap()
}

#[test]
fn program_info_and_ep_map_are_read() {
    let clip = two_clock_clip();
    let stream = &clip.programs[0].streams[0];
    assert_eq!((stream.pid, stream.attributes.aspect), (0x1011, 3));
    let a = &stream.attributes;
    assert_eq!((a.dynamic_range, a.color_space, a.hdr10_plus), (1, 2, true));
    let map: &EpMap = &clip.ep_maps[0];
    assert_eq!((map.pid, map.entries.len()), (0x1011, 6));
    assert_eq!(
        map.entries[1],
        EpEntry {
            packet: 1000,
            time: SECOND & !0xFF,
            angle_change: true
        }
    );
}

#[test]
fn times_resolve_inside_their_own_stc_sequence() {
    let clip = two_clock_clip();
    // (stc id, time, packet at or before, packet after)
    for (stc, time, before, after) in [
        (0, 0, 4, 1000),
        (0, SECOND, 1000, 2000),
        (0, 2 * SECOND - 300, 1000, 2000),
        (0, 3 * SECOND + 1, 3000, 5000),
        (1, SECOND, 5004, 6000),
        (1, 2 * SECOND + 1, 6000, 10_000),
        (1, 0, 5000, 5004),
    ] {
        assert_eq!(
            clip.packet_at_or_before(time, stc),
            before,
            "before {time} in {stc}"
        );
        assert_eq!(clip.packet_after(time, stc), after, "after {time} in {stc}");
    }
}

#[test]
fn packets_resolve_to_access_points() {
    let clip = two_clock_clip();
    for (packet, expected) in [
        (0, None),
        (4, Some(4)),
        (999, Some(4)),
        (1000, Some(1000)),
        (9_999, Some(6000)),
    ] {
        assert_eq!(
            clip.access_point(packet).map(|e| e.packet),
            expected,
            "{packet}"
        );
    }
    for (packet, expected) in [
        (0, Some(1000)),
        (1000, Some(1000)),
        (1001, Some(3000)),
        (3001, None),
    ] {
        assert_eq!(
            clip.next_angle_change(packet).map(|e| e.packet),
            expected,
            "{packet}"
        );
    }
}

#[test]
fn a_clip_without_an_ep_map_spans_the_whole_file() {
    let clip = ClpiClip::parse(&clip(&[(0, 0, SECOND)], &[], &[])).unwrap();
    assert_eq!(
        (clip.packet_at_or_before(10, 0), clip.packet_after(10, 0)),
        (0, 10_000)
    );
}

#[test]
fn stereoscopic_extension_blocks_are_read() {
    let mut extents = 12u32.to_be_bytes().to_vec();
    for value in [2u32, 0, 640] {
        extents.extend(value.to_be_bytes());
    }
    let blocks = [(2, 4, extents), (2, 6, cpi(&[(7, 0, 0, false)]))];
    let clip = ClpiClip::parse(&clip(&[(0, 0, SECOND)], &[], &blocks)).unwrap();
    assert_eq!(clip.extent_starts, [0, 640]);
    assert_eq!(clip.dependent_ep_maps[0].entries[0].packet, 7);
}
