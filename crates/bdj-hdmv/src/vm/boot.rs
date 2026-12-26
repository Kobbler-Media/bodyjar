//! One-shot boot: run the disc's entry object to its first handoff.

use bdj_disc::bdmv::{IndexFile, MovieObjectFile};

use super::{HdmvEvent, HdmvRunOutcome, HdmvTrace, HdmvVm, HdmvVmError};
use crate::registers::psr;

/// Which index entry to boot from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HdmvBootEntry {
    FirstPlay,
    TopMenu,
}

/// How a boot ended, with everything it did on the way.
#[derive(Debug, Clone)]
pub struct HdmvBootOutcome {
    pub outcome: HdmvRunOutcome,
    pub steps: u64,
    /// The title number the boot settled on.
    pub psr4: u32,
    pub trace: Vec<HdmvTrace>,
    pub events: Vec<HdmvEvent>,
    pub crit: Vec<String>,
}

/// Runs the entry object until it reaches a BD-J title, a playlist or its end.
pub fn boot(
    entry: HdmvBootEntry,
    index: &IndexFile,
    movie: &MovieObjectFile,
) -> Result<HdmvBootOutcome, HdmvVmError> {
    let mut vm = HdmvVm::new(index.clone(), movie.clone());
    vm.record();
    match entry {
        HdmvBootEntry::FirstPlay => vm.enter_first_play()?,
        HdmvBootEntry::TopMenu => vm.enter_top_menu()?,
    }
    let outcome = vm.run()?;
    let recording = vm.recording.take().unwrap_or_default();
    Ok(HdmvBootOutcome {
        outcome,
        steps: vm.steps,
        psr4: vm.psr(psr::TITLE),
        trace: recording.trace,
        events: recording.events,
        crit: vm.crit,
    })
}
