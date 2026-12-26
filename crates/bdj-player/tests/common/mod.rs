//! Builds small discs in memory: playlists, clip info and transport streams
//! whose timing and packet numbers are easy to predict.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::sync::Arc;

use bdj_disc::bits::BitWriter;
use bdj_disc::{DirEntry, DiscFiles, DiscSource, Error, MemorySource, MplsPlaylist, Result};
use bdj_player::{Disc, PesAssembler, PesPacket, PlaybackEvent, PlaylistReader, ReadOutcome};

pub const SECOND: u32 = 45_000;
pub const VIDEO: u16 = 0x1011;
pub const AUDIO: u16 = 0x1100;
pub const SUBTITLE: u16 = 0x1200;
pub const MENU: u16 = 0x1400;
/// Packets per second of a [`Clip`]. Each second starts with PAT, PMT and PCR,
/// then the video access unit the EP map points at.
pub const GOP: u32 = 16;
/// Where a second's access point sits within it.
pub const TABLES: u32 = 3;

#[derive(Default)]
pub struct DiscBuilder {
    files: BTreeMap<String, Vec<u8>>,
}

struct MemoryFiles(BTreeMap<String, Vec<u8>>);

impl DiscFiles for MemoryFiles {
    fn open(&self, path: &str) -> Result<Box<dyn DiscSource>> {
        let data = self
            .0
            .get(path)
            .ok_or_else(|| Error::NotFound(path.into()))?;
        Ok(Box::new(MemorySource::new(data.clone())))
    }

    fn list(&self, dir: &str) -> Result<Vec<DirEntry>> {
        let prefix = format!("{dir}/");
        let entries: Vec<_> = self
            .0
            .iter()
            .filter_map(|(path, data)| Some((path.strip_prefix(&prefix)?, data)))
            .map(|(name, data)| DirEntry {
                name: name.into(),
                size: data.len() as u64,
                is_dir: false,
            })
            .collect();
        match entries.is_empty() {
            true => Err(Error::NotFound(dir.into())),
            false => Ok(entries),
        }
    }
}

impl DiscBuilder {
    pub fn file(mut self, path: &str, data: Vec<u8>) -> Self {
        self.files.insert(path.into(), data);
        self
    }

    pub fn playlist(self, number: u32, playlist: Playlist) -> Self {
        let path = format!("/BDMV/PLAYLIST/{}.mpls", MplsPlaylist::file_name(number));
        self.file(&path, playlist.bytes())
    }

    pub fn clip(self, clip: Clip) -> Self {
        let (info, stream) = (clip.info(), clip.stream());
        self.file(&format!("/BDMV/CLIPINF/{}.clpi", clip.id), info)
            .file(&format!("/BDMV/STREAM/{}.m2ts", clip.id), stream)
    }

    /// Change a file that was already added.
    pub fn edit(mut self, path: &str, edit: impl FnOnce(&mut Vec<u8>)) -> Self {
        edit(self.files.get_mut(path).unwrap());
        self
    }

    /// Write the disc out as a folder.
    pub fn extract_to(&self, root: &std::path::Path) {
        for (path, data) in &self.files {
            let target = root.join(path.trim_start_matches('/'));
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(target, data).unwrap();
        }
    }

    pub fn build(self) -> Arc<Disc> {
        Arc::new(Disc::from_files(Arc::new(MemoryFiles(self.files))))
    }
}

/// A clip with one video access unit at every full second and audio half a
/// second later. Extra streams get a one-packet PES with each video unit.
#[derive(Clone)]
pub struct Clip {
    pub id: &'static str,
    pub start: u32,
    pub seconds: u32,
    pub extra: Vec<u16>,
    pub angle_points: bool,
    pub application: u8,
}

impl Clip {
    pub fn new(id: &'static str, start: u32, seconds: u32) -> Self {
        assert!(seconds.is_multiple_of(2), "clips are whole 32-packet units");
        Self {
            id,
            start,
            seconds,
            extra: Vec::new(),
            angle_points: false,
            application: 1,
        }
    }

    pub fn with(mut self, pid: u16) -> Self {
        self.extra.push(pid);
        self
    }

