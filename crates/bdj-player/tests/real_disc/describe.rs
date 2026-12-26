//! Prints title info in the format of `tools/player-diff/bdref.c`.

use std::fmt::Write;

use bdj_disc::MplsStream;
use bdj_player::{MarkKind, Still, TitleInfo};

pub fn title(t: &TitleInfo) -> String {
    let mut out = String::new();
    writeln!(
        out,
        "playlist {} duration={} clips={} angles={} chapters={} marks={} mvc_right={} sdr_notify={}",
        t.playlist,
        t.duration.as_90k(),
        t.clips.len(),
        t.angle_count,
        t.chapters.len(),
        t.marks.len(),
        u8::from(t.stereo.as_ref().is_some_and(|s| s.base_is_right_eye)),
        u8::from(t.sdr_conversion_notification),
    )
    .unwrap();
    for (i, c) in t.chapters.iter().enumerate() {
        let (start, duration, offset) =
            (c.start.as_90k(), c.duration.as_90k(), c.title_packet * 192);
        let clip = t.marks[c.mark].item;
        writeln!(
            out,
            " chapter {i} start={start} duration={duration} offset={offset} clip={clip}"
        )
        .unwrap();
    }
    for (i, m) in t.marks.iter().enumerate() {
        let kind = if m.kind == MarkKind::Chapter { 1 } else { 2 };
        let (start, offset) = (m.title_time.as_90k(), m.title_packet * 192);
        writeln!(
            out,
            " mark {i} type={kind} start={start} offset={offset} clip={}",
            m.item
        )
        .unwrap();
    }
    for (i, c) in t.clips.iter().enumerate() {
        let still = match c.still {
            Still::None => (0, 0),
            Still::For(time) => (1, time.as_secs()),
            Still::Forever => (2, 0),
        };
        writeln!(
            out,
            " clip {i} id={} packets={} start={} in={} out={} still={}/{}",
            c.clip_id,
            c.packets,
            c.title_time.as_90k(),
            u64::from(c.in_time) * 2,
            u64::from(c.out_time) * 2,
            still.0,
            still.1,
        )
        .unwrap();
        let s = &c.streams;
        streams(&mut out, "video", s.video.iter());
        streams(&mut out, "audio", s.audio.iter());
        streams(&mut out, "pg", s.pg.iter().chain(&s.pip_pg));
        streams(&mut out, "ig", s.ig.iter());
        streams(&mut out, "audio2", s.secondary_audio.iter());
        streams(&mut out, "video2", s.secondary_video.iter());
        streams(&mut out, "dv", s.dolby_vision.iter());
    }
    out
}

fn streams<'a>(out: &mut String, kind: &str, streams: impl Iterator<Item = &'a MplsStream>) {
    for (i, s) in streams.enumerate() {
        let a = &s.attributes;
        writeln!(
            out,
            "  stream {kind} {i} pid={} codec={} format={} rate={} char={} lang={} aspect={} range={} space={} cr={} hdr10plus={}",
            s.pid,
            a.coding_type,
            a.format,
            a.rate,
            a.char_code,
            a.lang,
            a.aspect,
            a.dynamic_range,
            a.color_space,
            u8::from(a.cr_flag),
            u8::from(a.hdr10_plus),
        )
        .unwrap();
    }
}
