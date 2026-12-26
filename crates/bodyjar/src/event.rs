//! What a host is told, in the order it happens in the byte stream.

use bdj_hdmv::registers::{psr, PsrWrite};

/// A value inside a register.
#[derive(Clone, Copy)]
struct Field {
    low_bit: u32,
    bits: u32,
}

impl Field {
    const fn new(low_bit: u32, bits: u32) -> Self {
        Self { low_bit, bits }
    }

    fn of(self, register: u32) -> u32 {
        register >> self.low_bit & ((1 << self.bits) - 1)
    }

    fn is_set(self, register: u32) -> bool {
        self.of(register) != 0
    }
}

/// PSR2.
mod subtitle {
    use super::Field;

    pub const STREAM: Field = Field::new(0, 12);
    pub const SHOWN: Field = Field::new(31, 1);
}

/// PSR14.
mod secondary {
    use super::Field;

    pub const AUDIO_STREAM: Field = Field::new(0, 8);
    pub const VIDEO_STREAM: Field = Field::new(8, 8);
    pub const VIDEO_SIZE: Field = Field::new(24, 4);
    pub const AUDIO_SHOWN: Field = Field::new(30, 1);
    pub const VIDEO_SHOWN: Field = Field::new(31, 1);
}

/// Register-style numbers are the disc's own: titles, chapters, angles and
/// streams count from one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A title failed. Another one can still be started.
    Error(Fault),
    /// Damaged data was skipped.
    ReadError,
    Encrypted,
    Angle(u32),
    /// 0 is the top menu, 0xffff first play.
    Title(u32),
    Playlist(u32),
    /// Counts from zero.
    PlayItem(u32),
    Chapter(u32),
    /// Counts from zero.
    PlayMark(u32),
    /// The playlist has no more data.
    EndOfTitle,
    /// 0xff for none.
    AudioStream(u32),
    InteractiveStream(u32),
    /// 0xfff for none.
    SubtitleStream(u32),
    ShowSubtitles(bool),
    SecondaryAudioStream(u32),
    ShowSecondaryAudio(bool),
    SecondaryVideoStream(u32),
    ShowSecondaryVideo(bool),
    /// PSR14's size code, 0xf for full screen.
    SecondaryVideoSize(u32),
    /// The playlist was left before its end: drop what is buffered.
    PlaylistStop,
    /// The next clip does not continue the last one; it starts at this clip
    /// time (45 kHz).
    Discontinuity { clip_time: u32 },
    /// Playback jumped to this title time (45 kHz).
    Seek(u32),
    /// From here on, title time (90 kHz) is a packet's PTS minus `pts_offset`.
    /// With `reset`, flush demuxers and decoders too.
    Timestamps { pts_offset: i64, reset: bool },
    /// The disc pauses or continues playback.
    Pause(bool),
    /// Hold the last picture for this many seconds, or until a menu or
    /// `skip_still` moves on when 0.
    StillTime(u32),
    /// An index into the disc's sound effects.
    SoundEffect(u8),
    /// A BD-J title has nothing to play, or (`prepared`) has not started it.
    Idle { prepared: bool },
    /// A pop-up menu can be opened.
    Popup(bool),
    /// A menu is on screen. A BD-J title's background alone counts only while
    /// no film shows.
    Menu(bool),
    Stereoscopic(bool),
    /// Keys a BD-J title wants for itself, by its BDJO's bit numbers.
    KeyInterest(u32),
    /// The packed set of forbidden operations changed.
    UserOperations(u32),
    /// A BD-J title shows the film in another part of the screen from now on.
    VideoWindow(VideoWindow),
}

/// A rectangle in fractions of the picture's or the screen's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Area {
    pub const WHOLE: Area = Area { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
}

impl From<[f32; 4]> for Area {
    fn from([x, y, w, h]: [f32; 4]) -> Self {
        Self { x, y, w, h }
    }
}

/// The part `source` of the picture fills the part `destination` of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoWindow {
    pub source: Area,
    pub destination: Area,
}