    pub fn stream(&self) -> Vec<u8> {
        let mut mux = Mux {
            tag: self.id.as_bytes()[4],
            ..Default::default()
        };
        for second in self.start..self.start + self.seconds {
            let pts = u64::from(second) * 90_000;
            let begin = mux.out.len();
            mux.section(0x0000);
            mux.section(0x0100);
            mux.pcr(pts.saturating_sub(45_000));
            mux.pes(VIDEO, Some(pts), 1000);
            mux.pes(AUDIO, Some(pts + 45_000), 200);
            for &pid in &self.extra {
                mux.pes(pid, Some(pts), 50);
            }
            while mux.out.len() < begin + GOP as usize * 192 {
                mux.section(0x1FFF);
            }
            assert_eq!(mux.out.len(), begin + GOP as usize * 192);
        }
        mux.out
    }

    pub fn info(&self) -> Vec<u8> {
        let mut w = BitWriter::new();
        w.write_string("HDMV0200", 8);
        w.skip(32 * 8);
        w.write(144, 32);
        w.skip(16);
        w.write(1, 8);
        w.write(self.application.into(), 8);
        w.skip(32);
        w.write(6_000_000, 32);
        w.write(self.seconds * GOP, 32);
        w.skip(128 * 8);
        w.write(0, 16);
        if self.application == 6 {
            w.skip(8);
            w.write(1, 8);
            w.write_string("00001", 5);
            w.skip(8);
        }

        let sequence_at = w.len_bytes();
        w.skip(40);
        w.write(1, 8);
        w.write(0, 32);
        w.write(1, 8);
        w.write(0, 8);
        w.write(0x1001, 16);
        w.write(0, 32);
        w.write(self.start * SECOND, 32);
        w.write((self.start + self.seconds) * SECOND, 32);

        let program_at = w.len_bytes();
        w.skip(40);
        w.write(1, 8);
        w.write(0, 32);
        w.write(0x0100, 16);
        w.write(2 + self.extra.len() as u32, 8);
        w.write(0, 8);
        for pid in [VIDEO, AUDIO].iter().chain(&self.extra) {
            w.write((*pid).into(), 16);
            w.write(21, 8);
            w.write(coding_type(*pid).into(), 8);
            w.write(0x6130_0000, 32);
            w.skip(16 * 8);
        }

        let cpi_at = w.len_bytes();
        w.write(1, 32);
        w.skip(12);
        w.write(1, 4);
        w.skip(8);
        w.write(1, 8);
        w.write(VIDEO.into(), 16);
        w.skip(10);
        w.write(1, 4);
        w.write(self.seconds, 16);
        w.write(self.seconds, 18);
        w.write(14, 32);
        w.write(4 + 8 * self.seconds, 32);
        let points = (0..self.seconds).map(|i| (i, i * GOP + TABLES, (self.start + i) * SECOND));
        for (i, packet, time) in points.clone() {
            w.write(i, 18);
            w.write(time >> 18, 14);
            w.write(packet, 32);
        }
        for (_, packet, time) in points {
            w.write(self.angle_points.into(), 1);
            w.write(1, 3);
            w.write(time >> 8 & 0x7FF, 11);
            w.write(packet & 0x1FFFF, 17);
        }
        let mut bytes = w.into_vec();
        patch(&mut bytes, 8, sequence_at);
        patch(&mut bytes, 12, program_at);
        patch(&mut bytes, 16, cpi_at);
        bytes
    }
}

/// Writes 192-byte packets with correct continuity counters.
#[derive(Default)]
pub struct Mux {
    pub out: Vec<u8>,
    pub tag: u8,
    pub counters: BTreeMap<u16, u8>,
}

impl Mux {
    pub fn section(&mut self, pid: u16) {
        self.packet(pid, false, &[0; 184], &[]);
    }

    pub fn pcr(&mut self, base: u64) {
        let mut field = vec![0x10];
        field.extend(((base >> 1) as u32).to_be_bytes());
        field.extend([(base as u8 & 1) << 7 | 0x7E, 0]);
        self.packet(0x1001, false, &[], &field);
    }

    /// A PES packet whose data is `len` bytes of the clip's tag.
    pub fn pes(&mut self, pid: u16, pts: Option<u64>, len: usize) {
        self.pes_with_length(pid, pts, len, true);
    }

    pub fn pes_with_length(&mut self, pid: u16, pts: Option<u64>, len: usize, stated: bool) {
        let mut data = vec![0, 0, 1, 0xBD, 0, 0, 0x80, 0, 0];
        if let Some(pts) = pts {
            data[7] = 0x80;
            data[8] = 5;
            data.extend([
                0x21 | (pts >> 29) as u8 & 0x0E,
                (pts >> 22) as u8,
                (pts >> 14) as u8 | 1,
                (pts >> 7) as u8,
                (pts << 1) as u8 | 1,
            ]);
        }
        data.resize(data.len() + len, self.tag);
        if stated {
            let stated = (data.len() - 6) as u16;
            data[4..6].copy_from_slice(&stated.to_be_bytes());
        }
        for (i, chunk) in data.chunks(184).enumerate() {
            self.packet(pid, i == 0, chunk, &[]);
        }
    }

