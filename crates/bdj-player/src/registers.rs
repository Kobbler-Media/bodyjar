use std::sync::{Mutex, PoisonError};

/// A player status register number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Psr(pub u8);

impl Psr {
    pub const IG_STREAM: Psr = Psr(0);
    pub const AUDIO_STREAM: Psr = Psr(1);
    /// Subtitle number in the low 12 bits, shown when bit 31 is set.
    pub const SUBTITLE_STREAM: Psr = Psr(2);
    /// One-based.
    pub const ANGLE: Psr = Psr(3);
    /// One-based; `0xFFFF` when there is none.
    pub const CHAPTER: Psr = Psr(5);
    pub const PLAYLIST: Psr = Psr(6);
    pub const PLAY_ITEM: Psr = Psr(7);
    /// Clip time, 45 kHz.
    pub const TIME: Psr = Psr(8);
    /// Secondary audio in bits 0-7 (shown: bit 30), video in 8-15 (bit 31).
    pub const SECONDARY_STREAMS: Psr = Psr(14);
    pub const AUDIO_LANGUAGE: Psr = Psr(16);
    pub const SUBTITLE_LANGUAGE: Psr = Psr(17);
}

/// The player state shared between playback and whatever runs the menus. Rules about which
/// registers
/// a disc program may write belong to the menu side.
pub trait PlayerRegisters: Send + Sync {
    fn read(&self, psr: Psr) -> u32;

    /// Replace the bits selected by `mask`, atomically.
    fn update(&self, psr: Psr, value: u32, mask: u32);

    fn write(&self, psr: Psr, value: u32) {
        self.update(psr, value, u32::MAX);
    }
}

/// Registers for playback without menus, at their power-on values.
pub struct RegisterFile(Mutex<[u32; 256]>);

impl Default for RegisterFile {
    fn default() -> Self {
        let mut registers = [0; 256];
        for (psr, value) in [
            (Psr::IG_STREAM, 1),
            (Psr::AUDIO_STREAM, 0xFF),
            (Psr::SUBTITLE_STREAM, 0x0FFF_0FFF),
            (Psr::ANGLE, 1),
            (Psr::CHAPTER, 0xFFFF),
            (Psr::SECONDARY_STREAMS, 0xFFFF),
            (Psr::AUDIO_LANGUAGE, 0xFF_FFFF),
            (Psr::SUBTITLE_LANGUAGE, 0xFF_FFFF),
        ] {
            registers[usize::from(psr.0)] = value;
        }
        Self(Mutex::new(registers))
    }
}

impl PlayerRegisters for RegisterFile {
    fn read(&self, psr: Psr) -> u32 {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)[usize::from(psr.0)]
    }

    fn update(&self, psr: Psr, value: u32, mask: u32) {
        let mut registers = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let register = &mut registers[usize::from(psr.0)];
        *register = *register & !mask | value & mask;
    }
}
