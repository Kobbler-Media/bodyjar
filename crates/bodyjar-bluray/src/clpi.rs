//! `CLPI_CL`, the clip description of `clpi_data.h`.

use std::ffi::{c_char, c_int, c_uint, CStr};
use std::ptr::null_mut;

use bdj_disc::{AtcSequence, ClipProgram, ClipStream, ClpiClip, EpMap};

use crate::handle::{guard, with_player, Bluray};
use crate::memory::{char_array, Arena, Tree};

const TYPE_INDICATOR: u32 = u32::from_be_bytes(*b"HDMV");

#[repr(C)]
pub struct StcSeq {
    pub pcr_pid: u16,
    pub spn_stc_start: u32,
    pub presentation_start_time: u32,
    pub presentation_end_time: u32,
}

#[repr(C)]
pub struct AtcSeq {
    pub spn_atc_start: u32,
    pub num_stc_seq: u8,
    pub offset_stc_id: u8,
    pub stc_seq: *mut StcSeq,
}

#[repr(C)]
pub struct SeqInfo {
    pub num_atc_seq: u8,
    pub atc_seq: *mut AtcSeq,
}

#[repr(C)]
pub struct TsType {
    pub validity: u8,
    pub format_id: [c_char; 5],
}

#[repr(C)]
pub struct AtcDelta {
    pub delta: u32,
    pub file_id: [c_char; 6],
    pub file_code: [c_char; 5],
}

#[repr(C)]
pub struct Font {
    pub file_id: [c_char; 6],
}

#[repr(C)]
pub struct FontInfo {
    pub font_count: u8,
    pub font: *mut Font,
}

#[repr(C)]
pub struct ClipInfo {
    pub clip_stream_type: u8,
    pub application_type: u8,
    pub is_atc_delta: u8,
    pub ts_recording_rate: u32,
    pub num_source_packets: u32,
    pub ts_type_info: TsType,
    pub atc_delta_count: u8,
    pub atc_delta: *mut AtcDelta,
    pub font_info: FontInfo,
}

#[repr(C)]
pub struct ProgStream {
    pub pid: u16,
    pub coding_type: u8,
    pub format: u8,
    pub rate: u8,
    pub aspect: u8,
    pub oc_flag: u8,
    pub char_code: u8,
    pub lang: [c_char; 4],
    pub cr_flag: u8,
    pub dynamic_range_type: u8,
    pub color_space: u8,
    pub hdr_plus_flag: u8,
    pub isrc: [u8; 12],
}

#[repr(C)]
pub struct Prog {
    pub spn_program_sequence_start: u32,
    pub program_map_pid: u16,
    pub num_streams: u8,
    pub num_groups: u8,
    pub streams: *mut ProgStream,
}

#[repr(C)]
pub struct ProgInfo {
    pub num_prog: u8,
    pub progs: *mut Prog,
}

#[repr(C)]
pub struct EpCoarse {
    pub ref_ep_fine_id: c_int,
    pub pts_ep: c_int,
    pub spn_ep: u32,
}

#[repr(C)]
pub struct EpFine {
    pub is_angle_change_point: u8,
    pub i_end_position_offset: u8,
    pub pts_ep: c_int,
    pub spn_ep: c_int,
}

#[repr(C)]
pub struct EpMapEntry {
    pub pid: u16,
    pub ep_stream_type: u8,
    pub num_ep_coarse: c_int,
    pub num_ep_fine: c_int,
    pub ep_map_stream_start_addr: u32,
    pub coarse: *mut EpCoarse,
    pub fine: *mut EpFine,
}

#[repr(C)]
pub struct Cpi {
    pub kind: u8,
    pub num_stream_pid: u8,
    pub entry: *mut EpMapEntry,
}

#[repr(C)]
pub struct ExtentStart {
    pub num_point: u32,
    pub point: *mut u32,
}

#[repr(C)]
pub struct Clip {
    pub type_indicator: u32,
    pub type_indicator2: u32,
    pub sequence_info_start_addr: u32,
    pub program_info_start_addr: u32,
    pub cpi_start_addr: u32,
    pub clip_mark_start_addr: u32,
    pub ext_data_start_addr: u32,
    pub clip: ClipInfo,
    pub sequence: SeqInfo,
    pub program: ProgInfo,
    pub cpi: Cpi,
    pub extent_start: ExtentStart,
    pub program_ss: ProgInfo,
    pub cpi_ss: Cpi,
}

fn build(clip: &ClpiClip) -> *mut Clip {
    Tree::build(|arena| fill(arena, clip)).into_raw()
}

