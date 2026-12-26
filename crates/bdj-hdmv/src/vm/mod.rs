//! The HDMV virtual machine. One program runs at a time: a movie object, or a button's command list
//! while its movie object waits on a playlist. [`HdmvVm::poll`] runs to the next event.
//!
//! Behaviour follows libbluray's VM, checked by `tools/hdmv-diff`, except that:
//! - RESUME continues at the command after the CALL. libbluray skips one more.
//! - The navigation timer works. libbluray only stores it.

mod boot;
mod event;
mod flow;
pub mod insn;
mod set;
mod system;

use std::collections::VecDeque;
use std::sync::Arc;

use bdj_disc::bdmv::{HdmvCommand, IndexFile, MovieObject, MovieObjectFile};

use crate::registers::{psr, RegisterFile};

pub use boot::{boot, HdmvBootEntry, HdmvBootOutcome};
pub use event::{ButtonPage, HdmvEvent, HdmvRunOutcome, HdmvTrace, HdmvVmError};

const PLAYER_STATUS: u32 = 0x8000_0000;
const MAX_STEPS: u64 = 1_000_000;
const TICKS_PER_SECOND: i64 = 90_000;

#[derive(Debug, Clone)]
enum Program {
    Movie(usize),
    Buttons(Arc<[HdmvCommand]>),
}

#[derive(Debug, Clone)]
struct Running {
    program: Program,
    pc: usize,
}

/// A movie object parked at the command that suspended it.
#[derive(Debug, Clone, Copy)]
struct Parked {
    object: usize,
    pc: usize,
}

/// Where execution goes after a command.
enum Flow {
    Next,
    SkipNext,
    Goto(usize),
    EndProgram,
    /// The command replaced or parked the running program.
    Switched,
}

#[derive(Debug, Clone, Copy)]
struct NavTimer {
    object: u32,
    deadline: i64,
}

#[derive(Debug, Default)]
struct Recording {
    trace: Vec<HdmvTrace>,
    events: Vec<HdmvEvent>,
}

#[derive(Debug)]
pub struct HdmvVm {
    index: IndexFile,
    movie: MovieObjectFile,
    regs: RegisterFile,
    running: Option<Running>,
    /// Waiting for its playlist to finish.
    playing: Option<Parked>,
    /// Suspended by a call, until RESUME.
    suspended: Option<Parked>,
    queue: VecDeque<HdmvEvent>,
    unsupported: Option<HdmvVmError>,
    nav_timer: Option<NavTimer>,
    now: i64,
    rand: u64,
    steps: u64,
    /// Steps since the host last started or resumed a program.
    burst: u64,
    recording: Option<Recording>,
    crit: Vec<String>,
}

impl HdmvVm {
    pub fn new(index: IndexFile, movie: MovieObjectFile) -> Self {
        Self::with_registers(index, movie, RegisterFile::new())
    }

    /// Runs on registers that others share.
    pub fn with_registers(index: IndexFile, movie: MovieObjectFile, regs: RegisterFile) -> Self {
        Self {
            index,
            movie,
            regs,
            running: None,
            playing: None,
            suspended: None,
            queue: VecDeque::new(),
            unsupported: None,
            nav_timer: None,
            now: 0,
            rand: 1,
            steps: 0,
            burst: 0,
            recording: None,
            crit: Vec::new(),
        }
    }

    /// Seeds RND. Without this the sequence is the same on every run.
    pub fn seed_random(&mut self, seed: u64) {
        self.rand = seed;
    }

    /// Keeps a trace and an event history from now on. Both grow without bound.
    pub fn record(&mut self) {
        self.recording = Some(Recording::default());
    }

    pub fn trace(&self) -> &[HdmvTrace] {
        self.recording.as_ref().map_or(&[], |r| &r.trace)
    }

    pub fn events(&self) -> &[HdmvEvent] {
        self.recording.as_ref().map_or(&[], |r| &r.events)
    }

    /// Tolerated anomalies such as invalid registers or jump targets.
    pub fn crit(&self) -> &[String] {
        &self.crit
    }

    pub fn take_crit(&mut self) -> Vec<String> {
        std::mem::take(&mut self.crit)
    }

    /// Commands executed so far.
    pub fn steps(&self) -> u64 {
        self.steps
    }

    pub fn registers(&self) -> &RegisterFile {
        &self.regs
    }

    pub fn registers_mut(&mut self) -> &mut RegisterFile {
        &mut self.regs
    }

