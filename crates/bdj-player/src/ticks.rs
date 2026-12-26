use std::ops::{Add, Sub};

/// A time in the disc's 45 kHz units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ticks(pub u64);

impl Ticks {
    pub fn from_90k(pts: u64) -> Self {
        Self(pts / 2)
    }

    pub fn from_millis(ms: u64) -> Self {
        Self(ms * 45)
    }

    pub fn as_90k(self) -> u64 {
        self.0 * 2
    }

    pub fn as_millis(self) -> u64 {
        self.0 / 45
    }
}

impl Add for Ticks {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

impl Sub for Ticks {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self(self.0.saturating_sub(other.0))
    }
}

impl From<u32> for Ticks {
    fn from(ticks: u32) -> Self {
        Self(u64::from(ticks))
    }
}
