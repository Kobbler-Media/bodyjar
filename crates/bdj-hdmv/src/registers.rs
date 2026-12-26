//! Player registers: 128 PSRs and 4096 GPRs.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub const PSR_COUNT: usize = 128;
pub const GPR_COUNT: usize = 4096;

/// PSR numbers the HDMV engine reads or writes.
pub mod psr {
    pub const IG_STREAM: u32 = 0;
    pub const PRIMARY_AUDIO: u32 = 1;
    pub const PG_STREAM: u32 = 2;
    pub const ANGLE: u32 = 3;
    pub const TITLE: u32 = 4;
    pub const CHAPTER: u32 = 5;
    pub const PLAYLIST: u32 = 6;
    pub const PLAY_ITEM: u32 = 7;
    /// Presentation time in 45 kHz ticks.
    pub const TIME: u32 = 8;
    /// Remaining navigation timer seconds.
    pub const NAV_TIMER: u32 = 9;
    pub const SELECTED_BUTTON: u32 = 10;
    pub const MENU_PAGE: u32 = 11;
    pub const SECONDARY_STREAMS: u32 = 14;
    pub const STEREO_STATUS: u32 = 22;
    pub const PROFILE: u32 = 31;
}

/// The power-on PSR values. PSR36-40 and PSR42-44 back up PSR4-8 and PSR10-12.
pub fn defaults() -> [u32; PSR_COUNT] {
    let mut t = [0u32; PSR_COUNT];
    t[0] = 1;
    t[1] = 0xff;
    t[2] = 0x0fff_0fff;
    t[3] = 1;
    t[4] = 0xffff;
    t[5] = 0xffff;
    t[10] = 0xffff;
    t[12] = 0xff;
    t[13] = 0xff;
    t[14] = 0xffff;
    t[15] = 0xaaaa; // surround support for every audio codec family
    t[16] = 0xff_ffff;
    t[17] = 0xff_ffff;
    t[18] = 0xff_ffff;
    t[19] = 0xffff;
    t[20] = 2; // region B
    t[29] = 0x03; // HD secondary video, 25/50 Hz
    t[30] = 0x1_ffff;
    t[31] = 0x0003_0200; // profile 2, version 2.0
    t[36] = 0xffff;
    t[37] = 0xffff;
    t[42] = 0xffff;
    t[44] = 0xff;
    t[48..=61].fill(u32::MAX);
    t
}

const BACKED_UP: [(usize, usize); 8] =
    [(4, 36), (5, 37), (6, 38), (7, 39), (8, 40), (10, 42), (11, 43), (12, 44)];

/// One PSR write, kept while [`RegisterFile::record_writes`] is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PsrWrite {
    pub num: u32,
    pub old: u32,
    pub new: u32,
    /// Written back from its backup when a menu or call returned.
    pub restored: bool,
}

/// The one set of player registers. Clones share it, so the HDMV engine, the
/// BD-J side and playback all see each other's writes.
#[derive(Clone, Debug)]
pub struct RegisterFile(Arc<Mutex<State>>);

#[derive(Debug)]
struct State {
    psr: [u32; PSR_COUNT],
    gpr: Box<[u32; GPR_COUNT]>,
    writes: Option<Vec<PsrWrite>>,
}

impl State {
    fn write(&mut self, num: usize, new: u32, restored: bool) {
        let old = std::mem::replace(&mut self.psr[num], new);
        if let Some(writes) = &mut self.writes {
            writes.push(PsrWrite { num: num as u32, old, new, restored });
        }
    }
}

