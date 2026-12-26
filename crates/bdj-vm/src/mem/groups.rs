//! Roots that count only while something else still refers to what holds them: the
//! statics of classes that may themselves be on their way out.

use std::collections::{HashMap, HashSet};

use super::gc::Marked;
use super::heap::Heap;
use super::{JRef, MemoryCore};

/// Classes that live or go together.
pub(crate) struct Group {
    /// Registry ids. A reachable instance of any keeps the group.
    pub(crate) classes: HashSet<u32>,
    /// Objects standing for the group; any of them reachable keeps it.
    pub(crate) tokens: Vec<JRef>,
    /// What the group keeps reachable, besides `tokens`, while it lives.
    pub(crate) roots: Vec<JRef>,
    /// The group this one needs.
    pub(crate) parent: Option<usize>,
    /// Kept by something outside the heap at first, by anything after a collection.
    pub(crate) live: bool,
}

impl MemoryCore {
    /// Find the groups the marked objects keep, mark their roots, and repeat until
    /// nothing changes.
    pub(super) fn mark_groups(&self, h: &mut Heap, cycle: &mut Marked, groups: &mut [Group]) {
        let of_class: HashMap<u32, usize> =
            groups.iter().enumerate().flat_map(|(i, g)| g.classes.iter().map(move |&c| (c, i))).collect();
        let mut rooted = vec![false; groups.len()];
        loop {
            if groups.iter().any(|g| !g.live) {
                for class in h.marked_classes() {
                    if let Some(&i) = of_class.get(&class) {
                        groups[i].live = true;
                    }
                }
                for g in groups.iter_mut().filter(|g| !g.live) {
                    g.live = g.tokens.iter().any(|&t| self.table().resolve(t).is_ok_and(|a| h.is_marked(a)));
                }
            }
            for i in 0..groups.len() {
                let mut at = groups[i].parent.filter(|_| groups[i].live);
                while let Some(p) = at.filter(|&p| !groups[p].live) {
                    groups[p].live = true;
                    at = groups[p].parent;
                }
            }
            let fresh: Vec<usize> = (0..groups.len()).filter(|&i| groups[i].live && !rooted[i]).collect();
            if fresh.is_empty() {
                return;
            }
            for i in fresh {
                rooted[i] = true;
                let table = self.table();
                let held = groups[i].tokens.iter().chain(&groups[i].roots);
                let addrs: Vec<u32> = held.filter_map(|&r| table.resolve(r).ok()).collect();
                drop(table);
                h.mark_more(cycle, &addrs);
            }
        }
    }
}
