//! What the session asks of the player.

use std::collections::VecDeque;

use crate::registers::{psr, RegisterFile};

/// Requests and notifications for the host, in the order to act on them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    /// Open a playlist, replacing the current one. Then start feeding its IG
    /// stream, and call `on_playlist_end` when it finishes.
    PlayPlaylist { playlist: u32, from: PlayFrom },
    /// Close the current playlist. Do not report its end.
    StopPlaylist,
    /// Seek within the current playlist.
    SeekPlayItem(u32),
    SeekMark(u32),
    /// Pause (`true`) or continue playback on the disc's request.
    Still(bool),
    /// The current title number changed (0 top menu, 0xffff first play).
    Title(u32),
    /// Hand over to the BD-J runtime.
    StartBdj { title: u32, bdjo_name: String },
    /// Primary audio stream number, 0xff for none.
    SelectAudio(u32),
    SelectSubtitle(SubtitleStream),
    /// Picture-in-picture subtitles.
    SelectSecondarySubtitle(SubtitleStream),
    SelectSecondaryStreams(SecondaryStreams),
    /// Interactive graphics stream number. Feed that stream from now on.
    SelectIgStream(u32),
    SelectAngle(u32),
    /// Stereoscopic (3D) output on or off.
    Output3d(bool),
    /// Play an effect from `sound.bdmv`.
    SoundEffect(u8),
    Menu(MenuState),
    /// The movie object ended without starting anything else. A menu still on
    /// screen keeps working; otherwise it is up to the user to pick a title.
    ObjectEnded,
    /// Something on the disc was invalid and was skipped. For the log.
    Problem(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayFrom {
    Start,
    PlayItem(u32),
    Mark(u32),
    /// Where a call or menu interrupted it. `time_45k` is PSR8.
    Resume { play_item: u32, time_45k: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubtitleStream {
    /// Stream number, 0xfff for none.
    pub stream: u32,
    pub visible: bool,
}

/// Picture-in-picture video and its audio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecondaryStreams {
    /// Stream numbers, 0xff for none.
    pub video: u8,
    pub audio: u8,
    pub video_on: bool,
    pub audio_on: bool,
    /// PSR14's video size code, 0xf for full screen.
    pub video_size: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MenuState {
    /// A menu is on screen and takes input.
    pub visible: bool,
    /// The playlist has a pop-up menu, open or not.
    pub popup_available: bool,
}

/// The PSRs whose changes the host must follow.
#[derive(Clone, Debug)]
pub(super) struct StreamRegisters {
    title: u32,
    ig: u32,
    audio: u32,
    pg: u32,
    angle: u32,
    secondary: u32,
    stereo: u32,
}

impl StreamRegisters {
    pub fn read(regs: &RegisterFile) -> Self {
        Self {
            title: regs.psr_read(psr::TITLE),
            ig: regs.psr_read(psr::IG_STREAM),
            audio: regs.psr_read(psr::PRIMARY_AUDIO),
            pg: regs.psr_read(psr::PG_STREAM),
            angle: regs.psr_read(psr::ANGLE),
            secondary: regs.psr_read(psr::SECONDARY_STREAMS),
            stereo: regs.psr_read(psr::STEREO_STATUS),
        }
    }

    pub fn changes_since(&self, old: &Self, events: &mut VecDeque<SessionEvent>) {
        if self.title != old.title {
            events.push_back(SessionEvent::Title(self.title));
        }
        if self.ig != old.ig {
            events.push_back(SessionEvent::SelectIgStream(self.ig));
        }
        if self.audio != old.audio {
            events.push_back(SessionEvent::SelectAudio(self.audio));
        }
        if self.subtitle() != old.subtitle() {
            events.push_back(SessionEvent::SelectSubtitle(self.subtitle()));
        }
        if self.secondary_subtitle() != old.secondary_subtitle() {
            events.push_back(SessionEvent::SelectSecondarySubtitle(self.secondary_subtitle()));
        }
        if self.angle != old.angle {
            events.push_back(SessionEvent::SelectAngle(self.angle));
        }
        if self.secondary != old.secondary {
            events.push_back(SessionEvent::SelectSecondaryStreams(SecondaryStreams {
                video: (self.secondary >> 8) as u8,
                audio: self.secondary as u8,
                video_on: self.secondary >> 31 & 1 == 1,
                audio_on: self.secondary >> 30 & 1 == 1,
                video_size: (self.secondary >> 24 & 0xf) as u8,
            }));
        }
        if self.stereo & 1 != old.stereo & 1 {
            events.push_back(SessionEvent::Output3d(self.stereo & 1 == 1));
        }
    }

    fn subtitle(&self) -> SubtitleStream {
        SubtitleStream { stream: self.pg & 0xfff, visible: self.pg >> 31 & 1 == 1 }
    }

    fn secondary_subtitle(&self) -> SubtitleStream {
        SubtitleStream { stream: self.pg >> 16 & 0xfff, visible: self.pg >> 30 & 1 == 1 }
    }
}