    fn packet(&mut self, pid: u16, start: bool, payload: &[u8], adaptation: &[u8]) {
        let counter = self.counters.entry(pid).or_insert(15);
        if !payload.is_empty() {
            *counter = (*counter + 1) & 0x0F;
        }
        let [high, low] = pid.to_be_bytes();
        let stuffing = 184 - payload.len();
        let control =
            if payload.is_empty() { 0 } else { 0x10 } | if stuffing > 0 { 0x20 } else { 0 };
        self.out.extend([
            0,
            0,
            0,
            0,
            0x47,
            high | if start { 0x40 } else { 0 },
            low,
            control | *counter,
        ]);
        if stuffing > 0 {
            let mut field = vec![(stuffing - 1) as u8];
            field.extend(adaptation);
            if field.len() < stuffing && adaptation.is_empty() {
                field.push(0);
            }
            field.resize(stuffing, 0xFF);
            self.out.extend(field);
        }
        self.out.extend(payload);
    }
}

#[derive(Clone)]
pub struct Item {
    /// One clip per angle.
    pub clips: Vec<&'static str>,
    pub connection: u8,
    /// Seconds.
    pub times: (u32, u32),
    pub still: (u8, u16),
    pub audio: Vec<&'static str>,
    pub subtitles: Vec<&'static str>,
    /// Interactive graphics: `None` in the main clip, else (sub-path, clip).
    pub menu: Option<Option<(u8, u8)>>,
}

impl Item {
    pub fn new(clip: &'static str, start: u32, end: u32) -> Self {
        Self {
            clips: vec![clip],
            connection: 1,
            times: (start, end),
            still: (0, 0),
            audio: vec!["eng"],
            subtitles: Vec::new(),
            menu: None,
        }
    }

    pub fn seamless(mut self) -> Self {
        self.connection = 5;
        self
    }

    fn write(&self, w: &mut BitWriter) {
        let mut body = BitWriter::new();
        body.write_string(self.clips[0], 5);
        body.write_string("M2TS", 4);
        body.skip(11);
        body.write((self.clips.len() > 1).into(), 1);
        body.write(self.connection.into(), 4);
        body.write(0, 8);
        body.write(self.times.0 * SECOND, 32);
        body.write(self.times.1 * SECOND, 32);
        body.skip(8 * 8 + 8);
        body.write(self.still.0.into(), 8);
        body.write(self.still.1.into(), 16);
        if self.clips.len() > 1 {
            body.write(self.clips.len() as u32, 8);
            body.skip(8);
            for clip in &self.clips[1..] {
                body.write_string(clip, 5);
                body.write_string("M2TS", 4);
                body.skip(8);
            }
        }
        let mut stn = BitWriter::new();
        stn.skip(16);
        let menus = u32::from(self.menu.is_some());
        for count in [
            1,
            self.audio.len() as u32,
            self.subtitles.len() as u32,
            menus,
            0,
            0,
            0,
            0,
        ] {
            stn.write(count, 8);
        }
        stn.skip(32);
        write_stream(&mut stn, VIDEO, None, "");
        for (i, lang) in self.audio.iter().enumerate() {
            write_stream(&mut stn, AUDIO + i as u16, None, lang);
        }
        for (i, lang) in self.subtitles.iter().enumerate() {
            write_stream(&mut stn, SUBTITLE + i as u16, None, lang);
        }
        if let Some(location) = self.menu {
            write_stream(&mut stn, MENU, location, "eng");
        }
        write_block(&mut body, 16, stn);
        write_block(w, 16, body);
    }
}

#[derive(Clone)]
pub struct SubPath {
    pub kind: u8,
    /// Clip and in and out seconds.
    pub items: Vec<(&'static str, u32, u32)>,
}

impl SubPath {
    fn write(&self, w: &mut BitWriter) {
        let mut body = BitWriter::new();
        body.skip(8);
        body.write(self.kind.into(), 8);
        body.skip(24);
        body.write(self.items.len() as u32, 8);
        for (clip, start, end) in &self.items {
            let mut item = BitWriter::new();
            item.write_string(clip, 5);
            item.write_string("M2TS", 4);
            item.skip(27);
            item.write(1, 4);
            item.write(0, 1);
            item.write(0, 8);
            item.write(start * SECOND, 32);
            item.write(end * SECOND, 32);
            item.skip(48);
            write_block(&mut body, 16, item);
        }
        write_block(w, 32, body);
    }
}

#[derive(Clone, Default)]
pub struct Playlist {
    pub items: Vec<Item>,
    /// (type, play item, clip time in seconds)
    pub marks: Vec<(u8, u16, u32)>,
    pub sub_paths: Vec<SubPath>,
}

impl Playlist {
    pub fn new(items: Vec<Item>) -> Self {
        Self {
            items,
            ..Default::default()
        }
    }

