//! Parses hand-built `.mpls` and `.clpi` files and checks every field.

use bdj_disc::bits::BitWriter;
use bdj_disc::clpi::ClpiClip;
use bdj_disc::mpls::MplsPlaylist;

/// Encoded size of one [`write_stn`] entry: two length-prefixed blocks.
const STN_ENTRY: u32 = 12;

fn write_stn(w: &mut BitWriter, counts: [u8; 8]) {
    let entries: u32 = counts.iter().map(|&c| u32::from(c)).sum();
    w.write(14 + entries * STN_ENTRY, 16);
    w.skip(16);
    for c in counts {
        w.write(u32::from(c), 8);
    }
    w.skip(32);
    for _ in 0..entries {
        w.write(5, 8);
        w.write(1, 8); // in the play item's own clip
        w.write(0x1011, 16);
        w.skip(16);
        w.write(5, 8);
        w.write(0x1b, 8);
        w.write(0x61, 8);
        w.skip(24);
    }
}

/// A play item with one angle and no still.
fn write_playitem(w: &mut BitWriter, clip_id: &str, in_time: u32, out_time: u32, counts: [u8; 8]) {
    // IDs and flags 12, times 8, UO mask 8, flags and still 4, stream table 16.
    let entries: u32 = counts.iter().map(|&c| u32::from(c)).sum();
    w.write(48 + entries * STN_ENTRY, 16); // playitem_len
    w.write_string(clip_id, 5);
    w.write_string("M2TS", 4);
    w.skip(11);
    w.write(0, 1); // is_multi_angle
    w.write(5, 4); // connection_condition: seamless
    w.write(0, 8); // stc_id
    w.write(in_time, 32);
    w.write(out_time, 32);
    for i in 0..8u32 {
        w.write(if i == 0 { 0b1010_0101 } else { 0 }, 8); // uo mask
    }
    w.write(1, 1); // random_access_flag
    w.skip(7);
    w.write(0, 8); // still_mode: off
    w.skip(16); // still_time
    write_stn(w, counts);
}

/// A sub-path with one sub-play item.
fn write_subpath(w: &mut BitWriter, clip_id: &str, sync_pi: u16, sync_pts: u32) {
    // IDs 9, flags 4, STC id and times 9, sync 6.
    let spi_len: u32 = 28;
    // Header 5, length field of the sub-play item 2.
    let sp_len = 5 + 2 + spi_len;
    w.write(sp_len, 32); // subpath_len
    w.skip(8);
    w.write(1, 8); // kind
    w.skip(15);
    w.write(0, 1); // is_repeat
    w.skip(8);
    w.write(1, 8); // sub_playitem_count
    w.write(spi_len, 16);
    w.write_string(clip_id, 5);
    w.write_string("M2TS", 4);
    w.skip(27);
    w.write(5, 4); // connection_condition
    w.write(0, 1); // is_multi_clip
    w.write(0, 8); // stc_id
    w.write(0, 32); // in_time
    w.write(1000, 32); // out_time
    w.write(u32::from(sync_pi), 16);
    w.write(sync_pts, 32);
}

fn write_mark(w: &mut BitWriter, mark_type: u8, pi_ref: u16, time: u32, pid: u16, dur: u32) {
    w.skip(8);
    w.write(u32::from(mark_type), 8);
    w.write(u32::from(pi_ref), 16);
    w.write(time, 32);
    w.write(u32::from(pid), 16);
    w.write(dur, 32);
}

