//! Branch commands, title and object selection, call/resume.

use bdj_disc::bdmv::{HdmvCommand, ObjectRef};

use super::{insn, Flow, HdmvEvent, HdmvTrace, HdmvVm, HdmvVmError, Parked, Program, Running};
use crate::registers::psr;

const TOP_MENU: u32 = 0;
const FIRST_PLAY: u32 = 0xffff;

impl HdmvVm {
    pub fn have_first_play(&self) -> bool {
        !is_empty(&self.index.first_play.object)
    }

    pub fn have_top_menu(&self) -> bool {
        !is_empty(&self.index.top_menu.object)
    }

    pub fn enter_first_play(&mut self) -> Result<(), HdmvVmError> {
        self.enter_title(FIRST_PLAY)
    }

    pub fn enter_top_menu(&mut self) -> Result<(), HdmvVmError> {
        self.enter_title(TOP_MENU)
    }

    /// Starts a title from outside the VM: 0 is the top menu, 0xffff first
    /// play. A suspended object stays available to RESUME.
    pub fn enter_title(&mut self, title: u32) -> Result<(), HdmvVmError> {
        if !self.is_valid_title(title) {
            return Err(match title {
                TOP_MENU => HdmvVmError::MissingTopMenu,
                FIRST_PLAY => HdmvVmError::MissingFirstPlay,
                _ => HdmvVmError::MissingTitle { title },
            });
        }
        self.burst = 0;
        self.select_title(title);
        Ok(())
    }

    /// Suspends the playing object for a menu call, or drops it when the
    /// object does not intend to be resumed.
    pub fn suspend_playlist(&mut self) {
        let Some(parked) = self.playing.take() else { return };
        if self.movie.objects[parked.object].resume_intention_flag {
            self.suspended = Some(parked);
            self.regs.back_up();
        }
    }

    pub(super) fn exec_branch(&mut self, cmd: &HdmvCommand, dst: u32, src: u32) -> Flow {
        if cmd.operand_count > 1 && cmd.subgroup != insn::BRANCH_PLAY {
            self.complain("too many operands in a GOTO/JUMP command");
        }
        match (cmd.subgroup, cmd.branch) {
            (insn::BRANCH_GOTO, insn::NOP) => Flow::Next,
            (insn::BRANCH_GOTO, insn::GOTO) => Flow::Goto(dst as usize),
            (insn::BRANCH_GOTO, insn::BREAK) => Flow::EndProgram,
            (insn::BRANCH_JUMP, insn::JUMP_OBJECT) => switched(self.jump_object(dst)),
            (insn::BRANCH_JUMP, insn::JUMP_TITLE) => switched(self.jump_title(dst)),
            (insn::BRANCH_JUMP, insn::CALL_OBJECT) => switched(self.call_object(dst)),
            (insn::BRANCH_JUMP, insn::CALL_TITLE) => switched(self.call_title(dst)),
            (insn::BRANCH_JUMP, insn::RESUME) => switched(self.resume_object()),
            (insn::BRANCH_PLAY, insn::PLAY_PL) => self.play(dst, None, None),
            (insn::BRANCH_PLAY, insn::PLAY_PL_PI) => self.play(dst, Some(src), None),
            (insn::BRANCH_PLAY, insn::PLAY_PL_PM) => self.play(dst, None, Some(src)),
            (insn::BRANCH_PLAY, insn::LINK_PI) => self.link(HdmvEvent::LinkPlayItem(dst)),
            (insn::BRANCH_PLAY, insn::LINK_MK) => self.link(HdmvEvent::LinkMark(dst)),
            (insn::BRANCH_PLAY, insn::TERMINATE_PL) => self.terminate_playlist(),
            _ => self.reject(cmd, cmd.branch),
        }
    }

    pub(super) fn exec_compare(&mut self, cmd: &HdmvCommand, dst: u32, src: u32) -> Flow {
        if cmd.operand_count < 2 {
            self.complain("missing operand in a compare command");
        }
        let holds = match cmd.compare {
            insn::BC => src & !dst == 0,
            insn::EQ => dst == src,
            insn::NE => dst != src,
            insn::GE => dst >= src,
            insn::GT => dst > src,
            insn::LE => dst <= src,
            insn::LT => dst < src,
            other => return self.reject(cmd, other),
        };
        if holds { Flow::Next } else { Flow::SkipNext }
    }

    fn is_valid_title(&self, title: u32) -> bool {
        match title {
            TOP_MENU => self.have_top_menu(),
            FIRST_PLAY => self.have_first_play(),
            _ => title as usize <= self.index.titles.len(),
        }
    }

    fn select_title(&mut self, title: u32) {
        self.record_trace(HdmvTrace::WritePsr { reg: psr::TITLE, value: title });
        self.regs.psr_write(psr::TITLE, title);
        let object = match title {
            TOP_MENU => &self.index.top_menu.object,
            FIRST_PLAY => &self.index.first_play.object,
            _ => &self.index.titles[title as usize - 1].object,
        };
        match object {
            ObjectRef::Hdmv(h) => {
                if !self.jump_object(h.object_id.into()) {
                    self.running = None;
                    self.playing = None;
                    self.queue.push_back(HdmvEvent::End);
                }
            }
            ObjectRef::Bdj(b) => {
                let bdjo_name = b.name.clone();
                self.running = None;
                self.playing = None;
                self.cancel_nav_timer();
                self.queue.push_back(HdmvEvent::LandedBdjo { title, bdjo_name });
            }
        }
    }

