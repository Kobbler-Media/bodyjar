//! Remote keys, numbers and pointer input.

use super::{Active, ActivationState, Menu, MenuButton};
use crate::canvas::Rect;
use crate::ig::Button;
use crate::registers::RegisterFile;
use crate::uo::UserOp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    /// Toggles a pop-up menu.
    Popup,
    /// A number key, 0-9.
    Digit(u8),
}

impl Menu {
    /// Handles a key press. Returns whether it did anything.
    pub fn key(&mut self, key: Key, regs: &mut RegisterFile) -> bool {
        match key {
            Key::Popup => self.toggle_popup(regs),
            Key::Digit(n) => self.select_number(n.into(), regs),
            Key::Enter => self.press_enter(),
            Key::Up => self.step(UserOp::MoveUp, |b| b.up, regs),
            Key::Down => self.step(UserOp::MoveDown, |b| b.down, regs),
            Key::Left => self.step(UserOp::MoveLeft, |b| b.left, regs),
            Key::Right => self.step(UserOp::MoveRight, |b| b.right, regs),
        }
    }

    /// Selects the enabled button with this number.
    pub fn select_number(&mut self, number: u16, regs: &mut RegisterFile) -> bool {
        let Some(active) = self.ready() else { return false };
        let target = active.enabled_buttons().find(|b| b.numeric == number).map(|b| b.id);
        target.is_some_and(|id| self.move_to(id, UserOp::Select, regs))
    }

    /// Selects the button under a point on the graphics plane. Returns whether
    /// there is one.
    pub fn select_at(&mut self, x: u32, y: u32, regs: &mut RegisterFile) -> bool {
        let Some(active) = self.ready() else { return false };
        let Some(id) = active.hit(x, y) else { return false };
        id == active.selected || self.move_to(id, UserOp::Select, regs)
    }

    /// Selects and activates the button under a point.
    pub fn activate_at(&mut self, x: u32, y: u32, regs: &mut RegisterFile) -> bool {
        let Some(active) = self.ready() else { return false };
        let Some(id) = active.hit(x, y) else { return false };
        if id == active.selected {
            return self.press_enter();
        }
        if !self.move_to(id, UserOp::SelectAndActivate, regs) {
            return false;
        }
        // Selecting an auto-action button already activates it.
        let active = self.active_mut();
        if active.page().button(id).is_some_and(|(_, b)| !b.auto_action) {
            self.activate(id, true);
        }
        true
    }

    /// The buttons a pointer can hit, bottom-most first.
    pub fn buttons(&self) -> Vec<MenuButton> {
        let Some(active) = self.shown().filter(|a| a.effects.is_empty()) else {
            return Vec::new();
        };
        let bounds = self.canvas.bounds();
        active
            .enabled_buttons()
            .filter_map(|b| {
                Some(MenuButton {
                    id: b.id,
                    rect: active.button_rect(b)?.intersect(&bounds),
                    selected: b.id == active.selected,
                    number: (b.numeric != 0xffff).then_some(b.numeric),
                })
            })
            .collect()
    }

    /// The active menu, if it takes selections right now. Any attempt counts
    /// as user activity.
    fn ready(&mut self) -> Option<&Active> {
        if !self.is_visible() {
            return None;
        }
        self.restart_user_timeout();
        self.active.as_ref().filter(|a| {
            let busy = a.activation.as_ref().is_some_and(|x| x.state != ActivationState::Done);
            a.effects.is_empty() && !busy && !a.selection_closed
        })
    }

    fn move_to(&mut self, id: u16, op: UserOp, regs: &mut RegisterFile) -> bool {
        let active = self.active_mut();
        if id == active.selected || active.page().uo_mask.forbids(op) {
            return false;
        }
        let Some((_, button)) = active.page().button(id) else { return false };
        let sound = button.selected_sound;
        self.sounds.push(sound);
        self.select(id, regs);
        true
    }

    fn step(&mut self, op: UserOp, next: fn(&Button) -> u16, regs: &mut RegisterFile) -> bool {
        let Some(active) = self.ready() else { return false };
        let Some((_, current)) = active.page().button(active.selected) else { return false };
        // A neighbour reference stands for its whole overlap group, whichever
        // of the group's buttons is enabled.
        let Some((bog, _)) = active.page().button(next(current)) else { return false };
        let target = active.bogs[bog].enabled;
        active.is_enabled(target) && self.move_to(target, op, regs)
    }

    fn press_enter(&mut self) -> bool {
        let Some(active) = self.ready() else { return false };
        let id = active.selected;
        if !active.is_enabled(id) || active.page().uo_mask.forbids(UserOp::Activate) {
            return false;
        }
        self.activate(id, true);
        true
    }

    fn toggle_popup(&mut self, regs: &mut RegisterFile) -> bool {
        if !self.is_popup() || self.uo_mask().forbids(UserOp::PopupOff) {
            return false;
        }
        if self.popup_visible {
            self.hide_popup();
        } else {
            self.popup_visible = true;
            self.open_page(0, true, regs);
        }
        true
    }
}

impl Active {
    fn hit(&self, x: u32, y: u32) -> Option<u16> {
        self.enabled_buttons()
            .rev()
            .find(|b| self.button_rect(b).is_some_and(|r| r.contains(x, y)))
            .map(|b| b.id)
    }

    /// The area of the selected look. Buttons without one cannot be selected.
    fn button_rect(&self, button: &Button) -> Option<Rect> {
        let object = self.set.objects.get(&button.selected.at(0)?)?;
        Some(Rect::new(
            button.x.into(),
            button.y.into(),
            object.width.into(),
            object.height.into(),
        ))
    }
}