fn mpls_fixture() -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x4D50_4C53, 32); // "MPLS"
    w.write(0x3032_3030, 32); // version "0200"
    let list_field = w.len_bytes();
    w.write(0, 32); // list_pos (patched)
    let mark_field = w.len_bytes();
    w.write(0, 32); // mark_pos (patched)
    w.write(0, 32); // ext_pos: none
    w.skip(160);
    debug_assert_eq!(w.len_bytes(), 40);
    // App info.
    w.write(14, 32);
    w.skip(8);
    w.write(1, 8); // playback_type: sequential
    w.skip(16); // no playback_count for this type
    w.write(0b1111_0000, 8);
    w.write(0b0000_1100, 8);
    w.write(0, 8);
    w.write(0, 8);
    w.write(0, 8);
    w.write(0, 8);
    w.write(0, 8);
    w.write(0, 8); // 64-bit UO mask
    w.write(1, 1); // random_access_flag
    w.write(0, 1); // audio_mix_flag
    w.write(0, 1); // lossless_bypass_flag
    w.write(0, 1); // mvc_base_view_r_flag
    w.write(0, 1); // sdr_conversion_notification_flag
    w.skip(11);

    let list_pos = w.len_bytes() as u32;
    let playlist_at = w.len_bytes();
    w.write(0, 32); // playlist_len (patched)
    w.skip(16); // reserved
    w.write(2, 16); // list_count
    w.write(1, 16); // sub_count
    write_playitem(&mut w, "00800", 0, 45_000, [1, 2, 1, 0, 0, 0, 0, 0]);
    write_playitem(&mut w, "00801", 45_000, 495_000, [1, 1, 0, 0, 0, 0, 0, 0]);
    write_subpath(&mut w, "00802", 0, 90_090);
    let playlist_len = (w.len_bytes() - playlist_at - 4) as u32;

    let mark_pos = w.len_bytes() as u32;
    let marks_at = w.len_bytes();
    w.write(0, 32); // mark-table len (patched)
    w.write(2, 16); // mark_count
    write_mark(&mut w, 0, 0, 45_000, 0x1011, 0);
    write_mark(&mut w, 1, 1, 495_000, 0x1011, 45_000);

    let mut bytes = w.into_vec();
    let marks_len = (bytes.len() - marks_at - 4) as u32;
    patch_u32(&mut bytes, list_field, list_pos);
    patch_u32(&mut bytes, mark_field, mark_pos);
    patch_u32(&mut bytes, playlist_at, playlist_len);
    patch_u32(&mut bytes, marks_at, marks_len);
    bytes
}

fn patch_u32(bytes: &mut [u8], at: usize, v: u32) {
    bytes[at..at + 4].copy_from_slice(&v.to_be_bytes());
}

/// One ATC sequence with two STC sequences, one for each play item.
fn clpi_fixture() -> Vec<u8> {
    let mut w = BitWriter::new();
    w.write(0x4844_4D56, 32); // "HDMV"
    w.write(0x3032_3030, 32); // version "0200"
    let seq_field = w.len_bytes();
    w.write(0, 32); // sequence_info_start_addr (patched)
    w.write(0, 32); // program_info: none
    w.write(0, 32); // cpi: none
    w.write(0, 32); // clip_mark: none
    w.write(0, 32); // ext_data: none
    w.skip((40 - w.len_bytes()) * 8);

    // Clip info: 16 bytes of fields and 128 reserved.
    w.write(144, 32);
    w.skip(16);
    w.write(1, 8); // clip_stream_type: main TS
    w.write(1, 8); // application_type: movie
    w.skip(31);
    w.write(0, 1); // is_atc_delta
    w.write(27_000_000, 32); // ts_recording_rate
    w.write(123_456, 32); // num_source_packets
    w.skip(128 * 8);
    w.write(0, 16); // ts-type block: none

    let seq_addr = w.len_bytes() as u32;
    w.write(0, 32); // length, which the parser does not read
    w.skip(8);
    w.write(1, 8); // num_atc_seq
    w.write(0, 32); // spn_atc_start
    w.write(2, 8); // num_stc_seq
    w.write(0, 8); // offset_stc_id
    // The first play item's span.
    w.write(0x1011, 16); // pcr_pid
    w.write(0, 32); // spn_stc_start
    w.write(0, 32); // presentation_start_time
    w.write(45_000, 32); // presentation_end_time
    // The second play item's span.
    w.write(0x1011, 16);
    w.write(1000, 32); // spn_stc_start
    w.write(45_000, 32); // presentation_start_time
    w.write(495_000, 32); // presentation_end_time

    let mut bytes = w.into_vec();
    patch_u32(&mut bytes, seq_field, seq_addr);
    bytes
}