    pub fn psr(&self, num: u32) -> u32 {
        self.regs.psr_read(num)
    }

    pub fn gpr(&self, num: u32) -> u32 {
        self.regs.gpr_read(num)
    }

    /// Whether a program is executing (not parked behind a playlist).
    pub fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// Whether a movie object is waiting for its playlist to finish.
    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    /// The movie object whose UO flags currently apply.
    pub fn current_object(&self) -> Option<&MovieObject> {
        let id = match &self.running {
            Some(Running { program: Program::Movie(id), .. }) => Some(*id),
            _ => self.playing.or(self.suspended).map(|p| p.object),
        };
        id.map(|id| &self.movie.objects[id])
    }

    /// Advances the clock and fires an expired navigation timer.
    pub fn tick(&mut self, now: i64) {
        self.now = now;
        let Some(timer) = self.nav_timer else { return };
        let left = timer.deadline - now;
        if left > 0 {
            let seconds = (left + TICKS_PER_SECOND - 1) / TICKS_PER_SECOND;
            self.regs.psr_write(psr::NAV_TIMER, seconds as u32);
        } else {
            self.cancel_nav_timer();
            self.burst = 0;
            self.jump_object(timer.object);
        }
    }

    fn cancel_nav_timer(&mut self) {
        self.nav_timer = None;
        self.regs.psr_write(psr::NAV_TIMER, 0);
    }

    /// Starts a button's commands. Refused while another program is running.
    pub fn run_buttons(&mut self, commands: Arc<[HdmvCommand]>) -> bool {
        if self.running.is_some() {
            return false;
        }
        self.burst = 0;
        self.running = Some(Running { program: Program::Buttons(commands), pc: 0 });
        true
    }

    /// Continues the movie object after its playlist ended.
    pub fn resume_after_playlist(&mut self) -> Result<(), HdmvVmError> {
        let parked = self.playing.take().ok_or(HdmvVmError::NotPlayingPlaylist)?;
        self.burst = 0;
        self.running = Some(Running { program: Program::Movie(parked.object), pc: parked.pc + 1 });
        Ok(())
    }

    /// Runs to the next event. `None` means nothing is left to execute until
    /// the host resumes or starts something.
    pub fn poll(&mut self) -> Result<Option<HdmvEvent>, HdmvVmError> {
        loop {
            if let Some(event) = self.queue.pop_front() {
                if let Some(rec) = &mut self.recording {
                    rec.events.push(event.clone());
                }
                return Ok(Some(event));
            }
            let Some(running) = &self.running else { return Ok(None) };
            let Some(cmd) = self.fetch(running) else {
                let end = match running.program {
                    Program::Movie(_) => HdmvEvent::End,
                    Program::Buttons(_) => HdmvEvent::ButtonEnd,
                };
                self.running = None;
                self.queue.push_back(end);
                continue;
            };
            if self.burst >= MAX_STEPS {
                self.running = None;
                return Err(HdmvVmError::InfiniteProgram { steps: MAX_STEPS });
            }
            self.burst += 1;
            self.steps += 1;
            self.step(&cmd);
            if let Some(error) = self.unsupported.take() {
                return Err(error);
            }
        }
    }

    /// Runs until a BD-J landing, a playlist or the end of the object.
    pub fn run(&mut self) -> Result<HdmvRunOutcome, HdmvVmError> {
        if self.running.is_none() && self.queue.is_empty() {
            return Err(HdmvVmError::NoObjectSelected);
        }
        while let Some(event) = self.poll()? {
            match event {
                HdmvEvent::LandedBdjo { title, bdjo_name } => {
                    return Ok(HdmvRunOutcome::LandedBdjo { title, bdjo_name })
                }
                HdmvEvent::PlayPl { pl_ref, .. } => {
                    return Ok(HdmvRunOutcome::SuspendedAtPlaylist { pl_ref })
                }
                HdmvEvent::ResumePlaylist => {
                    let pl_ref = self.psr(psr::PLAYLIST);
                    return Ok(HdmvRunOutcome::SuspendedAtPlaylist { pl_ref });
                }
                _ => {}
            }
        }
        Ok(HdmvRunOutcome::Terminated)
    }

    fn fetch(&self, running: &Running) -> Option<HdmvCommand> {
        let commands = match &running.program {
            Program::Movie(id) => &self.movie.objects[*id].commands[..],
            Program::Buttons(commands) => commands,
        };
        commands.get(running.pc).copied()
    }

