//! Which remote-control operations the disc allows.

/// Operations a disc can forbid. The values are bit numbers in its mask table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum UserOperation {
    MenuCall = 0,
    TitleSearch = 1,
    ChapterSearch = 2,
    TimeSearch = 3,
    PauseOn = 8,
    StillOff = 10,
    ForwardPlay = 11,
    MoveUp = 14,
    MoveDown = 15,
    MoveLeft = 16,
    MoveRight = 17,
    Activate = 19,
    AudioChange = 21,
    AngleChange = 23,
    PopupOn = 24,
    PopupOff = 25,
    ShowSubtitles = 26,
    SubtitleChange = 27,
}

/// The operations forbidden right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UserOperations(pub u64);

impl UserOperations {
    /// From a mask table as discs store it, first operation in the top bit.
    pub(crate) fn from_table(table: u64) -> Self {
        Self(table.reverse_bits())
    }

    pub(crate) fn from_bytes(table: [u8; 8]) -> Self {
        Self::from_table(u64::from_be_bytes(table))
    }

    pub(crate) fn title(menu_call: bool, title_search: bool) -> Self {
        Self(u64::from(menu_call) | u64::from(title_search) << 1)
    }

    pub fn forbids(self, operation: UserOperation) -> bool {
        self.0 >> operation as u8 & 1 == 1
    }

    /// The table without its reserved bits, as `Event::UserOperations` and
    /// the C interface carry it.
    pub fn packed(self) -> u32 {
        const RESERVED: [u32; 4] = [6, 9, 22, 32];
        let mut packed = 0;
        for (to, from) in (0..34).filter(|bit| !RESERVED.contains(bit)).enumerate() {
            packed |= ((self.0 >> from & 1) as u32) << to;
        }
        packed
    }
}

impl std::ops::BitOr for UserOperations {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// How strictly the player follows the disc's masks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Restriction {
    /// Everything works everywhere. Some discs break when they are left in a
    /// state they did not expect.
    Disabled,
    /// Menu and title jumps obey the disc.
    #[default]
    Relaxed,
    /// Seeking and stream changes do too.
    Safe,
    /// So does everything else.
    Compliant,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_read_from_the_top_bit() {
        let mask = UserOperations::from_bytes([0b0100_0000, 0, 0, 0, 0b0100_0000, 0, 0, 0]);
        assert!(mask.forbids(UserOperation::TitleSearch));
        assert!(!mask.forbids(UserOperation::MenuCall));
        assert_eq!(mask.0, 1 << 1 | 1 << 33);
    }

    #[test]
    fn packing_closes_the_reserved_gaps() {
        for (bit, packed) in [(0, 0), (5, 5), (7, 6), (8, 7), (10, 8), (23, 20), (31, 28), (33, 29)] {
            assert_eq!(UserOperations(1 << bit).packed(), 1 << packed, "bit {bit}");
        }
        assert_eq!(UserOperations(1 << 6 | 1 << 9 | 1 << 22 | 1 << 32).packed(), 0);
    }
}
