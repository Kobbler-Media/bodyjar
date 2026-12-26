//! Interned reference maps: which words of an object hold references.
//!
//! Maps are interned process-wide, so an id computed for a class layout is valid
//! in every heap and the allocator stores 12 bits instead of an offset list.

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock, RwLockReadGuard};

/// Id of an object's reference map.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct RefMap(u16);

/// Interned offset lists, indexed by `id - FIRST`.
#[derive(Default)]
pub(super) struct Table {
    lists: Vec<&'static [u32]>,
    ids: HashMap<&'static [u32], u16>,
}

const FIRST: u16 = 3;

fn table() -> &'static RwLock<Table> {
    static TABLE: OnceLock<RwLock<Table>> = OnceLock::new();
    TABLE.get_or_init(RwLock::default)
}

impl RefMap {
    /// No references.
    pub const NONE: RefMap = RefMap(0);
    /// A reference array: every slot up to the object's own length word.
    pub const REF_ARRAY: RefMap = RefMap(1);
    /// The table is full; the heap keeps this object's offsets in a side table.
    pub(crate) const SIDE: RefMap = RefMap(2);
    /// Bits an id occupies in the heap's block word.
    pub(super) const BITS: u32 = 12;

    pub(super) fn from_bits(bits: u32) -> RefMap {
        RefMap(bits as u16)
    }

    pub(super) fn bits(self) -> u32 {
        u32::from(self.0)
    }

    /// The id for `offsets`, or `RefMap::SIDE` once the id space is used up.
    pub fn intern(offsets: &[u32]) -> RefMap {
        if offsets.is_empty() {
            return RefMap::NONE;
        }
        let known = |t: &Table| t.ids.get(offsets).copied();
        if let Some(id) = known(&Table::read()) {
            return RefMap(id);
        }
        let mut t = table().write().unwrap_or_else(|e| e.into_inner());
        if let Some(id) = known(&t) {
            return RefMap(id);
        }
        let id = t.lists.len() as u32 + u32::from(FIRST);
        if id >= 1 << RefMap::BITS {
            return RefMap::SIDE;
        }
        let list: &'static [u32] = Box::leak(offsets.into());
        t.lists.push(list);
        t.ids.insert(list, id as u16);
        RefMap(id as u16)
    }
}

impl Table {
    pub(super) fn read() -> RwLockReadGuard<'static, Table> {
        table().read().unwrap_or_else(|e| e.into_inner())
    }

    /// The interned offsets of an ordinary map.
    pub(super) fn offsets(&self, map: RefMap) -> &'static [u32] {
        match map.0.checked_sub(FIRST) {
            Some(i) => self.lists.get(usize::from(i)).copied().unwrap_or(&[]),
            None => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interning_is_stable_and_shares_equal_lists() {
        assert_eq!(RefMap::intern(&[]), RefMap::NONE);
        let a = RefMap::intern(&[8, 123_456]);
        assert_eq!(a, RefMap::intern(&[8, 123_456]));
        assert_ne!(a, RefMap::intern(&[8, 123_460]));
        assert_eq!(Table::read().offsets(a), &[8, 123_456]);
        assert_eq!(Table::read().offsets(RefMap::REF_ARRAY), &[] as &[u32]);
    }
}