impl RegisterFile {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(State {
            psr: defaults(),
            gpr: Box::new([0; GPR_COUNT]),
            writes: None,
        })))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// An independent copy.
    pub fn snapshot(&self) -> Self {
        let state = self.state();
        Self(Arc::new(Mutex::new(State {
            psr: state.psr,
            gpr: state.gpr.clone(),
            writes: None,
        })))
    }

    /// Keeps every PSR write from now on for [`Self::take_writes`].
    pub fn record_writes(&self) {
        self.state().writes.get_or_insert_default();
    }

    /// The PSR writes since the last call, oldest first.
    pub fn take_writes(&self) -> Vec<PsrWrite> {
        self.state().writes.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// Reads a PSR; out-of-range registers read as all ones.
    pub fn psr_read(&self, num: u32) -> u32 {
        self.state().psr.get(num as usize).copied().unwrap_or(u32::MAX)
    }

    /// Writes a PSR; out-of-range registers are ignored.
    pub fn psr_write(&self, num: u32, value: u32) {
        self.psr_update(num, value, u32::MAX);
    }

    /// Replaces the bits selected by `mask` in one step.
    pub fn psr_update(&self, num: u32, value: u32, mask: u32) {
        let mut state = self.state();
        if let Some(&old) = state.psr.get(num as usize) {
            state.write(num as usize, old & !mask | value & mask, false);
        }
    }

    /// Reads a GPR; out-of-range registers read as zero.
    pub fn gpr_read(&self, num: u32) -> u32 {
        self.state().gpr.get(num as usize).copied().unwrap_or(0)
    }

    /// Writes a GPR; out-of-range registers are ignored.
    pub fn gpr_write(&self, num: u32, value: u32) {
        if let Some(slot) = self.state().gpr.get_mut(num as usize) {
            *slot = value;
        }
    }

    /// Copies the playback position and menu PSRs into their backups.
    pub fn back_up(&self) {
        let mut state = self.state();
        for (live, backup) in BACKED_UP {
            state.psr[backup] = state.psr[live];
        }
    }

    /// Restores the backed-up PSRs and resets the backups.
    pub fn restore(&self) {
        {
            let mut state = self.state();
            for (live, backup) in BACKED_UP {
                let saved = state.psr[backup];
                state.write(live, saved, true);
            }
        }
        self.clear_backups();
    }

    /// Resets the backups to their power-on values.
    pub fn clear_backups(&self) {
        let initial = defaults();
        let mut state = self.state();
        for (_, backup) in BACKED_UP {
            state.psr[backup] = initial[backup];
        }
    }
}

impl Default for RegisterFile {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_restore_round_trip_and_reset_backups() {
        let regs = RegisterFile::new();
        for (live, _) in BACKED_UP {
            regs.psr_write(live as u32, 100 + live as u32);
        }
        regs.back_up();
        for (live, _) in BACKED_UP {
            regs.psr_write(live as u32, 1);
        }
        regs.restore();
        let initial = defaults();
        for (live, backup) in BACKED_UP {
            assert_eq!(regs.psr_read(live as u32), 100 + live as u32, "PSR{live}");
            assert_eq!(regs.psr_read(backup as u32), initial[backup], "backup PSR{backup}");
        }
    }

    #[test]
    fn resetting_backups_leaves_live_registers_alone() {
        let regs = RegisterFile::new();
        regs.psr_write(psr::PLAYLIST, 800);
        regs.back_up();
        regs.clear_backups();
        assert_eq!(regs.psr_read(psr::PLAYLIST), 800);
        assert_eq!(regs.psr_read(38), 0);
    }

    #[test]
    fn clones_share_and_snapshots_do_not() {
        let regs = RegisterFile::new();
        let (clone, snapshot) = (regs.clone(), regs.snapshot());
        clone.psr_write(psr::TITLE, 4);
        clone.gpr_write(9, 5);
        assert_eq!((regs.psr_read(psr::TITLE), regs.gpr_read(9)), (4, 5));
        assert_eq!((snapshot.psr_read(psr::TITLE), snapshot.gpr_read(9)), (0xffff, 0));
    }

    #[test]
    fn recorded_writes_tell_old_from_new_and_restores_from_writes() {
        let regs = RegisterFile::new();
        regs.psr_write(psr::TITLE, 1);
        assert_eq!(regs.take_writes(), [], "nothing is kept unless asked for");
        regs.record_writes();
        regs.psr_update(psr::PG_STREAM, 0x8000_0001, 0x8000_0fff);
        regs.back_up();
        regs.restore();
        let writes = regs.take_writes();
        let pg = PsrWrite { num: 2, old: 0x0fff_0fff, new: 0x8fff_0001, restored: false };
        assert_eq!(writes[0], pg);
        assert_eq!(writes[1], PsrWrite { num: 4, old: 1, new: 1, restored: true });
        assert_eq!(writes.len(), 1 + BACKED_UP.len());
        assert_eq!(regs.take_writes(), []);
    }

    #[test]
    fn out_of_range_access_is_harmless() {
        let regs = RegisterFile::new();
        regs.psr_write(PSR_COUNT as u32, 7);
        regs.gpr_write(GPR_COUNT as u32, 7);
        assert_eq!(regs.psr_read(PSR_COUNT as u32), u32::MAX);
        assert_eq!(regs.gpr_read(GPR_COUNT as u32), 0);
    }
}