#[test]
fn mpls_geometry_field_for_field() {
    let pl = MplsPlaylist::parse(&mpls_fixture()).expect("fixture parses");
    assert_eq!(pl.version, 0x3032_3030);
    assert_ne!(pl.list_pos, 0);
    assert_ne!(pl.mark_pos, 0);
    assert_eq!(pl.ext_pos, 0);
    assert_eq!(pl.app_info.playback_type, 1);
    assert_eq!(pl.app_info.playback_count, 0, "type 1 carries no count");
    assert!(pl.app_info.random_access_flag);
    assert!(!pl.app_info.audio_mix_flag);
    assert_eq!(&pl.app_info.uo_mask[..2], &[0xF0, 0x0C]);
    assert_eq!(pl.clip_count(), 2);
    let pi0 = &pl.play_items[0];
    assert_eq!(pi0.clip_id, "00800");
    assert_eq!(pi0.codec_id, "M2TS");
    assert_eq!(pi0.stc_id, 0);
    assert!(!pi0.is_multi_angle);
    assert_eq!(pi0.angle_count, 1);
    assert_eq!(pi0.connection_condition, 5);
    assert_eq!((pi0.in_time, pi0.out_time), (0, 45_000));
    assert_eq!(pi0.uo_mask[0], 0xA5);
    assert!(pi0.random_access_flag);
    assert_eq!(pi0.still_mode, 0);
    assert_eq!(pi0.still_time, 0);
    assert_eq!((pi0.streams.video.len(), pi0.streams.audio.len(), pi0.streams.pg.len()), (1, 2, 1));
    assert_eq!(pi0.streams.total(), 4);
    let pi1 = &pl.play_items[1];
    assert_eq!(pi1.clip_id, "00801");
    assert_eq!((pi1.in_time, pi1.out_time), (45_000, 495_000));
    assert_eq!(pl.sub_paths.len(), 1);
    let sp = &pl.sub_paths[0];
    assert_eq!(sp.kind, 1);
    assert!(!sp.is_repeat);
    assert_eq!(sp.sub_play_items.len(), 1);
    let spi = &sp.sub_play_items[0];
    assert_eq!(spi.clip_id, "00802");
    assert_eq!(spi.connection_condition, 5);
    assert_eq!((spi.in_time, spi.out_time), (0, 1000));
    assert_eq!(spi.sync_play_item_id, 0);
    assert_eq!(spi.sync_pts, 90_090);
    assert_eq!(spi.clip_count, 1);
    assert_eq!(pl.mark_count(), 2);
    assert_eq!(pl.marks[0].mark_type, 0);
    assert_eq!(pl.marks[0].play_item_ref, 0);
    assert_eq!(pl.marks[0].time, 45_000);
    assert_eq!(pl.marks[0].entry_es_pid, 0x1011);
    assert_eq!(pl.marks[1].mark_type, 1);
    assert_eq!(pl.marks[1].play_item_ref, 1);
    assert_eq!(pl.marks[1].time, 495_000);
    assert_eq!(pl.marks[1].duration, 45_000);
    assert_eq!(pl.duration(), 45_000 + 450_000);
}

#[test]
fn mpls_name_resolution() {
    assert_eq!(MplsPlaylist::file_name(800), "00800");
    assert_eq!(MplsPlaylist::file_name(250), "00250");
    assert_eq!(MplsPlaylist::parse_name("00800"), Some(800));
    assert_eq!(MplsPlaylist::parse_name("00254"), Some(254));
    assert_eq!(MplsPlaylist::parse_name("0080"), None, "not 5 digits");
    assert_eq!(MplsPlaylist::parse_name("00A00"), None, "not decimal");
    assert_eq!(MplsPlaylist::parse_name(""), None);
}

#[test]
fn mpls_no_marks_when_mark_pos_zero() {
    let mut bytes = mpls_fixture();
    let mark_field = 12; // offset of mark_pos in the header
    patch_u32(&mut bytes, mark_field, 0);
    let pl = MplsPlaylist::parse(&bytes).expect("parses without marks");
    assert_eq!(pl.mark_count(), 0);
}

#[test]
fn mpls_bad_signature_and_truncation_are_clean_failures() {
    let good = mpls_fixture();
    let mut bad_sig = good.clone();
    bad_sig[0] = b'X';
    assert!(MplsPlaylist::parse(&bad_sig).is_err());
    for cut in [0usize, 1, 44, 60, good.len() / 2, good.len() - 1] {
        let truncated = &good[..cut];
        let _ = MplsPlaylist::parse(truncated);
    }
    assert!(MplsPlaylist::parse(&good[..good.len() - 1]).is_err());
}