fn fill(arena: &mut Arena, clip: &ClpiClip) -> Clip {
    let info = &clip.clip_info;
    let fonts: Vec<_> = clip.text_fonts.iter().map(|f| Font { file_id: char_array(f) }).collect();
    let sequences: Vec<_> = clip.sequences.iter().map(|s| sequence(arena, s)).collect();
    Clip {
        type_indicator: TYPE_INDICATOR,
        type_indicator2: clip.version,
        sequence_info_start_addr: clip.sequence_info_start_addr,
        program_info_start_addr: clip.program_info_start_addr,
        cpi_start_addr: clip.cpi_start_addr,
        clip_mark_start_addr: clip.clip_mark_start_addr,
        ext_data_start_addr: clip.ext_data_start_addr,
        clip: ClipInfo {
            clip_stream_type: info.clip_stream_type,
            application_type: info.application_type,
            is_atc_delta: info.is_atc_delta.into(),
            ts_recording_rate: info.ts_recording_rate,
            num_source_packets: info.num_source_packets,
            // Not read from the disc: nothing plays differently for them.
            ts_type_info: TsType { validity: 0, format_id: [0; 5] },
            atc_delta_count: 0,
            atc_delta: null_mut(),
            font_info: FontInfo { font_count: fonts.len() as u8, font: arena.array(fonts) },
        },
        sequence: SeqInfo { num_atc_seq: sequences.len() as u8, atc_seq: arena.array(sequences) },
        program: programs(arena, &clip.programs),
        cpi: cpi(arena, &clip.ep_maps),
        extent_start: ExtentStart {
            num_point: clip.extent_starts.len() as u32,
            point: arena.array(clip.extent_starts.clone()),
        },
        program_ss: programs(arena, &clip.dependent_programs),
        cpi_ss: cpi(arena, &clip.dependent_ep_maps),
    }
}

fn sequence(arena: &mut Arena, sequence: &AtcSequence) -> AtcSeq {
    let clocks = sequence.stc_sequences.iter().map(|s| StcSeq {
        pcr_pid: s.pcr_pid,
        spn_stc_start: s.spn_stc_start,
        presentation_start_time: s.presentation_start_time,
        presentation_end_time: s.presentation_end_time,
    });
    AtcSeq {
        spn_atc_start: sequence.spn_atc_start,
        num_stc_seq: sequence.stc_sequences.len() as u8,
        offset_stc_id: sequence.offset_stc_id,
        stc_seq: arena.array(clocks.collect()),
    }
}

fn programs(arena: &mut Arena, programs: &[ClipProgram]) -> ProgInfo {
    let all = programs.iter().map(|p| Prog {
        spn_program_sequence_start: p.start_packet,
        program_map_pid: p.pmt_pid,
        num_streams: p.streams.len() as u8,
        num_groups: 0,
        streams: arena.array(p.streams.iter().map(stream).collect()),
    });
    let all: Vec<_> = all.collect();
    ProgInfo { num_prog: all.len() as u8, progs: arena.array(all) }
}

fn stream(stream: &ClipStream) -> ProgStream {
    let a = &stream.attributes;
    ProgStream {
        pid: stream.pid,
        coding_type: a.coding_type,
        format: a.format,
        rate: a.rate,
        aspect: a.aspect,
        oc_flag: 0,
        char_code: a.char_code,
        lang: char_array(&a.lang),
        cr_flag: a.cr_flag.into(),
        dynamic_range_type: a.dynamic_range,
        color_space: a.color_space,
        hdr_plus_flag: a.hdr10_plus.into(),
        isrc: [0; 12],
    }
}

fn cpi(arena: &mut Arena, maps: &[EpMap]) -> Cpi {
    const EP_MAP: u8 = 1;
    let entries: Vec<_> = maps.iter().map(|map| ep_map(arena, map)).collect();
    Cpi {
        kind: if entries.is_empty() { 0 } else { EP_MAP },
        num_stream_pid: entries.len() as u8,
        entry: arena.array(entries),
    }
}

/// Splits times and packets into their coarse and fine parts again.
fn ep_map(arena: &mut Arena, map: &EpMap) -> EpMapEntry {
    let group = |time: u32, packet: u32| (time >> 19, packet >> 17);
    let mut coarse: Vec<EpCoarse> = Vec::new();
    let mut current = None;
    for (i, entry) in map.entries.iter().enumerate() {
        if current.replace(group(entry.time, entry.packet)) != Some(group(entry.time, entry.packet)) {
            coarse.push(EpCoarse {
                ref_ep_fine_id: i as c_int,
                pts_ep: (entry.time >> 18) as c_int,
                spn_ep: entry.packet,
            });
        }
    }
    let fine = map.entries.iter().map(|entry| EpFine {
        is_angle_change_point: entry.angle_change.into(),
        i_end_position_offset: 0,
        pts_ep: (entry.time >> 8 & 0x7ff) as c_int,
        spn_ep: (entry.packet & 0x1_ffff) as c_int,
    });
    EpMapEntry {
        pid: map.pid,
        ep_stream_type: map.stream_type,
        num_ep_coarse: coarse.len() as c_int,
        num_ep_fine: map.entries.len() as c_int,
        ep_map_stream_start_addr: 0,
        coarse: arena.array(coarse),
        fine: arena.array(fine.collect()),
    }
}

/// The clip of a play item in the current playlist.
#[no_mangle]
pub unsafe extern "C" fn bd_get_clpi(bd: *mut Bluray, item: c_uint) -> *mut Clip {
    with_player(bd, null_mut(), |player| {
        let timeline = player.timeline()?;
        timeline.segments.get(item as usize)?.clip.as_deref().map(build)
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_read_clpi(path: *const c_char) -> *mut Clip {
    guard(null_mut(), || {
        if path.is_null() {
            return null_mut();
        }
        let data = std::fs::read(&*CStr::from_ptr(path).to_string_lossy());
        let clip = data.ok().and_then(|data| ClpiClip::parse(&data).ok());
        clip.map_or(null_mut(), |clip| build(&clip))
    })
}

#[no_mangle]
pub unsafe extern "C" fn bd_free_clpi(clip: *mut Clip) {
    Tree::release(clip);
}
