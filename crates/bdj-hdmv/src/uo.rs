/// The 64-bit UO mask table carried by menu pages, play items and playlists.
/// A set bit forbids the operation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UoMask(pub u64);

/// Operations the menu controller itself enforces, by bit index in the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum UserOp {
    MenuCall = 0,
    TitleSearch = 1,
    MoveUp = 14,
    MoveDown = 15,
    MoveLeft = 16,
    MoveRight = 17,
    Select = 18,
    Activate = 19,
    SelectAndActivate = 20,
    PopupOn = 24,
    PopupOff = 25,
}

impl UoMask {
    pub fn from_bytes(bytes: [u8; 8]) -> Self {
        Self(u64::from_be_bytes(bytes))
    }

    pub fn forbids(self, op: UserOp) -> bool {
        self.0 >> (63 - op as u32) & 1 == 1
    }
}
