//! `BLURAY_TITLE_INFO`.

use std::ptr::null;

use bdj_disc::{MplsPlayItem, MplsStream};
use bodyjar::playback::{MarkKind, Segment, Timeline};

use crate::memory::{char_array, Arena, Tree};
use crate::types::{Chapter, ClipInfo, Mark, StreamInfo, TitleInfo};

const PACKET: u64 = 192;
const NO_SUB_PATH: u8 = 0xff;

/// The result is released by `bd_free_title_info`.
pub fn build(index: u32, timeline: &Timeline) -> *mut TitleInfo {
    Tree::build(|arena| fill(arena, index, timeline)).into_raw()
}

fn fill(arena: &mut Arena, index: u32, timeline: &Timeline) -> TitleInfo {
    let clips = timeline.segments.iter().zip(&timeline.mpls.play_items);
    let clips: Vec<_> = clips.map(|(segment, item)| clip(arena, segment, item)).collect();
    let chapters = timeline.chapters.iter().enumerate().map(|(i, c)| Chapter {
        idx: i as u32,
        start: c.start.as_90k(),
        duration: c.duration.as_90k(),
        offset: c.title_packet * PACKET,
        clip_ref: timeline.marks[c.mark].item as u32,
        chapter_name: null(),
    });
    let marks = timeline.marks.iter().enumerate().map(|(i, m)| Mark {
        idx: i as u32,
        kind: match m.kind {
            MarkKind::Chapter => 1,
            _ => 2,
        },
        start: m.title_time.as_90k(),
        duration: m.duration.as_90k(),
        offset: m.title_packet * PACKET,
        clip_ref: m.item as u32,
    });
    let app = &timeline.mpls.app_info;
    TitleInfo {
        idx: index,
        playlist: timeline.playlist,
        duration: timeline.duration.as_90k(),
        clip_count: clips.len() as u32,
        angle_count: timeline.angle_count,
        chapter_count: timeline.chapters.len() as u32,
        mark_count: timeline.marks.len() as u32,
        clips: arena.array(clips),
        chapters: arena.array(chapters.collect()),
        marks: arena.array(marks.collect()),
        mvc_base_view_r_flag: app.mvc_base_view_r_flag.into(),
        sdr_conversion_notification_flag: app.sdr_conversion_notification_flag.into(),
    }
}

fn clip(arena: &mut Arena, segment: &Segment, item: &MplsPlayItem) -> ClipInfo {
    let table = &item.streams;
    let mut array = |streams: &mut dyn Iterator<Item = &MplsStream>| {
        let streams: Vec<_> = streams.map(|s| stream(segment, s)).collect();
        (streams.len() as u8, arena.array(streams))
    };
    let (video_stream_count, video_streams) = array(&mut table.video.iter());
    let (audio_stream_count, audio_streams) = array(&mut table.audio.iter());
    let (pg_stream_count, pg_streams) = array(&mut table.pg.iter().chain(&table.pip_pg));
    let (ig_stream_count, ig_streams) = array(&mut table.ig.iter());
    let (sec_audio_stream_count, sec_audio_streams) = array(&mut table.secondary_audio.iter());
    let (sec_video_stream_count, sec_video_streams) = array(&mut table.secondary_video.iter());
    let (dv_stream_count, dv_streams) = array(&mut table.dolby_vision.iter());
    ClipInfo {
        pkt_count: segment.packets() as u32,
        still_mode: item.still_mode,
        still_time: item.still_time,
        video_stream_count,
        audio_stream_count,
        pg_stream_count,
        ig_stream_count,
        sec_audio_stream_count,
        sec_video_stream_count,
        dv_stream_count,
        video_streams,
        audio_streams,
        pg_streams,
        ig_streams,
        sec_audio_streams,
        sec_video_streams,
        dv_streams,
        start_time: segment.title_time.as_90k(),
        in_time: u64::from(item.in_time) * 2,
        out_time: u64::from(item.out_time) * 2,
        clip_id: char_array(&item.clip_id),
    }
}

fn stream(segment: &Segment, stream: &MplsStream) -> StreamInfo {
    let a = &stream.attributes;
    // Only the clip says what shape the picture has.
    let programs = segment.clip.iter().flat_map(|c| &c.programs);
    let in_clip = programs.flat_map(|p| &p.streams).find(|s| s.pid == stream.pid);
    let mut lang = [0; 4];
    for (to, from) in lang[..3].iter_mut().zip(a.lang.bytes()) {
        *to = from;
    }
    StreamInfo {
        coding_type: a.coding_type,
        format: a.format,
        rate: a.rate,
        char_code: a.char_code,
        lang,
        pid: stream.pid,
        aspect: in_clip.map_or(0, |s| s.attributes.aspect),
        subpath_id: stream.sub_path_id.unwrap_or(NO_SUB_PATH),
        dynamic_range_type: a.dynamic_range,
        color_space: a.color_space,
        cr_flag: a.cr_flag.into(),
        hdr_plus_flag: a.hdr10_plus.into(),
    }
}

#[no_mangle]
pub unsafe extern "C" fn bd_free_title_info(info: *mut TitleInfo) {
    Tree::release(info);
}
