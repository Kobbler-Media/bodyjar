//! Keys and pointer, for whichever kind of menu is up.

use std::sync::Arc;

use bdj_hdmv::MenuButton;
use bdj_platform::navigator::BdjEvent;
use bdj_platform::pointer::{Kind, Pointer};

use super::{Core, TitleKind};
use crate::error::Result;
use crate::input::{Key, KeyAction};

impl Core {
    /// Returns whether anything reacted. BD-J titles do so later, so for them
    /// it says whether the key was delivered.
    pub fn key(&mut self, key: Key, action: KeyAction) -> Result<bool> {
        if key == Key::ROOT_MENU {
            return if action.types() { self.menu_call().map(|()| true) } else { Ok(false) };
        }
        self.tick();
        if self.kind == TitleKind::Bdj && key == Key::POINTER_ACTIVATE {
            return Ok(self.click_java(action));
        }
        if self.kind == TitleKind::Bdj {
            self.tell_java(BdjEvent::VkKey, (key.0 | action.flags()) as i32);
            return Ok(true);
        }
        if !action.types() {
            return Ok(false);
        }
        if let Some((operation, from)) = key.operation(self.menu.visible && self.menu.popup_available) {
            self.check(operation, from)?;
        }
        let (x, y) = self.pointed;
        Ok(self.menu_input(|hdmv| match key {
            Key::POINTER_ACTIVATE => hdmv.activate_at(x, y),
            _ => key.for_menu().is_some_and(|key| hdmv.key(key)),
        }))
    }

    /// The pointer moved, in pixels of the menu's plane. Returns whether it is
    /// over a button, as far as that is known.
    pub fn pointer_move(&mut self, x: u32, y: u32) -> bool {
        self.tick();
        if self.kind == TitleKind::Bdj {
            return self.point_java(Kind::Move, x, y).is_some();
        }
        self.pointed = (x, y);
        self.menu_input(|hdmv| hdmv.select_at(x, y))
    }

    /// Hands a pointer event to the BD-J title, which reacts later. The number
    /// asks for the result; `None` without such a title.
    pub fn point_java(&mut self, kind: Kind, x: u32, y: u32) -> Option<u32> {
        self.pointed = (x, y);
        let java = self.java.as_ref().filter(|_| self.kind == TitleKind::Bdj)?;
        Some(java.pointer().event(kind, x as i32, y as i32))
    }

    pub fn java_pointer(&self) -> Option<Arc<Pointer>> {
        let java = self.java.as_ref().filter(|_| self.kind == TitleKind::Bdj)?;
        Some(java.pointer().clone())
    }

    /// The pointer key, where the pointer was last. A held button types while
    /// it is down, which its release then makes a click.
    fn click_java(&mut self, action: KeyAction) -> bool {
        let kind = match action {
            KeyAction::Press => Kind::Down,
            KeyAction::Release => Kind::Up,
            KeyAction::Click => Kind::Tap,
            KeyAction::Type => return true,
        };
        let (x, y) = self.pointed;
        self.point_java(kind, x, y).is_some()
    }

    /// A press selects, and its release activates if it is still over the same
    /// button.
    pub fn pointer_press(&mut self, x: u32, y: u32) -> Result<bool> {
        if self.kind == TitleKind::Bdj {
            return Ok(self.point_java(Kind::Down, x, y).is_some());
        }
        self.pressed = self.pointer_move(x, y).then(|| self.button_at(x, y)).flatten();
        Ok(self.pressed.is_some())
    }

    pub fn pointer_release(&mut self, x: u32, y: u32) -> Result<bool> {
        if self.kind == TitleKind::Bdj {
            return Ok(self.point_java(Kind::Up, x, y).is_some());
        }
        let pressed = self.pressed.take();
        if pressed.is_none() || pressed != self.button_at(x, y) {
            return Ok(false);
        }
        self.tap(x, y)
    }

    fn button_at(&self, x: u32, y: u32) -> Option<u16> {
        let within = |from: u32, len: u32, at: u32| (from..from + len).contains(&at);
        let buttons = self.buttons();
        let hit = |b: &&MenuButton| within(b.rect.x, b.rect.w, x) && within(b.rect.y, b.rect.h, y);
        // Later buttons lie on top.
        buttons.iter().rev().find(hit).map(|b| b.id)
    }

    pub fn tap(&mut self, x: u32, y: u32) -> Result<bool> {
        if self.kind == TitleKind::Bdj {
            return Ok(self.point_java(Kind::Tap, x, y).is_some());
        }
        self.tick();
        Ok(self.menu_input(|hdmv| hdmv.activate_at(x, y)))
    }

    pub fn select_number(&mut self, number: u16) -> bool {
        self.menu_input(|hdmv| hdmv.select_number(number))
    }

    pub fn buttons(&self) -> Vec<MenuButton> {
        match (&self.hdmv, self.kind) {
            (Some(hdmv), TitleKind::Hdmv) => hdmv.buttons(),
            _ => Vec::new(),
        }
    }

    fn menu_input(&mut self, act: impl FnOnce(&mut bdj_hdmv::HdmvSession) -> bool) -> bool {
        let (Some(hdmv), TitleKind::Hdmv) = (&mut self.hdmv, self.kind) else { return false };
        let used = act(hdmv);
        self.run_hdmv();
        self.paint();
        used
    }
}