    pub fn chapters(mut self, marks: &[(u16, u32)]) -> Self {
        self.marks = marks.iter().map(|&(item, time)| (1, item, time)).collect();
        self
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut w = BitWriter::new();
        w.write_string("MPLS0200", 8);
        w.skip(32 * 8);
        w.write(14, 32);
        w.skip(14 * 8);
        let list_at = w.len_bytes();
        let mut list = BitWriter::new();
        list.skip(16);
        list.write(self.items.len() as u32, 16);
        list.write(self.sub_paths.len() as u32, 16);
        for item in &self.items {
            item.write(&mut list);
        }
        for path in &self.sub_paths {
            path.write(&mut list);
        }
        write_block(&mut w, 32, list);
        let marks_at = w.len_bytes();
        let mut marks = BitWriter::new();
        marks.write(self.marks.len() as u32, 16);
        for &(kind, item, time) in &self.marks {
            marks.skip(8);
            marks.write(kind.into(), 8);
            marks.write(item.into(), 16);
            marks.write(time * SECOND, 32);
            marks.write(0xFFFF, 16);
            marks.write(0, 32);
        }
        write_block(&mut w, 32, marks);
        let mut bytes = w.into_vec();
        patch(&mut bytes, 8, list_at);
        patch(&mut bytes, 12, marks_at);
        bytes
    }
}

fn write_block(w: &mut BitWriter, length_bits: u32, body: BitWriter) {
    let body = body.into_vec();
    w.write(body.len() as u32, length_bits);
    for byte in body {
        w.write(byte.into(), 8);
    }
}

fn write_stream(w: &mut BitWriter, pid: u16, sub_path: Option<(u8, u8)>, lang: &str) {
    let mut location = BitWriter::new();
    match sub_path {
        None => location.write(1, 8),
        Some((path, clip)) => {
            location.write(2, 8);
            location.write(path.into(), 8);
            location.write(clip.into(), 8);
        }
    }
    location.write(pid.into(), 16);
    write_block(w, 8, location);
    let mut attributes = BitWriter::new();
    attributes.write(coding_type(pid).into(), 8);
    if pid < SUBTITLE {
        attributes.write(0x61, 8);
    }
    attributes.write_string(lang, 3);
    write_block(w, 8, attributes);
}

fn coding_type(pid: u16) -> u8 {
    match pid {
        0x1011..=0x101F => 0x1B,
        0x1100..=0x111F => 0x81,
        0x1200..=0x121F => 0x90,
        _ => 0x91,
    }
}

fn patch(bytes: &mut [u8], at: usize, value: usize) {
    bytes[at..at + 4].copy_from_slice(&(value as u32).to_be_bytes());
}

/// Read to the end with `size`-byte reads, passing over stills.
pub fn play(reader: &mut PlaylistReader, size: usize) -> (Vec<u8>, Vec<(u64, PlaybackEvent)>) {
    let (mut bytes, mut events, mut buf) = (Vec::new(), Vec::new(), vec![0; size]);
    loop {
        match reader.read(&mut buf).unwrap() {
            ReadOutcome::Data(n) => bytes.extend(&buf[..n]),
            ReadOutcome::Event(event) => events.push((bytes.len() as u64, event)),
            ReadOutcome::Still(_) => assert!(reader.skip_still().unwrap()),
            ReadOutcome::End => return (bytes, events),
        }
    }
}

pub fn pes_packets(source_packets: &[u8], pid: u16) -> Vec<PesPacket> {
    let mut out = Vec::new();
    let mut assembler = PesAssembler::new(pid);
    assembler.push(source_packets.as_chunks().0, &mut |p| out.push(p));
    assembler.flush(&mut |p| out.push(p));
    out
}

/// PTS of every PES packet of `pid`, in tenths of a second.
pub fn times(source_packets: &[u8], pid: u16) -> Vec<u64> {
    pes_packets(source_packets, pid)
        .iter()
        .filter_map(|p| p.pts)
        .map(|pts| pts / 9000)
        .collect()
}
