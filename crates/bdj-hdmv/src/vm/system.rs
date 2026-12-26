//! SETSYSTEM commands: streams, navigation timer, buttons, stills, output mode.

use bdj_disc::bdmv::HdmvCommand;

use super::{insn, ButtonPage, Flow, HdmvEvent, HdmvVm, NavTimer, TICKS_PER_SECOND};
use crate::registers::psr;

const SET: u32 = 0x8000_0000;
const MAX_NAV_TIMER_SECONDS: u32 = 300;
/// PSR31 bits a 3D-capable (profile 5) player reports.
const PROFILE_5: u32 = 0x13_0240;

impl HdmvVm {
    pub(super) fn exec_system(&mut self, cmd: &HdmvCommand, dst: u32, src: u32) -> Flow {
        match cmd.set {
            insn::SET_STREAM => self.set_stream(dst, src),
            insn::SET_SEC_STREAM => self.set_secondary_stream(dst, src),
            insn::SET_NV_TIMER => self.set_nav_timer(dst & 0xffff, src & 0xffff),
            insn::SET_BUTTON_PAGE => return self.set_button_page(dst, src),
            insn::ENABLE_BUTTON => self.button_event(HdmvEvent::EnableButton(dst as u16)),
            insn::DISABLE_BUTTON => self.button_event(HdmvEvent::DisableButton(dst as u16)),
            insn::POPUP_OFF => self.button_event(HdmvEvent::PopupOff),
            insn::STILL_ON => self.button_event(HdmvEvent::Still(true)),
            insn::STILL_OFF => self.button_event(HdmvEvent::Still(false)),
            insn::SET_OUTPUT_MODE => self.set_output_mode(dst),
            insn::SET_STREAM_SS => {
                if self.psr(psr::STEREO_STATUS) & 1 != 0 {
                    self.complain("SET_STREAM_SS is not implemented for 3D output");
                }
            }
            insn::SET_PSR103 => self.regs.psr_write(103, dst),
            other => return self.reject(cmd, other),
        }
        Flow::Next
    }

    /// These commands only have a meaning inside a menu; movie objects that
    /// contain them are skipped over.
    fn button_event(&mut self, event: HdmvEvent) {
        if self.in_buttons() {
            self.queue.push_back(event);
        }
    }

    fn set_stream(&mut self, dst: u32, src: u32) {
        if dst & SET != 0 {
            self.regs.psr_write(psr::PRIMARY_AUDIO, dst >> 16 & 0xfff);
        }
        if src & SET != 0 {
            self.regs.psr_write(psr::IG_STREAM, src >> 16 & 0xff);
        }
        if src & 0x8000 != 0 {
            self.regs.psr_write(psr::ANGLE, src & 0xff);
        }
        let mut pg = self.psr(psr::PG_STREAM);
        if dst & 0x8000 != 0 {
            pg = replace(pg, 0xfff, dst);
        }
        pg = replace(pg, SET, dst << 17);
        self.regs.psr_write(psr::PG_STREAM, pg);
    }

    fn set_secondary_stream(&mut self, dst: u32, src: u32) {
        let mut streams = self.psr(psr::SECONDARY_STREAMS);
        if dst & SET != 0 {
            streams = replace(streams, 0xff00, dst << 8);
        }
        if dst & 0x0080_0000 != 0 {
            streams = replace(streams, 0x0f00_0000, dst << 8);
        }
        if src & SET != 0 {
            streams = replace(streams, 0xff, src >> 16);
        }
        streams = replace(streams, SET, dst << 1);
        streams = replace(streams, 0x4000_0000, src);
        self.regs.psr_write(psr::SECONDARY_STREAMS, streams);

        let mut pg = self.psr(psr::PG_STREAM);
        if src & 0x8000 != 0 {
            pg = replace(pg, 0x0fff_0000, src << 16);
        }
        pg = replace(pg, 0xc000_0000, src << 17);
        self.regs.psr_write(psr::PG_STREAM, pg);
    }

    fn set_nav_timer(&mut self, object: u32, seconds: u32) {
        if seconds == 0 {
            self.cancel_nav_timer();
        } else if object as usize >= self.movie.objects.len() {
            self.complain(format!("navigation timer for invalid object {object}"));
        } else if seconds > MAX_NAV_TIMER_SECONDS {
            self.complain(format!("invalid navigation timeout of {seconds} s"));
        } else {
            let deadline = self.now + i64::from(seconds) * TICKS_PER_SECOND;
            self.nav_timer = Some(NavTimer { object, deadline });
            self.regs.psr_write(psr::NAV_TIMER, seconds);
        }
    }

    fn set_button_page(&mut self, dst: u32, src: u32) -> Flow {
        let page = ButtonPage {
            page: (src & SET != 0).then_some(src as u8),
            button: (dst & SET != 0).then_some(dst as u16),
            skip_out_effects: src & 0x4000_0000 != 0,
        };
        if self.in_buttons() {
            self.queue.push_back(HdmvEvent::SetButtonPage(page));
            return Flow::EndProgram;
        }
        if let Some(button) = page.button {
            self.regs.psr_write(psr::SELECTED_BUTTON, button.into());
        }
        if let Some(page) = page.page {
            self.regs.psr_write(psr::MENU_PAGE, page.into());
        }
        Flow::Next
    }

    fn set_output_mode(&mut self, dst: u32) {
        if self.psr(psr::PROFILE) & PROFILE_5 == PROFILE_5 {
            let status = replace(self.psr(psr::STEREO_STATUS), 1, dst);
            self.regs.psr_write(psr::STEREO_STATUS, status);
        }
    }
}

fn replace(value: u32, mask: u32, with: u32) -> u32 {
    (value & !mask) | (with & mask)
}
