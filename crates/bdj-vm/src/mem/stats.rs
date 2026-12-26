//! Heap instrumentation: the per-collection report, the cumulative counters and
//! the read-outs built from them.

use std::time::Instant;

use super::heap::PageState;

#[derive(Copy, Clone, Debug, Default)]
pub struct GcReport {
    pub marked_objects: u64,
    pub mark_ns: u64,
    pub sweep_ns: u64,
    /// Pages that became free, those of large objects included.
    pub pages_freed: u64,
    /// Runs of two or more adjacent free pages after the sweep.
    pub coalesce_hits: u64,
    pub live_objects: u64,
    /// Live (in-use) bytes after sweep.
    pub live_bytes: u64,
    pub pause_ns: u64,
    /// Roots skipped because they were not valid object starts.
    pub skipped_roots: u64,
    /// Local handles of dead objects that were freed. Always 0 for `Heap::collect`, which leaves
    /// the handles alone.
    pub handles_reclaimed: u64,
}

#[derive(Debug)]
pub struct HeapStats {
    pub(super) started: Instant,
    pub(super) alloc_bytes: u64,
    pub(super) alloc_objects: u64,
    pub(super) gc_count: u64,
    pub(super) peak_bytes_in_use: u64,
    pub(super) pauses_ns: Vec<u64>,
    pub(super) mark_objects: u64,
    pub(super) mark_ns: u64,
    pub(super) sweep_pages: u64,
    pub(super) sweep_ns: u64,
    pub(super) large_allocs: u64,
    pub(super) large_bytes: u64,
    pub(super) large_max_ns: u64,
    pub(super) large_total_ns: u64,
    pub(super) coalesce_hits: u64,
    pub(super) free_list_hits: u64,
}

/// Pause percentiles cover this many of the latest pauses.
const PAUSE_HISTORY_CAP: usize = 4096;

impl HeapStats {
    pub(super) fn new() -> HeapStats {
        HeapStats {
            started: Instant::now(),
            alloc_bytes: 0,
            alloc_objects: 0,
            gc_count: 0,
            peak_bytes_in_use: 0,
            pauses_ns: Vec::new(),
            mark_objects: 0,
            mark_ns: 0,
            sweep_pages: 0,
            sweep_ns: 0,
            large_allocs: 0,
            large_bytes: 0,
            large_max_ns: 0,
            large_total_ns: 0,
            coalesce_hits: 0,
            free_list_hits: 0,
        }
    }

    pub(super) fn record_pause(&mut self, ns: u64) {
        if self.pauses_ns.len() == PAUSE_HISTORY_CAP {
            self.pauses_ns.remove(0);
        }
        self.pauses_ns.push(ns);
    }
}

#[derive(Copy, Clone, Debug, Default)]
pub struct StatsSnapshot {
    pub elapsed_ns: u64,
    pub alloc_bytes: u64,
    pub alloc_objects: u64,
    pub alloc_bytes_per_sec: f64,
    pub alloc_objects_per_sec: f64,
    /// Live objects plus garbage.
    pub bytes_in_use: u64,
    pub peak_bytes_in_use: u64,
    pub gc_count: u64,
    /// After the last collection.
    pub live_objects: u64,
    /// After the last collection.
    pub live_bytes: u64,
    pub pause_p50_ns: u64,
    pub pause_p95_ns: u64,
    pub pause_p99_ns: u64,
    /// Longest of the pauses the percentiles cover.
    pub pause_max_ns: u64,
    pub mark_objects: u64,
    /// Per second of marking, not of wall time.
    pub mark_objects_per_sec: f64,
    pub sweep_pages: u64,
    /// Per second of sweeping, not of wall time.
    pub sweep_pages_per_sec: f64,
    /// Allocations that took a run of whole pages.
    pub large_allocs: u64,
    pub large_bytes: u64,
    pub large_max_ns: u64,
    pub large_avg_ns: u64,
    pub pages_total: u64,
    pub free_pages: u64,
    /// Length of the longest run of free pages.
    pub largest_free_run_pages: u64,
    /// Sum of [`GcReport::coalesce_hits`] over all collections.
    pub coalesce_hits: u64,
    /// Small allocations served from a free list.
    pub free_list_hits: u64,
    /// Times a thread had to wait for the heap lock.
    pub alloc_stalls: u64,
    pub alloc_stall_ns: u64,
}

#[derive(Debug)]
pub struct LayoutDebug {
    pub pages_total: usize,
    /// By page id.
    pub page_states: Vec<PageState>,
    /// Runs of free pages as `(start, len)`.
    pub free_runs: Vec<(u32, u32)>,
    /// Number of large objects.
    pub runs: usize,
    pub bytes_in_use: u64,
    /// Garbage not yet collected counts too.
    pub live_objects_estimate: usize,
}
