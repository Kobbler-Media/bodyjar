//! The 32-bit block word: everything the allocator and collector know about one
//! heap block, kept outside the arena.
//!
//! | bits | meaning |
//! |---|---|
//! | 0 | live object |
//! | 1 | marked in the current cycle |
//! | 2-3 | [`FinState`] |
//! | 4 | large-object run (size lives in the run table) |
//! | 5 | a block starts here (stays set while the block is on a free list) |
//! | 6 | has an assigned identity hash |
//! | 7-19 | grains - 1 |
//! | 20-31 | [`RefMap`] |

use super::heap::GRAIN;
use super::refmap::RefMap;

/// Finalization state of an object.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum FinState {
    /// `finalize()` never queued.
    None,
    /// Queued: kept alive until the finalizer completes.
    Pending,
    /// Ran; the next unreachable cycle frees the object.
    Finalized,
}

#[derive(Copy, Clone, Debug)]
pub(super) struct Block(u32);

const LIVE: u32 = 1;
const MARK: u32 = 1 << 1;
const FIN_SHIFT: u32 = 2;
const RUN: u32 = 1 << 4;
const START: u32 = 1 << 5;
const IDENTITY: u32 = 1 << 6;
const GRAINS_SHIFT: u32 = 7;
const GRAINS_MASK: u32 = (1 << 13) - 1;
const MAP_SHIFT: u32 = 20;

const _: () = assert!(MAP_SHIFT + RefMap::BITS == 32);
const _: () = assert!(super::heap::LARGE_THRESHOLD / GRAIN <= GRAINS_MASK + 1);

impl Block {
    pub(super) fn from_word(word: u32) -> Block {
        Block(word)
    }

    pub(super) fn word(self) -> u32 {
        self.0
    }

    pub(super) fn live(total: u32, map: RefMap) -> Block {
        Block(LIVE | START | (total / GRAIN - 1) << GRAINS_SHIFT | map.bits() << MAP_SHIFT)
    }

    pub(super) fn live_run(map: RefMap) -> Block {
        Block(LIVE | START | RUN | map.bits() << MAP_SHIFT)
    }

    pub(super) fn is_live(self) -> bool {
        self.0 & LIVE != 0
    }

    pub(super) fn is_start(self) -> bool {
        self.0 & START != 0
    }

    pub(super) fn is_run(self) -> bool {
        self.0 & RUN != 0
    }

    pub(super) fn is_marked(self) -> bool {
        self.0 & MARK != 0
    }

    pub(super) fn has_identity(self) -> bool {
        self.0 & IDENTITY != 0
    }

    /// Bytes, header included (not meaningful for runs).
    pub(super) fn total(self) -> u32 {
        ((self.0 >> GRAINS_SHIFT & GRAINS_MASK) + 1) * GRAIN
    }

    pub(super) fn map(self) -> RefMap {
        RefMap::from_bits(self.0 >> MAP_SHIFT)
    }

    pub(super) fn fin(self) -> FinState {
        match self.0 >> FIN_SHIFT & 3 {
            0 => FinState::None,
            1 => FinState::Pending,
            _ => FinState::Finalized,
        }
    }

    pub(super) fn with_fin(self, fin: FinState) -> Block {
        let bits = match fin {
            FinState::None => 0,
            FinState::Pending => 1,
            FinState::Finalized => 2,
        };
        Block(self.0 & !(3 << FIN_SHIFT) | bits << FIN_SHIFT)
    }

    pub(super) fn marked(self) -> Block {
        Block(self.0 | MARK)
    }

    pub(super) fn unmarked(self) -> Block {
        Block(self.0 & !MARK)
    }

    pub(super) fn with_identity(self) -> Block {
        Block(self.0 | IDENTITY)
    }

    /// Dead, but the block keeps its size for page walks and reuse.
    pub(super) fn killed(self) -> Block {
        Block(START | self.0 & GRAINS_MASK << GRAINS_SHIFT)
    }

    /// Must survive this cycle's sweep.
    pub(super) fn survives(self) -> bool {
        self.is_marked() || self.fin() == FinState::Pending
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_do_not_overlap() {
        for total in [16, 2048, 128 * 1024] {
            let b = Block::live(total, RefMap::REF_ARRAY)
                .marked()
                .with_identity()
                .with_fin(FinState::Finalized)
                .with_fin(FinState::Pending);
            assert_eq!((b.total(), b.map(), b.fin()), (total, RefMap::REF_ARRAY, FinState::Pending));
            assert!(b.is_live() && b.is_marked() && b.has_identity() && !b.is_run());
            assert!(b.unmarked().survives(), "a pending object survives unmarked");
            let dead = b.killed();
            assert!(!dead.is_live() && dead.is_start() && dead.total() == total);
        }
    }
}
