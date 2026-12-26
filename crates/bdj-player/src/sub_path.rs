//! Reads sub-paths: streams kept outside the main clips, such as pop-up
//! menus, text subtitles and picture-in-picture.

use std::sync::Arc;

use crate::clip_reader::{ClipReader, Load};
use crate::disc::Disc;
use crate::error::{Error, Result};
use crate::event::Still;
use crate::reader::PacketFormat;
use crate::ticks::Ticks;
use crate::timeline::{Layout, Segment};
use crate::title_info::SubPathKind;

pub struct SubPathReader {
    disc: Arc<Disc>,
    kind: SubPathKind,
    segments: Vec<Segment>,
    item: usize,
    clip: ClipReader,
    format: PacketFormat,
    partial: Vec<u8>,
}

impl SubPathReader {
    /// `sub_path` and `sub_clip` are the ids a stream-table entry carries.
    /// Extension sub-paths (the 3D view) are numbered after the regular ones.
    pub fn open(
        disc: &Arc<Disc>,
        playlist: u32,
        sub_path: u8,
        sub_clip: u8,
        format: PacketFormat,
    ) -> Result<Self> {
        let mpls = disc.playlist(playlist)?;
        let path = mpls
            .sub_paths
            .iter()
            .chain(&mpls.extension.sub_paths)
            .nth(usize::from(sub_path))
            .ok_or_else(|| Error::out_of_range("sub-path", sub_path))?;
        let kind = SubPathKind::from_code(path.kind);
        let mut layout = Layout::default();
        for item in &path.sub_play_items {
            let reference = item
                .clips
                .get(usize::from(sub_clip))
                .ok_or_else(|| Error::out_of_range("sub-path clip", sub_clip))?;
            layout.push(
                disc,
                reference,
                item.connection_condition,
                (item.in_time, item.out_time),
                Still::None,
            )?;
        }
        let mut segments = layout.segments;
        if kind.is_preloaded() {
            for segment in &mut segments {
                segment.start_packet = 0;
                segment.end_packet = segment
                    .clip
                    .as_ref()
                    .map_or(0, |c| c.clip_info.num_source_packets);
            }
        }
        let first = segments
            .first()
            .ok_or_else(|| Error::out_of_range("sub-play item", 0u8))?;
        let mut clip = open_clip(disc, kind, first)?;
        clip.seek(first.start_packet);
        Ok(Self {
            disc: disc.clone(),
            kind,
            segments,
            item: 0,
            clip,
            format,
            partial: Vec::new(),
        })
    }

    pub fn kind(&self) -> SubPathKind {
        self.kind
    }

    pub fn segments(&self) -> &[Segment] {
        &self.segments
    }

    /// The segment the next bytes belong to.
    pub fn item(&self) -> usize {
        self.item
    }

    /// Fill `buf` with packets, stopping at segment ends; 0 at the very end.
    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let size = self.format.packet_len();
        let mut done = self.partial.len().min(buf.len());
        buf[..done].copy_from_slice(&self.partial[..done]);
        self.partial.drain(..done);
        while done < buf.len() {
            let Some(packet) = self.clip.packets().first() else {
                match self.clip.load()? {
                    Load::Ready | Load::Damaged => continue,
                    Load::End if done > 0 || self.item + 1 == self.segments.len() => break,
                    Load::End => {
                        self.clip =
                            open_clip(&self.disc, self.kind, &self.segments[self.item + 1])?;
                        self.item += 1;
                        continue;
                    }
                }
            };
            let packet = self.format.encode(packet);
            let n = size.min(buf.len() - done);
            buf[done..done + n].copy_from_slice(&packet[..n]);
            self.partial.extend_from_slice(&packet[n..]);
            self.clip.take(1);
            done += n;
        }
        Ok(done)
    }

    /// Jump to the access point at or before `time` on the sub-path's own
    /// timeline.
    pub fn seek_time(&mut self, time: Ticks) -> Result<()> {
        let item = self
            .segments
            .iter()
            .position(|s| time < s.title_time + s.duration());
        let item = item.ok_or_else(|| Error::out_of_range("time", time.0))?;
        let segment = &self.segments[item];
        let mut clip = open_clip(&self.disc, self.kind, segment)?;
        clip.seek(segment.access_packet(segment.in_time + (time - segment.title_time).0 as u32));
        self.clip = clip;
        self.item = item;
        self.partial.clear();
        Ok(())
    }
}

fn open_clip(disc: &Disc, kind: SubPathKind, segment: &Segment) -> Result<ClipReader> {
    let streams = segment
        .clip
        .iter()
        .flat_map(|c| &c.programs)
        .flat_map(|p| &p.streams);
    let trimmed = streams.map(|s| s.pid).filter(|_| !kind.is_preloaded());
    ClipReader::open(disc, segment, trimmed)
}
