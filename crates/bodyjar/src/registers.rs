//! The register file as the playlist reader sees it.

use bdj_player::{PlayerRegisters, Psr};

pub use bdj_hdmv::registers::RegisterFile;

pub(crate) struct ReaderRegisters(pub RegisterFile);

impl PlayerRegisters for ReaderRegisters {
    fn read(&self, psr: Psr) -> u32 {
        self.0.psr_read(psr.0.into())
    }

    fn update(&self, psr: Psr, value: u32, mask: u32) {
        self.0.psr_update(psr.0.into(), value, mask);
    }
}
