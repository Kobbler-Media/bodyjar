//! Menu changes requested by a running button program.

use super::{ActivationState, Menu};
use crate::ig::NO_BUTTON;
use crate::registers::{psr, RegisterFile};
use crate::vm::ButtonPage;

impl Menu {
    /// Naming the current page, or a page that does not exist, makes the whole
    /// command void.
    pub fn set_button_page(&mut self, target: ButtonPage, regs: &mut RegisterFile) {
        let Some(active) = &self.active else { return };
        if let Some(page) = target.page {
            if page == active.page || active.set.composition.page(page).is_none() {
                return;
            }
            self.open_page(page, target.skip_out_effects, regs);
        } else if target.button == Some(active.selected) {
            return;
        }
        let Some(id) = target.button else { return };
        let active = self.active_mut();
        let Some((bog, _)) = active.page().button(id) else { return };
        active.bogs[bog].enabled = id;
        self.select(id, regs);
    }

    /// A button that takes over the selected button's group is selected too.
    pub fn enable_button(&mut self, id: u16, regs: &mut RegisterFile) {
        let Some(active) = &mut self.active else { return };
        let Some((bog, _)) = active.page().button(id) else { return };
        let old = std::mem::replace(&mut active.bogs[bog].enabled, id);
        if old == active.selected && old != id {
            self.select(id, regs);
        }
    }

    pub fn disable_button(&mut self, id: u16, regs: &mut RegisterFile) {
        let Some(active) = &mut self.active else { return };
        let Some((bog, _)) = active.page().button(id) else { return };
        if active.bogs[bog].enabled == id {
            active.bogs[bog].enabled = NO_BUTTON;
        }
        if active.selected == id {
            active.selected = NO_BUTTON;
            regs.psr_write(psr::SELECTED_BUTTON, NO_BUTTON.into());
        }
    }

    pub fn popup_off(&mut self) {
        if self.is_popup() {
            self.hide_popup();
        }
    }

    /// The button program ended: settle the selection it left behind.
    pub fn commands_done(&mut self, regs: &mut RegisterFile) {
        let Some(active) = &mut self.active else { return };
        if let Some(activation) = &mut active.activation {
            if activation.state == ActivationState::Running {
                activation.state = ActivationState::Done;
            }
        }
        if active.selected == NO_BUTTON {
            self.repair_selection(regs);
        }
    }
}
