//! The stop-the-world mark-sweep collector.
//!
//! A cycle is `mark`, an optional finalizer scan, then `sweep`; [`super::groups`] adds
//! objects rooted by classes that are themselves in question. Marking is
//! iterative and precise: children come from each object's [`RefMap`], and every
//! candidate address must name a live block, so garbage words are skipped.

use std::collections::HashSet;
use std::time::Instant;

use super::block::FinState;
use super::heap::{Heap, PageState, GRAIN, HEADER_LEN, PAGE_BITS, SMALL_MAX};
use super::refmap::{RefMap, Table};
use super::stats::GcReport;

/// First slot of a reference array (see `objmodel::REF_ARRAY_SLOTS_OFF`).
const REF_ARRAY_SLOTS: u32 = HEADER_LEN + 8;

/// A cycle between its mark and sweep phases.
pub(super) struct Marked {
    started: Instant,
    mark_ns: u64,
    marked: u64,
    skipped: u64,
}

impl Heap {
    /// [`Heap::collect`] when [`Heap::should_collect`] says so.
    pub fn collect_if_needed(&mut self, roots: &[u32]) -> Option<GcReport> {
        self.should_collect().then(|| self.collect(roots))
    }

    /// Collect everything unreachable from `roots` (heap addresses).
    pub fn collect(&mut self, roots: &[u32]) -> GcReport {
        let marked = self.mark(roots);
        self.sweep(marked)
    }

