//! How quickly a disc's menu reacts.

use super::key::{Key, ARROWS};

/// How long painting must pause before a new look counts as finished, until the menu is known.
pub const QUIET: u64 = 60;
/// The same for a menu that has proved to paint in one go.
const BRISK: u64 = 12;
/// How many moves prove it.
const PROOF: u32 = 3;
/// The longest that is waited for the rest of a repaint on a machine that keeps stalling.
const STALLED: u64 = 1500;

/// What was learned about the reaction to arrows.
#[derive(Default)]
pub struct Pace {
    slowest: Option<u64>,
    // The longest pause in the middle of painting; it wears off.
    pause: u64,
    surprises: u32,
    moves: [u32; 4],
    dead_ends: [u32; 4],
    // Arrows that led to another page, which takes longer than anything else they may do.
    leaves: [bool; 4],
}

impl Pace {
    /// Record the time from a key to the first paint.
    pub fn reacted(&mut self, key: Key, after: u64) {
        self.slowest = Some(self.slowest.unwrap_or(0).max(after));
        self.pause -= self.pause / 16;
        self.moves[key.index()] += 1;
    }

    /// Record a pause in the middle of painting.
    pub fn paused(&mut self, pause: u64) {
        self.pause = self.pause.max(pause);
    }

    pub fn pause(&self) -> u64 {
        self.pause
    }

    /// Record a pause so long that painting seemed to be over.
    pub fn surprised(&mut self, pause: u64) {
        self.paused(pause);
        self.surprises += 1;
    }

    pub fn surprises(&self) -> u32 {
        self.surprises
    }

    /// How long painting must pause before a new look counts as finished.
    pub fn quiet(&self) -> u64 {
        let least = if self.moves.iter().sum::<u32>() < PROOF { QUIET } else { BRISK };
        // Short pauses vary a lot in proportion, long ones hardly.
        (self.pause * 4).min(self.pause * 3 / 2 + QUIET).clamp(least, STALLED)
    }

    pub fn ignored(&mut self, key: Key) {
        self.dead_ends[key.index()] += 1;
    }

    pub fn left_page(&mut self, key: Key) {
        self.leaves[key.index()] = true;
    }

    /// The longest a reaction took so far.
    pub fn usual(&self) -> Option<u64> {
        self.slowest
    }

    /// How long to wait before concluding that a key does nothing.
    pub fn patience(&self) -> u64 {
        self.slowest.map_or(500, |s| (s * 4 + 40).clamp(120, 3000))
    }

    /// The arrows, the most useful first.
    pub fn order(&self) -> [Key; 4] {
        let mut order = ARROWS;
        order.sort_by_key(|k| {
            let i = k.index();
            (self.leaves[i], i64::from(self.dead_ends[i]) - i64::from(self.moves[i]))
        });
        order
    }
}