#[test]
fn clpi_geometry_field_for_field() {
    let cl = ClpiClip::parse(&clpi_fixture()).expect("fixture parses");
    assert_eq!(cl.version, 0x3032_3030);
    assert_ne!(cl.sequence_info_start_addr, 0);
    assert_eq!(cl.clip_info.clip_stream_type, 1);
    assert_eq!(cl.clip_info.application_type, 1);
    assert!(!cl.clip_info.is_atc_delta);
    assert_eq!(cl.clip_info.atc_delta_count, 0);
    assert_eq!(cl.clip_info.ts_recording_rate, 27_000_000);
    assert_eq!(cl.clip_info.num_source_packets, 123_456);
    assert_eq!(cl.sequences.len(), 1);
    let atc = &cl.sequences[0];
    assert_eq!(atc.spn_atc_start, 0);
    assert_eq!(atc.num_stc_seq, 2);
    assert_eq!(atc.offset_stc_id, 0);
    assert_eq!(atc.stc_sequences.len(), 2);
    assert_eq!(atc.stc_sequences[0].pcr_pid, 0x1011);
    assert_eq!(atc.stc_sequences[0].presentation_start_time, 0);
    assert_eq!(atc.stc_sequences[0].presentation_end_time, 45_000);
    assert_eq!(atc.stc_sequences[1].spn_stc_start, 1000);
    assert_eq!(atc.stc_sequences[1].presentation_end_time, 495_000);
    assert_eq!(cl.presentation_span(), 495_000);
    assert_eq!(ClpiClip::file_name("00800"), "00800.clpi");
}

#[test]
fn clpi_bad_signature_and_truncation_are_clean_failures() {
    let good = clpi_fixture();
    let mut bad_sig = good.clone();
    bad_sig[0] = b'X';
    assert!(ClpiClip::parse(&bad_sig).is_err());
    for cut in [0usize, 1, 8, 40, 44, good.len() / 2] {
        let _ = ClpiClip::parse(&good[..cut]);
    }
    assert!(ClpiClip::parse(&good[..good.len() - 1]).is_err());
}

#[test]
fn clpi_real_signature_hdmv_parses_and_clpi_faults() {
    let good = clpi_fixture();
    assert_eq!(&good[..4], b"HDMV");
    assert!(ClpiClip::parse(&good).is_ok());

    // Built without the fixture, so that a mistake in the fixture cannot hide one in the parser.
    let mut w = BitWriter::new();
    w.write(0x4844_4D56, 32); // "HDMV"
    w.write(0x3031_3030, 32); // version "0100"
    let seq_field = w.len_bytes();
    w.write(0, 32); // sequence_info_start_addr (patched below)
    w.write(0, 32); // program_info: none
    w.write(0, 32); // cpi: none
    w.write(0, 32); // clip_mark: none
    w.write(0, 32); // ext_data: none
    w.skip((40 - w.len_bytes()) * 8); // clip info starts at byte 40
    w.write(144, 32); // 16 bytes of fields and 128 reserved
    w.skip(16);
    w.write(1, 8); // clip_stream_type: main TS
    w.write(1, 8); // application_type: movie
    w.skip(31);
    w.write(0, 1); // is_atc_delta
    w.write(27_000_000, 32); // ts_recording_rate
    w.write(0, 32); // num_source_packets
    w.skip(128 * 8);
    w.write(0, 16); // ts-type block: none
    let seq_addr = w.len_bytes() as u32;
    w.write(0, 32); // length, which the parser does not read
    w.skip(8);
    w.write(0, 8); // num_atc_seq
    let mut real = w.into_vec();
    patch_u32(&mut real, seq_field, seq_addr);

    let cl = ClpiClip::parse(&real).expect("real-signature CLPI parses");
    assert_eq!(cl.version, 0x3031_3030);
    assert!(cl.sequences.is_empty());

    let mut wrong = real;
    wrong[..4].copy_from_slice(b"CLPI");
    assert!(ClpiClip::parse(&wrong).is_err());
    let mut wrong2 = good;
    wrong2[..4].copy_from_slice(b"CLPI");
    assert!(ClpiClip::parse(&wrong2).is_err());
}