    /// The class of every marked object.
    pub(super) fn marked_classes(&self) -> impl Iterator<Item = u32> + '_ {
        self.live_blocks().filter(|(_, b)| b.is_marked()).filter_map(|(addr, _)| self.read_u32(addr, 0).ok())
    }

    pub(super) fn is_marked(&self, addr: u32) -> bool {
        self.block(addr).is_some_and(|b| b.is_marked())
    }

    pub(super) fn mark(&mut self, roots: &[u32]) -> Marked {
        let mut cycle = Marked { started: Instant::now(), mark_ns: 0, marked: 0, skipped: 0 };
        self.mark_more(&mut cycle, roots);
        cycle
    }

    /// Mark what `roots` reach on top of what `cycle` already did.
    pub(super) fn mark_more(&mut self, cycle: &mut Marked, roots: &[u32]) {
        let started = Instant::now();
        let maps = Table::read();
        let mut stack: Vec<u32> = Vec::with_capacity(256);
        let mut marked = 0;
        for &root in roots {
            if self.block(root).is_none() {
                cycle.skipped += 1;
            } else {
                marked += u64::from(self.visit(root, &mut stack));
            }
        }
        while let Some(addr) = stack.pop() {
            let map = self.block(addr).map_or(RefMap::NONE, |b| b.map());
            if map == RefMap::REF_ARRAY {
                let len = self.read_u32(addr, HEADER_LEN).unwrap_or(0);
                for i in 0..len {
                    marked += self.visit_slot(addr, REF_ARRAY_SLOTS + i * 4, &mut stack);
                }
            } else if map == RefMap::SIDE {
                for off in self.side_maps.get(&addr).cloned().unwrap_or_default() {
                    marked += self.visit_slot(addr, off, &mut stack);
                }
            } else {
                for &off in maps.offsets(map) {
                    marked += self.visit_slot(addr, off, &mut stack);
                }
            }
        }
        cycle.marked += marked;
        cycle.mark_ns += started.elapsed().as_nanos() as u64;
    }

    #[inline]
    fn visit_slot(&mut self, addr: u32, off: u32, stack: &mut Vec<u32>) -> u64 {
        match self.read_u32(addr, off) {
            Ok(child) if child != 0 => u64::from(self.visit(child, stack)),
            _ => 0,
        }
    }

    /// Mark `addr` if it is a live, unmarked object.
    #[inline]
    fn visit(&mut self, addr: u32, stack: &mut Vec<u32>) -> bool {
        match self.block(addr) {
            Some(b) if !b.is_marked() => {
                self.set_block(addr, b.marked());
                if b.map() != RefMap::NONE {
                    stack.push(addr);
                }
                true
            }
            _ => false,
        }
    }

    /// Free every object the cycle did not reach.
    pub(super) fn sweep(&mut self, cycle: Marked) -> GcReport {
        let t1 = Instant::now();
        let mut pages_freed = self.sweep_runs();
        self.free.iter_mut().for_each(Vec::clear);
        for page in 0..self.pages.len() {
            if self.pages[page].state != PageState::Free && self.pages[page].run == 0 {
                pages_freed += u64::from(self.sweep_page(page));
            }
        }
        // Popped from the back: hand out ascending addresses.
        self.free.iter_mut().for_each(|l| l.reverse());
        let coalesce_hits = self.coalesce();
        let live_objects = self.live_blocks().count() as u64;

        let sweep_ns = t1.elapsed().as_nanos() as u64;
        let pause_ns = cycle.started.elapsed().as_nanos() as u64;
        self.stats.gc_count += 1;
        self.stats.mark_objects += cycle.marked;
        self.stats.mark_ns += cycle.mark_ns;
        self.stats.sweep_pages += pages_freed;
        self.stats.sweep_ns += sweep_ns;
        self.stats.coalesce_hits += coalesce_hits;
        self.stats.record_pause(pause_ns);
        self.last_gc_live_bytes = self.bytes_in_use;
        self.last_gc_live_objects = live_objects;
        self.collection_wanted = false;
        GcReport {
            marked_objects: cycle.marked,
            mark_ns: cycle.mark_ns,
            sweep_ns,
            pages_freed,
            coalesce_hits,
            live_objects,
            live_bytes: self.bytes_in_use,
            pause_ns,
            skipped_roots: cycle.skipped,
            handles_reclaimed: 0,
        }
    }

    /// Mark the unreachable finalizable objects, and what they refer to, as awaiting
    /// `finalize`. Returns their addresses.
    pub(super) fn queue_finalizable(&mut self, cycle: &mut Marked, finalizable: &HashSet<u32>) -> Vec<u32> {
        if finalizable.is_empty() {
            return Vec::new();
        }
        let queued: Vec<u32> = self
            .live_blocks()
            .filter(|&(_, b)| !b.is_marked() && b.fin() == FinState::None)
            .map(|(addr, _)| addr)
            .filter(|&addr| self.read_u32(addr, 0).is_ok_and(|class| finalizable.contains(&class)))
            .collect();
        for &addr in &queued {
            if let Some(b) = self.block(addr) {
                self.set_block(addr, b.with_fin(FinState::Pending));
            }
        }
        self.mark_more(cycle, &queued);
        queued
    }

    fn sweep_runs(&mut self) -> u64 {
        let mut pages_freed = 0;
        let mut kept = Vec::with_capacity(self.runs.len());
        for run in std::mem::take(&mut self.runs) {
            let Some(block) = self.block(run.addr()) else {
                continue;
            };
            if block.survives() {
                self.set_block(run.addr(), block.unmarked());
                kept.push(run);
            } else {
                self.forget(run.addr(), block);
                self.bytes_in_use -= u64::from(run.total);
                self.release_run(run);
                pages_freed += u64::from(run.n_pages);
            }
        }
        self.runs = kept;
        self.renumber_runs();
        pages_freed
    }

    /// Free a bump page's dead blocks; `true` when the whole page was released.
    fn sweep_page(&mut self, page: usize) -> bool {
        let base = (page as u32) << PAGE_BITS;
        let used = self.pages[page].used;
        let first = if page == 0 { GRAIN } else { 0 };
        let (mut any_live, mut any_small) = (false, false);
        let mut at = first;
        while at < used {
            let block = self.pages[page].block(at);
            if block.survives() {
                self.pages[page].set_block(at, block.unmarked());
                any_live = true;
            } else {
                any_small |= block.total() <= SMALL_MAX;
                if block.is_live() {
                    self.pages[page].set_block(at, block.killed());
                    self.bytes_in_use -= u64::from(block.total());
                    self.forget(base | at, block);
                }
            }
            at += block.total();
        }
        // The active page keeps its bump frontier and offers its small blocks for reuse.
        let active = self.active == Some(page as u32);
        if !any_live && !(active && any_small) {
            self.pages[page].release();
            if active {
                self.active = None;
            }
            return true;
        }
        let mut at = first;
        while at < used {
            let block = self.pages[page].block(at);
            debug_assert!(block.is_start());
            if !block.is_live() && block.total() <= SMALL_MAX {
                self.free[(block.total() / GRAIN) as usize - 1].push(base | at);
            }
            at += block.total();
        }
        false
    }

    /// Rebuild the free-page runs; returns how many merged two or more pages.
    pub(super) fn coalesce(&mut self) -> u64 {
        self.free_runs.clear();
        for (i, p) in self.pages.iter().enumerate() {
            if p.state != PageState::Free {
                continue;
            }
            match self.free_runs.last_mut() {
                Some((start, len)) if *start + *len == i as u32 => *len += 1,
                _ => self.free_runs.push((i as u32, 1)),
            }
        }
        self.free_runs.iter().filter(|&&(_, len)| len > 1).count() as u64
    }

    /// Objects queued for finalization and not yet completed.
    pub fn pending_finalization(&self) -> usize {
        self.live_blocks().filter(|(_, b)| b.fin() == FinState::Pending).count()
    }
}
