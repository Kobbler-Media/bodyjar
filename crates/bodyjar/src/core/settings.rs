//! The host's choices: streams, angle and decoding.

use std::sync::Arc;

use bdj_disc::SoundEffect;
use bdj_hdmv::registers::psr;

use super::Core;
use crate::error::Result;
use crate::uo::{Restriction, UserOperation};

const SUBTITLE_SHOWN: u32 = 1 << 31;
const SUBTITLE_NUMBER: u32 = 0xfff;

impl Core {
    /// Sets registers on the user's behalf.
    pub fn write_register(&mut self, num: u32, value: u32, mask: u32) {
        self.registers.psr_update(num, value, mask);
        self.publish_writes();
    }

    /// `stream` counts from one.
    pub fn select_audio(&mut self, stream: u32) -> Result<()> {
        self.check(UserOperation::AudioChange, Restriction::Compliant)?;
        self.write_register(psr::PRIMARY_AUDIO, stream, 0xff);
        Ok(())
    }

    pub fn select_subtitle(&mut self, stream: u32, show: bool) -> Result<()> {
        self.check(UserOperation::SubtitleChange, Restriction::Compliant)?;
        self.check(UserOperation::ShowSubtitles, Restriction::Compliant)?;
        let shown = if show { SUBTITLE_SHOWN } else { 0 };
        let bits = SUBTITLE_SHOWN | SUBTITLE_NUMBER;
        self.write_register(psr::PG_STREAM, stream & SUBTITLE_NUMBER | shown, bits);
        Ok(())
    }

    /// Counts from zero.
    pub fn set_angle(&mut self, angle: u8) -> Result<()> {
        self.jump(|r| r.set_angle(angle))
    }

    /// Changes angle where the disc allows it without a break.
    pub fn set_angle_seamlessly(&mut self, angle: u8) -> Result<()> {
        self.jump(|r| r.set_angle_seamlessly(angle))
    }

    pub fn decode_subtitles(&mut self, decode: bool) {
        self.decode_subtitles = decode;
        self.follow_streams();
    }

    pub fn sounds(&mut self) -> Arc<Vec<SoundEffect>> {
        let load = || {
            let sounds = SoundEffect::load(&**self.disc.files());
            Arc::new(sounds.map_err(|e| self.log.error(format!("sound.bdmv: {e}"))).unwrap_or_default())
        };
        if self.sounds.is_none() {
            self.sounds = Some(load());
        }
        self.sounds.clone().unwrap_or_default()
    }
}
