//! The handle table, which turns a [`JRef`] into a heap address.
//!
//! A handle is a 24-bit slot index and the low 8 bits of the slot's generation. Freeing a slot
//! changes its generation, so a stale handle is rejected until the slot has been reused 256 times;
//! after that it can name another live object.
//!
//! Reference slots on the heap hold addresses. The way back to a handle is the handle word in the
//! object's header, see [`crate::mem::MemoryCore::handle_for_addr`].

use std::fmt;

use super::MemError;

pub const GEN_SHIFT: u32 = 8;
pub const INDEX_MASK: u32 = (1 << 24) - 1;
/// Index 0 is reserved for null.
pub const MAX_INDEX: u32 = INDEX_MASK;

/// The slot is a collection root until it is deleted or demoted.
pub const FLAG_GLOBAL: u8 = 1;
/// The slot is in use.
pub const FLAG_LIVE: u8 = 2;

/// A Java reference: a slot index and a generation, 0 for null. Copying one does not keep the
/// object alive.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, Default)]
pub struct JRef(pub u32);

impl JRef {
    pub const NULL: JRef = JRef(0);

    /// Only the low 8 bits of `gen` are kept.
    pub fn from_parts(index: u32, gen: u32) -> JRef {
        JRef((index << GEN_SHIFT) | (gen & ((1 << GEN_SHIFT) - 1)))
    }

    pub fn index(self) -> u32 {
        self.0 >> GEN_SHIFT
    }

    pub fn gen(self) -> u32 {
        self.0 & ((1 << GEN_SHIFT) - 1)
    }

    pub fn is_null(self) -> bool {
        self.0 == 0
    }
}

impl fmt::Display for JRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JRef(0x{:08x})", self.0)
    }
}

#[derive(Copy, Clone, Debug)]
pub struct HandleSlot {
    /// Heap address. Meaningless when the slot is free.
    pub addr: u32,
    /// Goes up each time the slot is freed. Handles carry only the low 8 bits.
    pub gen: u16,
    /// [`FLAG_LIVE`] and [`FLAG_GLOBAL`] bits.
    pub flags: u8,
}

#[derive(Debug)]
pub struct HandleTable {
    slots: Vec<HandleSlot>,
    free_list: Vec<u32>,
}

impl HandleTable {
    pub fn new() -> HandleTable {
        let mut t = HandleTable {
            slots: Vec::new(),
            free_list: Vec::new(),
        };
        // The null reference's slot, never live.
        t.slots.push(HandleSlot {
            addr: 0,
            gen: 0,
            flags: 0,
        });
        t
    }

    /// Mint a handle for `addr`; a `global` one is a collection root. Fails with
    /// [`MemError::HandleExhausted`] when all indices are in use.
    pub fn add(&mut self, addr: u32, global: bool) -> Result<JRef, MemError> {
        let (index, gen) = match self.free_list.pop() {
            Some(i) => {
                let slot = &mut self.slots[i as usize];
                slot.addr = addr;
                slot.flags = FLAG_LIVE | if global { FLAG_GLOBAL } else { 0 };
                (i, slot.gen)
            }
            None => {
                let index = self.slots.len() as u32;
                if index > MAX_INDEX {
                    return Err(MemError::HandleExhausted);
                }
                self.slots.push(HandleSlot {
                    addr,
                    gen: 1,
                    flags: FLAG_LIVE | if global { FLAG_GLOBAL } else { 0 },
                });
                (index, 1)
            }
        };
        Ok(JRef::from_parts(index, gen as u32))
    }

    /// Free the slot. Every copy of the handle becomes stale. Fails for a null or stale handle.
    pub fn delete(&mut self, r: JRef) -> Result<(), MemError> {
        if r.is_null() {
            return Err(MemError::NullHandle);
        }
        let index = r.index();
        let slot = self
            .slots
            .get(index as usize)
            .filter(|s| s.flags & FLAG_LIVE != 0)
            .ok_or(MemError::StaleHandle)?;
        if (slot.gen & ((1 << GEN_SHIFT) - 1) as u16) != r.gen() as u16 {
            return Err(MemError::StaleHandle);
        }
        let slot = &mut self.slots[index as usize];
        slot.addr = 0;
        slot.flags = 0;
        slot.gen = slot.gen.wrapping_add(1);
        self.free_list.push(index);
        Ok(())
    }