    pub(super) fn jump_object(&mut self, object: u32) -> bool {
        if object as usize >= self.movie.objects.len() {
            self.complain(format!("jump to invalid object {object}"));
            return false;
        }
        self.record_trace(HdmvTrace::JumpObject { object });
        self.queue.push_back(HdmvEvent::JumpObject { object });
        self.playing = None;
        self.running = Some(Running { program: Program::Movie(object as usize), pc: 0 });
        true
    }

    fn jump_title(&mut self, title: u32) -> bool {
        if !self.is_valid_title(title) {
            self.complain(format!("jump to invalid title {title}"));
            return false;
        }
        self.record_trace(HdmvTrace::JumpTitle { title });
        self.queue.push_back(HdmvEvent::JumpTitle { title });
        self.suspended = None;
        self.playing = None;
        self.regs.clear_backups();
        self.select_title(title);
        true
    }

    fn call_object(&mut self, object: u32) -> bool {
        if object as usize >= self.movie.objects.len() {
            self.complain(format!("call of invalid object {object}"));
            return false;
        }
        self.record_trace(HdmvTrace::CallObject { object });
        self.queue.push_back(HdmvEvent::CallObject { object });
        self.suspend_for_call();
        self.jump_object(object)
    }

    fn call_title(&mut self, title: u32) -> bool {
        if !self.is_valid_title(title) {
            self.complain(format!("call of invalid title {title}"));
            return false;
        }
        self.record_trace(HdmvTrace::CallTitle { title });
        self.queue.push_back(HdmvEvent::CallTitle { title });
        self.suspend_for_call();
        self.select_title(title);
        true
    }

    /// A call from a button suspends the object that is playing the menu. An
    /// object already suspended is discarded.
    fn suspend_for_call(&mut self) {
        self.regs.back_up();
        let caller = match &self.running {
            Some(Running { program: Program::Movie(object), pc }) => {
                Some(Parked { object: *object, pc: *pc })
            }
            _ => self.playing.take(),
        };
        if caller.is_none() {
            self.complain("call from a button without a playing object");
            return;
        }
        self.suspended = caller;
    }

    fn resume_object(&mut self) -> bool {
        let Some(parked) = self.suspended.take() else {
            self.complain("resume without a suspended object");
            return false;
        };
        self.regs.restore();
        let at = self.movie.objects[parked.object].commands.get(parked.pc);
        if at.is_some_and(is_play_command) {
            self.running = None;
            self.playing = Some(parked);
            self.queue.push_back(HdmvEvent::ResumePlaylist);
        } else {
            self.playing = None;
            self.running =
                Some(Running { program: Program::Movie(parked.object), pc: parked.pc + 1 });
            self.queue.push_back(HdmvEvent::Resume);
        }
        true
    }

    fn play(&mut self, pl_ref: u32, playitem: Option<u32>, mark: Option<u32>) -> Flow {
        let Some(Running { program: Program::Movie(object), pc }) = self.running else {
            self.complain(format!("button tried to play playlist {pl_ref}"));
            return Flow::Next;
        };
        self.running = None;
        self.playing = Some(Parked { object, pc });
        self.queue.push_back(HdmvEvent::PlayPl { pl_ref, playitem, mark });
        Flow::Switched
    }

    fn link(&mut self, event: HdmvEvent) -> Flow {
        if !self.in_buttons() {
            self.complain("link command in a movie object");
            return Flow::Next;
        }
        self.queue.push_back(event);
        Flow::EndProgram
    }

    fn terminate_playlist(&mut self) -> Flow {
        if !self.in_buttons() {
            self.complain("TERMINATE_PL in a movie object");
            return Flow::Next;
        }
        let Some(parked) = self.playing.take() else {
            self.complain("TERMINATE_PL without a playing object");
            return Flow::Next;
        };
        self.queue.push_back(HdmvEvent::TerminatePlaylist);
        self.running =
            Some(Running { program: Program::Movie(parked.object), pc: parked.pc + 1 });
        Flow::Switched
    }
}

fn switched(done: bool) -> Flow {
    if done { Flow::Switched } else { Flow::Next }
}

fn is_play_command(cmd: &HdmvCommand) -> bool {
    cmd.group == insn::GROUP_BRANCH
        && cmd.subgroup == insn::BRANCH_PLAY
        && matches!(cmd.branch, insn::PLAY_PL | insn::PLAY_PL_PI | insn::PLAY_PL_PM)
}

/// `index.bdmv` marks an absent entry with HDMV object 0xffff.
fn is_empty(object: &ObjectRef) -> bool {
    matches!(object, ObjectRef::Hdmv(h) if h.object_id == 0xffff)
}
