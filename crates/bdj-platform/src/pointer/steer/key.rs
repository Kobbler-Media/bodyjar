//! The keys steering presses.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Popup,
}

/// The arrows, in the order they are tried when nothing else decides.
pub const ARROWS: [Key; 4] = [Key::Right, Key::Down, Key::Left, Key::Up];

impl Key {
    pub fn direction(self) -> (i32, i32) {
        match self {
            Key::Up => (0, -1),
            Key::Down => (0, 1),
            Key::Left => (-1, 0),
            Key::Right => (1, 0),
            Key::Enter | Key::Popup => (0, 0),
        }
    }

    pub fn reverse(self) -> Key {
        match self {
            Key::Up => Key::Down,
            Key::Down => Key::Up,
            Key::Left => Key::Right,
            Key::Right => Key::Left,
            other => other,
        }
    }

    pub fn is_vertical(self) -> bool {
        self.direction().1 != 0
    }

    pub fn index(self) -> usize {
        ARROWS.iter().position(|k| *k == self).unwrap_or(0)
    }
}
