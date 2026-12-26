use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

/// Blocks by index, evicted least-recently-used. Streamed blocks may fill at most three quarters of
/// a full store, so playing a film does not push out the directories and menus.
pub(super) struct Store {
    blocks: HashMap<u64, Slot>,
    capacity: usize,
    clock: u64,
}

enum Slot {
    Loading,
    Ready {
        data: Arc<[u8]>,
        used: u64,
        streamed: bool,
    },
}

pub(super) enum Lookup {
    Missing,
    Loading,
    Ready(Arc<[u8]>),
}

impl Store {
    pub fn new(capacity: usize) -> Self {
        Self {
            blocks: HashMap::new(),
            capacity,
            clock: 0,
        }
    }

    pub fn get(&mut self, index: u64) -> Lookup {
        self.clock += 1;
        match self.blocks.get_mut(&index) {
            None => Lookup::Missing,
            Some(Slot::Loading) => Lookup::Loading,
            Some(Slot::Ready { data, used, .. }) => {
                *used = self.clock;
                Lookup::Ready(data.clone())
            }
        }
    }

    /// Reserve the leading missing blocks of `range` for the caller to load.
    pub fn claim(&mut self, range: Range<u64>) -> Range<u64> {
        let end = range
            .clone()
            .find(|i| self.blocks.contains_key(i))
            .unwrap_or(range.end);
        for index in range.start..end {
            self.blocks.insert(index, Slot::Loading);
        }
        range.start..end
    }

    /// Give up whatever part of a claim was not loaded.
    pub fn release(&mut self, claim: Range<u64>) {
        for index in claim {
            if matches!(self.blocks.get(&index), Some(Slot::Loading)) {
                self.blocks.remove(&index);
            }
        }
    }

    pub fn insert(&mut self, index: u64, data: Arc<[u8]>, streamed: bool) {
        self.clock += 1;
        let used = self.clock;
        self.blocks.insert(
            index,
            Slot::Ready {
                data,
                used,
                streamed,
            },
        );
        while self.blocks.len() > self.capacity {
            let Some(oldest) = self.eviction_candidate() else {
                break;
            };
            self.blocks.remove(&oldest);
        }
    }

    fn eviction_candidate(&self) -> Option<u64> {
        let oldest = |only_streamed: bool| {
            self.blocks
                .iter()
                .filter_map(|(index, slot)| match slot {
                    Slot::Ready { used, streamed, .. } if *streamed || !only_streamed => {
                        Some((*used, *index))
                    }
                    _ => None,
                })
                .min()
                .map(|(_, index)| index)
        };
        let streamed = self
            .blocks
            .values()
            .filter(|s| matches!(s, Slot::Ready { streamed: true, .. }));
        if streamed.count() > self.capacity * 3 / 4 {
            oldest(true)
        } else {
            oldest(false)
        }
    }
}
