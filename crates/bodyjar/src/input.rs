//! Remote keys, by the numbers BD-J and the C interface use for them.

use bdj_hdmv::Key as MenuKey;

use crate::uo::{Restriction, UserOperation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key(pub u32);

impl Key {
    pub const ROOT_MENU: Key = Key(10);
    pub const POPUP: Key = Key(11);
    pub const UP: Key = Key(12);
    pub const DOWN: Key = Key(13);
    pub const LEFT: Key = Key(14);
    pub const RIGHT: Key = Key(15);
    pub const ENTER: Key = Key(16);
    /// Activates what the pointer is over.
    pub const POINTER_ACTIVATE: Key = Key(17);
    pub const RED: Key = Key(403);
    pub const GREEN: Key = Key(404);
    pub const YELLOW: Key = Key(405);
    pub const BLUE: Key = Key(406);

    /// A number key, 0-9.
    pub fn digit(n: u8) -> Key {
        Key(u32::from(n.min(9)))
    }

    pub(crate) fn for_menu(self) -> Option<MenuKey> {
        Some(match self {
            Key(digit @ 0..=9) => MenuKey::Digit(digit as u8),
            Key::POPUP => MenuKey::Popup,
            Key::UP => MenuKey::Up,
            Key::DOWN => MenuKey::Down,
            Key::LEFT => MenuKey::Left,
            Key::RIGHT => MenuKey::Right,
            Key::ENTER => MenuKey::Enter,
            _ => return None,
        })
    }

    /// The operation this key stands for, and from which level on the disc's
    /// mask for it is obeyed.
    pub(crate) fn operation(self, popup_open: bool) -> Option<(UserOperation, Restriction)> {
        Some(match self {
            Key::ROOT_MENU => (UserOperation::MenuCall, Restriction::Safe),
            Key::POPUP if popup_open => (UserOperation::PopupOff, Restriction::Compliant),
            Key::POPUP => (UserOperation::PopupOn, Restriction::Compliant),
            Key::UP => (UserOperation::MoveUp, Restriction::Compliant),
            Key::DOWN => (UserOperation::MoveDown, Restriction::Compliant),
            Key::LEFT => (UserOperation::MoveLeft, Restriction::Compliant),
            Key::RIGHT => (UserOperation::MoveRight, Restriction::Compliant),
            Key::ENTER => (UserOperation::Activate, Restriction::Compliant),
            _ => return None,
        })
    }
}

/// What a key does. HDMV menus act when it types and ignore the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    Press,
    /// Follows the press at once, and again while the key is held.
    Type,
    Release,
    /// All three at once, for remotes that only report clicks.
    Click,
}

impl KeyAction {
    pub(crate) fn flags(self) -> u32 {
        const PRESSED: u32 = 0x8000_0000;
        const TYPED: u32 = 0x4000_0000;
        const RELEASED: u32 = 0x2000_0000;
        match self {
            KeyAction::Press => PRESSED,
            KeyAction::Type => TYPED,
            KeyAction::Release => RELEASED,
            KeyAction::Click => PRESSED | TYPED | RELEASED,
        }
    }

    pub(crate) fn types(self) -> bool {
        matches!(self, KeyAction::Type | KeyAction::Click)
    }
}