    /// Stop treating the slot as a root. The handle and all its copies stay valid, which an object
    /// stored away by its own `finalize()` relies on.
    pub fn demote_global(&mut self, r: JRef) -> Result<(), MemError> {
        if r.is_null() {
            return Err(MemError::NullHandle);
        }
        let index = r.index() as usize;
        {
            let slot = self
                .slots
                .get(index)
                .filter(|s| s.flags & FLAG_LIVE != 0)
                .ok_or(MemError::StaleHandle)?;
            if (slot.gen & ((1 << GEN_SHIFT) - 1) as u16) != r.gen() as u16 {
                return Err(MemError::StaleHandle);
            }
        }
        let slot = &mut self.slots[index];
        slot.flags &= !FLAG_GLOBAL;
        Ok(())
    }

    /// Make the slot a root without changing the handle. References are compared by handle, so a
    /// second handle for the object would not be equal to this one.
    pub fn promote_global(&mut self, r: JRef) -> Result<(), MemError> {
        if r.is_null() {
            return Err(MemError::NullHandle);
        }
        let index = r.index() as usize;
        {
            let slot = self
                .slots
                .get(index)
                .filter(|s| s.flags & FLAG_LIVE != 0)
                .ok_or(MemError::StaleHandle)?;
            if (slot.gen & ((1 << GEN_SHIFT) - 1) as u16) != r.gen() as u16 {
                return Err(MemError::StaleHandle);
            }
        }
        let slot = &mut self.slots[index];
        slot.flags |= FLAG_GLOBAL;
        Ok(())
    }

    /// The heap address of `r`. Fails for null and for stale handles.
    #[inline]
    pub fn resolve(&self, r: JRef) -> Result<u32, MemError> {
        if r.is_null() {
            return Err(MemError::NullHandle);
        }
        let index = r.index() as usize;
        let slot = self
            .slots
            .get(index)
            .filter(|s| s.flags & FLAG_LIVE != 0)
            .ok_or(MemError::StaleHandle)?;
        if (slot.gen & ((1 << GEN_SHIFT) - 1) as u16) as u32 != r.gen() {
            return Err(MemError::StaleHandle);
        }
        Ok(slot.addr)
    }

    /// Whether the handle bits `candidate` name a live slot.
    pub fn is_live(&self, candidate: u32) -> bool {
        let r = JRef(candidate);
        if r.is_null() {
            return false;
        }
        match self.slots.get(r.index() as usize) {
            Some(s) => {
                s.flags & FLAG_LIVE != 0
                    && (s.gen & ((1 << GEN_SHIFT) - 1) as u16) as u32 == r.gen()
            }
            None => false,
        }
    }

    pub fn is_global(&self, r: JRef) -> bool {
        if r.is_null() {
            return false;
        }
        match self.slots.get(r.index() as usize) {
            Some(s) => {
                s.flags & FLAG_LIVE != 0
                    && (s.gen & ((1 << GEN_SHIFT) - 1) as u16) as u32 == r.gen()
                    && s.flags & FLAG_GLOBAL != 0
            }
            None => false,
        }
    }

    /// The addresses of all global slots, which are roots of every collection.
    pub fn live_global_addrs(&self) -> Vec<u32> {
        self.slots
            .iter()
            .filter(|s| s.flags & (FLAG_LIVE | FLAG_GLOBAL) == FLAG_LIVE | FLAG_GLOBAL)
            .map(|s| s.addr)
            .collect()
    }

    /// Number of live slots (excluding the reserved null slot).
    pub fn live_count(&self) -> usize {
        self.slots.iter().filter(|s| s.flags & FLAG_LIVE != 0).count()
    }

    /// All slots, including the free ones and the null slot.
    pub fn capacity_used(&self) -> usize {
        self.slots.len()
    }

    /// Free every local (non-global) handle whose object `is_marked` rejects.
    /// Must run between a cycle's mark and sweep phases. Returns the count.
    pub fn reclaim_dead_locals(&mut self, is_marked: impl Fn(u32) -> bool) -> usize {
        let before = self.free_list.len();
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if slot.flags & (FLAG_LIVE | FLAG_GLOBAL) == FLAG_LIVE && !is_marked(slot.addr) {
                slot.addr = 0;
                slot.flags = 0;
                slot.gen = slot.gen.wrapping_add(1);
                self.free_list.push(index as u32);
            }
        }
        self.free_list.len() - before
    }

    /// Drop every slot. Handles minted before must not be used again: a new one can have the same
    /// bits.
    pub fn reset(&mut self) {
        self.slots.clear();
        self.free_list.clear();
        self.slots.push(HandleSlot {
            addr: 0,
            gen: 0,
            flags: 0,
        });
    }
}

impl Default for HandleTable {
    fn default() -> HandleTable {
        HandleTable::new()
    }
}