    fn step(&mut self, cmd: &HdmvCommand) {
        let (dst, src) = self.operands(cmd);
        let (object, pc) = self.location();
        self.record_trace(HdmvTrace::Step { object, pc, dst: cmd.dst, src: cmd.src });

        let flow = match cmd.group {
            insn::GROUP_BRANCH => self.exec_branch(cmd, dst, src),
            insn::GROUP_COMPARE => self.exec_compare(cmd, dst, src),
            insn::GROUP_SET if cmd.subgroup == insn::SET_SET => self.exec_set(cmd, dst, src),
            insn::GROUP_SET if cmd.subgroup == insn::SET_SYSTEM => self.exec_system(cmd, dst, src),
            insn::GROUP_SET => self.reject(cmd, cmd.set),
            _ => self.reject(cmd, 0),
        };
        let Some(running) = &mut self.running else { return };
        match flow {
            Flow::Next => running.pc += 1,
            Flow::SkipNext => running.pc += 2,
            Flow::Goto(pc) => running.pc = pc,
            Flow::EndProgram => running.pc = usize::MAX,
            Flow::Switched => {}
        }
    }

    fn location(&self) -> (Option<usize>, usize) {
        match &self.running {
            Some(Running { program: Program::Movie(id), pc }) => (Some(*id), *pc),
            Some(Running { pc, .. }) => (None, *pc),
            None => (None, 0),
        }
    }

    fn in_buttons(&self) -> bool {
        matches!(&self.running, Some(Running { program: Program::Buttons(_), .. }))
    }

    fn reject(&mut self, cmd: &HdmvCommand, opt: u8) -> Flow {
        let (object, pc) = self.location();
        self.unsupported = Some(HdmvVmError::UnsupportedCommand {
            group: cmd.group,
            subgroup: cmd.subgroup,
            opt,
            object,
            pc,
        });
        Flow::Next
    }

    fn record_trace(&mut self, entry: HdmvTrace) {
        if let Some(rec) = &mut self.recording {
            rec.trace.push(entry);
        }
    }

    fn complain(&mut self, message: impl Into<String>) {
        self.crit.push(message.into());
    }

    fn operands(&mut self, cmd: &HdmvCommand) -> (u32, u32) {
        let dst = if cmd.operand_count > 0 { self.operand(cmd, cmd.dst_is_value, cmd.dst) } else { 0 };
        let src = if cmd.operand_count > 1 { self.operand(cmd, cmd.src_is_value, cmd.src) } else { 0 };
        (dst, src)
    }

    fn operand(&mut self, cmd: &HdmvCommand, immediate: bool, word: u32) -> u32 {
        if immediate {
            return word;
        }
        if cmd.group == insn::GROUP_SET && cmd.subgroup == insn::SET_SYSTEM {
            match cmd.set {
                insn::SET_STREAM | insn::SET_SEC_STREAM => return self.stream_operand(word),
                insn::SET_BUTTON_PAGE => {
                    return (word & 0xc000_0000) | (self.gpr(word & 0xfff) & 0x3fff_ffff)
                }
                _ => {}
            }
        }
        self.load(word)
    }

    /// Two GPR numbers and their flags packed into one operand word.
    fn stream_operand(&self, word: u32) -> u32 {
        let low = self.gpr(word & 0xfff) & 0xfff;
        let high = self.gpr(word >> 16 & 0xfff) & 0xfff;
        (word & 0xf000_f000) | high << 16 | low
    }

    fn load(&mut self, reg: u32) -> u32 {
        if !names_register(reg) {
            self.complain(format!("read of invalid register 0x{reg:x}"));
            0
        } else if reg & PLAYER_STATUS != 0 {
            self.psr(reg & 0x7f)
        } else {
            self.gpr(reg)
        }
    }

    fn store(&mut self, reg: u32, value: u32) {
        if !names_register(reg) {
            self.complain(format!("store to invalid register 0x{reg:x}"));
        } else if reg & PLAYER_STATUS != 0 {
            self.complain("store to a PSR is not allowed");
        } else {
            self.regs.gpr_write(reg, value);
        }
    }
}

fn names_register(reg: u32) -> bool {
    if reg & PLAYER_STATUS != 0 {
        reg & !(PLAYER_STATUS | 0x7f) == 0
    } else {
        reg <= 0xfff
    }
}