impl Default for VideoWindow {
    fn default() -> Self {
        Self { source: Area::WHOLE, destination: Area::WHOLE }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// An HDMV title.
    Hdmv,
    /// A BD-J title.
    Bdj,
}

/// The events one register write stands for.
pub(crate) fn of_write(write: &PsrWrite, mut emit: impl FnMut(Event)) {
    let &PsrWrite { num, old, new, restored } = write;
    let changed = |fields: &[Field]| fields.iter().any(|f| f.of(old) != f.of(new));
    if restored {
        // Everything else is announced when the playlist it belongs to opens.
        if num == psr::TITLE {
            emit(Event::Title(new));
        }
        return;
    }
    match num {
        psr::ANGLE => emit(Event::Angle(new)),
        psr::TITLE => emit(Event::Title(new)),
        psr::PLAYLIST => emit(Event::Playlist(new)),
        psr::PLAY_ITEM => emit(Event::PlayItem(new)),
        psr::CHAPTER if old != new && new != 0xffff => emit(Event::Chapter(new)),
        psr::IG_STREAM if old != new => emit(Event::InteractiveStream(new)),
        psr::PRIMARY_AUDIO if old != new => emit(Event::AudioStream(new)),
        psr::PG_STREAM if changed(&[subtitle::STREAM, subtitle::SHOWN]) => subtitles(new, emit),
        psr::SECONDARY_STREAMS => {
            use secondary::*;
            if changed(&[VIDEO_SHOWN, VIDEO_SIZE, VIDEO_STREAM]) {
                emit(Event::ShowSecondaryVideo(VIDEO_SHOWN.is_set(new)));
                emit(Event::SecondaryVideoSize(VIDEO_SIZE.of(new)));
                emit(Event::SecondaryVideoStream(VIDEO_STREAM.of(new)));
            }
            if changed(&[AUDIO_SHOWN, AUDIO_STREAM]) {
                emit(Event::ShowSecondaryAudio(AUDIO_SHOWN.is_set(new)));
                emit(Event::SecondaryAudioStream(AUDIO_STREAM.of(new)));
            }
        }
        psr::STEREO_STATUS if old != new => emit(Event::Stereoscopic(new & 1 == 1)),
        _ => {}
    }
}

/// PSR2 as events.
pub(crate) fn subtitles(psr2: u32, mut emit: impl FnMut(Event)) {
    emit(Event::ShowSubtitles(subtitle::SHOWN.is_set(psr2)));
    emit(Event::SubtitleStream(subtitle::STREAM.of(psr2)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_become_events_by_the_rules_of_their_register() {
        use Event::*;
        let cases: [(u32, u32, u32, bool, &[Event]); 16] = [
            (psr::ANGLE, 1, 1, false, &[Angle(1)]),
            (psr::TITLE, 1, 1, false, &[Title(1)]),
            (psr::TITLE, 0, 3, true, &[Title(3)]),
            (psr::PLAYLIST, 0, 3, true, &[]),
            (psr::PLAY_ITEM, 0, 0, false, &[PlayItem(0)]),
            (psr::CHAPTER, 2, 2, false, &[]),
            (psr::CHAPTER, 2, 0xffff, false, &[]),
            (psr::CHAPTER, 0xffff, 1, false, &[Chapter(1)]),
            (psr::PRIMARY_AUDIO, 1, 1, false, &[]),
            (psr::PG_STREAM, 1, 0x4000_0001, false, &[]),
            (psr::PG_STREAM, 1, 0x8000_0002, false, &[ShowSubtitles(true), SubtitleStream(2)]),
            (
                psr::SECONDARY_STREAMS,
                0xffff,
                0x8f00_01ff,
                false,
                &[ShowSecondaryVideo(true), SecondaryVideoSize(15), SecondaryVideoStream(1)],
            ),
            (
                psr::SECONDARY_STREAMS,
                0xff,
                0x4000_0002,
                false,
                &[ShowSecondaryAudio(true), SecondaryAudioStream(2)],
            ),
            (psr::SECONDARY_STREAMS, 0, 0x30ff_0000, false, &[]),
            (psr::STEREO_STATUS, 0, 1, false, &[Stereoscopic(true)]),
            (psr::TIME, 0, 9, false, &[]),
        ];
        for (num, old, new, restored, want) in cases {
            let mut got = Vec::new();
            of_write(&PsrWrite { num, old, new, restored }, |e| got.push(e));
            assert_eq!(got, want, "PSR{num} {old:x} -> {new:x}");
        }
    }
}
