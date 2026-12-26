//! Menu and subtitle streams: from the packets that are read to the planes,
//! each at its time on screen.

use std::sync::{Arc, Mutex, PoisonError};

use bdj_hdmv::registers::psr;
use bdj_hdmv::IgTiming;
use bdj_platform::navigator::BdjEvent;
use bdj_player::{PacketFormat, PesAssembler, PesPacket, SubPathReader};

use super::{Core, TitleKind};
use crate::clock::Cue;
use crate::overlay::{Frame, Plane};

/// Stream-table type of a stream in a sub-path clip of its own.
const IN_SUB_PATH: u8 = 2;
const M2TS_PACKET: usize = 192;
const SUB_PATH_BUFFER: usize = 1024 * M2TS_PACKET;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum MenuStream {
    #[default]
    None,
    InClip { pid: u16 },
    InSubPath { pid: u16, path: u8, clip: u8 },
}

/// The graphics streams being decoded.
#[derive(Default)]
pub(super) struct Streams {
    menu: MenuStream,
    subtitle: Option<u16>,
    /// What the reader's taps collected since the last look.
    tapped: Arc<Mutex<Vec<PesPacket>>>,
}

impl Core {
    /// Taps the streams that the registers select in the current play item.
    pub(super) fn follow_streams(&mut self) {
        let Some(reader) = &mut self.reader else { return };
        let streams = reader.streams();
        let pick = |number: u32| (number as usize).checked_sub(1);
        let menu = pick(self.registers.psr_read(psr::IG_STREAM))
            .and_then(|i| streams.ig.get(i))
            .filter(|_| self.kind == TitleKind::Hdmv)
            .map_or(MenuStream::None, |s| match (s.stream_type, s.sub_path_id) {
                (IN_SUB_PATH, Some(path)) => MenuStream::InSubPath {
                    pid: s.pid,
                    path,
                    clip: s.sub_clip_id.unwrap_or(0),
                },
                _ => MenuStream::InClip { pid: s.pid },
            });
        let subtitle = pick(self.registers.psr_read(psr::PG_STREAM) & 0xfff)
            .and_then(|i| streams.pg.get(i))
            .filter(|s| self.decode_subtitles && s.stream_type != IN_SUB_PATH)
            .map(|s| s.pid);

        let old = std::mem::replace(&mut self.graphics.menu, menu);
        let old_subtitle = std::mem::replace(&mut self.graphics.subtitle, subtitle);
        let playlist = reader.timeline().playlist;
        if old != menu {
            if let MenuStream::InClip { pid } = old {
                reader.remove_taps(pid);
            }
            if let MenuStream::InClip { pid } = menu {
                let tapped = self.graphics.tapped.clone();
                reader.add_tap(pid, move |packet| collect(&tapped, packet));
            }
        }
        if old_subtitle != subtitle {
            if let Some(pid) = old_subtitle {
                reader.remove_taps(pid);
            }
            if let Some(pid) = subtitle {
                let tapped = self.graphics.tapped.clone();
                reader.add_tap(pid, move |packet| collect(&tapped, packet));
            }
            self.subtitles.reset();
        }
        if old != menu {
            if let Some(hdmv) = &mut self.hdmv {
                hdmv.begin_ig_stream(IgTiming::AtPts);
            }
            if let MenuStream::InSubPath { pid, path, clip } = menu {
                self.preload_menu(playlist, pid, path, clip);
            }
        }
    }

    pub(super) fn drop_streams(&mut self) {
        self.graphics = Streams::default();
        self.subtitles.reset();
    }

    /// Menus kept outside the film's clips are read whole and show at once.
    fn preload_menu(&mut self, playlist: u32, pid: u16, path: u8, clip: u8) {
        let mut packets = Vec::new();
        let result = SubPathReader::open(&self.disc, playlist, path, clip, PacketFormat::M2ts)
            .and_then(|mut reader| {
                let mut assembler = PesAssembler::new(pid);
                let mut buffer = vec![0; SUB_PATH_BUFFER];
                loop {
                    let n = reader.read(&mut buffer)?;
                    if n == 0 {
                        break;
                    }
                    let (chunks, _) = buffer[..n].as_chunks::<M2TS_PACKET>();
                    assembler.push(chunks, &mut |packet| packets.push(packet));
                }
                assembler.flush(&mut |packet| packets.push(packet));
                Ok(())
            });
        if let Err(e) = result {
            self.log.error(format!("menu of playlist {playlist}: {e}"));
        }
        if let Some(hdmv) = &mut self.hdmv {
            hdmv.begin_ig_stream(IgTiming::Immediate);
            for packet in &packets {
                hdmv.feed_ig(&packet.data, packet.pts.unwrap_or(0) as i64);
            }
        }
    }

