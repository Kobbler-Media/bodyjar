//! Which streams play, held in the player registers.

use bdj_disc::{MplsStream, MplsStreams};

use crate::registers::{PlayerRegisters, Psr};

const SUBTITLE_NUMBER: u32 = 0xFFF;
const SUBTITLE_SHOWN: u32 = 1 << 31;
const SECONDARY_AUDIO_SHOWN: u32 = 1 << 30;
const SECONDARY_VIDEO_SHOWN: u32 = 1 << 31;

/// How streams are chosen when a playlist starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DefaultStreams {
    /// By the language registers; for playback without menus.
    #[default]
    ByLanguage,
    /// Keep what the registers hold as long as it exists; for playback under
    /// menus, which make the choice themselves.
    Keep,
}

/// The current choice, as zero-based indexes into the play item's stream
/// table. `None` means no such stream exists or it is switched off.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamSelection {
    pub audio: Option<usize>,
    pub subtitle: Option<usize>,
    pub secondary_audio: Option<usize>,
    pub secondary_video: Option<usize>,
    pub ig: Option<usize>,
}

impl StreamSelection {
    pub(crate) fn read(registers: &dyn PlayerRegisters, streams: &MplsStreams) -> Self {
        let subtitle = registers.read(Psr::SUBTITLE_STREAM);
        let secondary = registers.read(Psr::SECONDARY_STREAMS);
        Self {
            audio: index(registers.read(Psr::AUDIO_STREAM), &streams.audio),
            subtitle: index(subtitle & SUBTITLE_NUMBER, &streams.pg)
                .filter(|_| subtitle & SUBTITLE_SHOWN != 0),
            secondary_audio: index(secondary & 0xFF, &streams.secondary_audio)
                .filter(|_| secondary & SECONDARY_AUDIO_SHOWN != 0),
            secondary_video: index(secondary >> 8 & 0xFF, &streams.secondary_video)
                .filter(|_| secondary & SECONDARY_VIDEO_SHOWN != 0),
            ig: index(registers.read(Psr::IG_STREAM), &streams.ig),
        }
    }
}

/// Replace selections that `streams` cannot satisfy, or all of them when
/// `by_language` is set.
pub(crate) fn choose_defaults(
    registers: &dyn PlayerRegisters,
    streams: &MplsStreams,
    by_language: bool,
) {
    let audio = index(registers.read(Psr::AUDIO_STREAM), &streams.audio).filter(|_| !by_language);
    let audio = audio.or_else(|| {
        let preferred = find_language(&streams.audio, registers.read(Psr::AUDIO_LANGUAGE));
        let chosen = preferred.or((!streams.audio.is_empty()).then_some(0));
        if let Some(chosen) = chosen {
            registers.write(Psr::AUDIO_STREAM, chosen as u32 + 1);
        }
        chosen
    });
    let subtitle = registers.read(Psr::SUBTITLE_STREAM) & SUBTITLE_NUMBER;
    let keep = !by_language && index(subtitle, &streams.pg).is_some();
    if !keep && !streams.pg.is_empty() {
        let preferred = find_language(&streams.pg, registers.read(Psr::SUBTITLE_LANGUAGE));
        let chosen = preferred.unwrap_or(0);
        // Subtitles in the language being spoken are not wanted by default.
        let spoken =
            audio.is_some_and(|a| language(&streams.audio[a]) == language(&streams.pg[chosen]));
        select_subtitle(registers, chosen, preferred.is_some() && !spoken);
    }
    if !streams.ig.is_empty() && index(registers.read(Psr::IG_STREAM), &streams.ig).is_none() {
        registers.write(Psr::IG_STREAM, 1);
    }
}

pub(crate) fn select_audio(registers: &dyn PlayerRegisters, index: usize) {
    registers.write(Psr::AUDIO_STREAM, index as u32 + 1);
}

pub(crate) fn select_subtitle(registers: &dyn PlayerRegisters, index: usize, shown: bool) {
    let flag = if shown { SUBTITLE_SHOWN } else { 0 };
    registers.update(
        Psr::SUBTITLE_STREAM,
        (index as u32 + 1) | flag,
        SUBTITLE_NUMBER | SUBTITLE_SHOWN,
    );
}

pub(crate) fn hide_subtitles(registers: &dyn PlayerRegisters) {
    registers.update(Psr::SUBTITLE_STREAM, 0, SUBTITLE_SHOWN);
}

/// Registers number streams from one.
fn index(number: u32, streams: &[MplsStream]) -> Option<usize> {
    let index = (number as usize).checked_sub(1)?;
    (index < streams.len()).then_some(index)
}

fn find_language(streams: &[MplsStream], wanted: u32) -> Option<usize> {
    streams.iter().position(|s| language(s) == wanted)
}

fn language(stream: &MplsStream) -> u32 {
    stream
        .attributes
        .lang
        .bytes()
        .fold(0, |code, byte| code << 8 | u32::from(byte))
}