    /// Queues what the taps collected behind the epoch it was read from.
    pub(super) fn collect_graphics(&mut self) {
        let tapped = {
            let mut tapped = self.graphics.tapped.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *tapped)
        };
        let subtitle = self.graphics.subtitle;
        if let Some(epoch) = self.clock.reading_mut() {
            epoch.cues.extend(tapped.into_iter().map(|packet| {
                if Some(packet.pid) == subtitle {
                    Cue::Subtitle(packet)
                } else {
                    Cue::Menu(packet)
                }
            }));
        }
    }

    /// Decoders of streams in the clip start over with new timestamps.
    pub(super) fn restart_graphics(&mut self) {
        self.subtitles.reset();
        if let (Some(hdmv), MenuStream::InClip { .. }) = (&mut self.hdmv, self.graphics.menu) {
            hdmv.begin_ig_stream(IgTiming::AtPts);
        }
    }

    /// Acts on everything of the current epoch that is due at `pts`.
    pub(super) fn present_epoch(&mut self, pts: Option<i64>, now: i64) {
        let cues = self.clock.current_mut().map(|e| std::mem::take(&mut e.cues)).unwrap_or_default();
        let mut later = std::collections::VecDeque::new();
        for cue in cues {
            match cue {
                Cue::Menu(packet) => {
                    if let Some(hdmv) = &mut self.hdmv {
                        hdmv.feed_ig(&packet.data, packet.pts.unwrap_or(0) as i64);
                    }
                }
                Cue::Subtitle(packet) => {
                    for e in self.subtitles.feed(&packet.data, packet.pts.unwrap_or(0) as i64) {
                        self.log.error(format!("subtitles: {e}"));
                    }
                }
                Cue::Mark { index, pts: due } if pts.is_some_and(|pts| pts >= due) => {
                    self.tell_java(BdjEvent::Mark, index as i32);
                }
                Cue::Mark { .. } => later.push_back(cue),
            }
        }
        if let Some(epoch) = self.clock.current_mut() {
            epoch.cues = later;
        }

        // Without position reports subtitles go out early, stamped.
        let due = if self.clock.is_host_driven() { pts } else { Some(i64::MAX) };
        if let Some(due) = due {
            let hidden = self.registers.psr_read(psr::PG_STREAM) >> 31 == 0;
            self.subtitles.tick(due, hidden);
        }
        if self.kind == TitleKind::Hdmv {
            if let Some(hdmv) = &mut self.hdmv {
                hdmv.tick(now, pts);
            }
            self.run_hdmv();
        }
        self.paint();
    }

    /// Sends the host everything on screen again.
    pub fn repaint(&mut self) {
        self.subtitles.repaint();
        if let Some(hdmv) = &mut self.hdmv {
            hdmv.repaint();
        }
        self.paint();
        if let Some(java) = &self.java {
            java.repaint();
        }
    }

    /// Hands changed planes to the host.
    pub(super) fn paint(&mut self) {
        let dirty = self.subtitles.take_dirty();
        if !dirty.is_empty() {
            let pts = (!self.clock.is_host_driven()).then(|| self.subtitles.shown_pts());
            let canvas = self.subtitles.canvas();
            if self.subtitles.is_visible() {
                self.overlay.frame(&Frame {
                    plane: Plane::Subtitles,
                    width: canvas.width(),
                    height: canvas.height(),
                    pixels: canvas.pixels(),
                    dirty: &dirty,
                    pts,
                });
            } else {
                self.overlay.clear(Plane::Subtitles);
            }
        }
        let Some(hdmv) = &mut self.hdmv else { return };
        let dirty = hdmv.take_dirty();
        if dirty.is_empty() {
            return;
        }
        let canvas = hdmv.canvas();
        // Effects still run on a menu that no longer takes input.
        if hdmv.menu_state().visible || canvas.pixels().iter().any(|&p| p != 0) {
            self.overlay.frame(&Frame {
                plane: Plane::Menu,
                width: canvas.width(),
                height: canvas.height(),
                pixels: canvas.pixels(),
                dirty: &dirty,
                pts: None,
            });
        } else {
            self.overlay.clear(Plane::Menu);
        }
    }
}

fn collect(tapped: &Mutex<Vec<PesPacket>>, packet: PesPacket) {
    tapped.lock().unwrap_or_else(PoisonError::into_inner).push(packet);
}
