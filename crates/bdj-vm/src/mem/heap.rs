//! The paged heap: bump allocation, heap-wide size-class free lists and
//! contiguous multi-page runs for large objects. The collector lives in
//! `gc`.
//!
//! # Addresses
//!
//! A heap address is a 32-bit byte offset into one contiguous arena
//! (`page << 20 | offset`), so the interpreter reaches any field with a single
//! add. Objects never move. Address 0 is never an object; the 16 bytes there stay
//! zero, which lets a null receiver fail the class check of an inline cache
//! instead of needing a test of its own.
//!
//! # Objects and block words
//!
//! Every object starts on a [`GRAIN`] boundary with an 8-byte header:
//! `[class: u32][handle: u32]`. All other metadata sits outside the arena, in one
//! 32-bit block word per grain (see `block`): only the word of a block's
//! first grain is used. Finding an object from an address is one load, and a bad
//! address is rejected because its word is not a live block.
//!
//! Allocation paths, by rounded total size (`round_up(size + HEADER_LEN, 16)`):
//!
//! - small (up to 2 KiB): size-class free list, then bump in the active page;
//! - medium (up to 128 KiB): bump only; a dead one is a hole until its page dies;
//! - large: a run of whole pages, returned whole.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt;
use std::time::Instant;

use super::arena::Arena;
use super::block::{Block, FinState};
use super::refmap::RefMap;
use super::stats::HeapStats;
use super::MemError;
use crate::trace::Switch;

pub use super::heap_lock::HeapLock;
pub use super::stats::{GcReport, LayoutDebug, StatsSnapshot};

/// Bits in the offset field of an address: pages are 1 MiB.
pub const PAGE_BITS: u32 = 20;
pub const PAGE_SIZE: usize = 1 << PAGE_BITS;
pub const OFFSET_MASK: u32 = (1 << PAGE_BITS) - 1;
/// Largest page id expressible in the 32-bit address (4096 pages = 4 GiB).
pub const MAX_PAGE_ID: u32 = (1 << (32 - PAGE_BITS)) - 1;

/// Object header length: `[class: u32][handle: u32]`.
pub const HEADER_LEN: u32 = 8;
/// Offset of the header's handle word (0 until a handle is minted).
pub const HANDLE_OFF: u32 = 4;
/// Allocation grain (bytes): every total size is rounded up to this.
pub const GRAIN: u32 = 16;
/// Largest small total size (inclusive): 2 KiB, 128 size classes.
pub const SMALL_MAX: u32 = 2048;
pub const NUM_CLASSES: usize = (SMALL_MAX as usize) / (GRAIN as usize);
/// Totals above this take the run path.
pub const LARGE_THRESHOLD: u32 = 128 * 1024;
/// Offset of a run's object within its first page (keeps address 0 free).
pub const RUN_OBJ_OFFSET: u32 = GRAIN;

/// Default page cap: 256 MiB.
pub const DEFAULT_MAX_PAGES: usize = 256;
pub const DEFAULT_GC_FACTOR_NUM: u64 = 3;
pub const DEFAULT_GC_FACTOR_DEN: u64 = 2;

const GRAINS_PER_PAGE: usize = PAGE_SIZE / GRAIN as usize;

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PageState {
    /// On the free chain.
    Free,
    /// Has bump room left.
    Partial,
    /// Bump room exhausted, or part of a run.
    Full,
}

impl fmt::Display for PageState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

#[derive(Debug)]
pub(super) struct Page {
    pub(super) state: PageState,
    /// Bump frontier (bytes).
    pub(super) used: u32,
    /// `index into runs + 1` when the page belongs to a run.
    pub(super) run: u32,
    /// One [`Block`] word per grain; plain integers so a new page is lazily zeroed.
    blocks: Vec<u32>,
}

impl Page {
    #[inline]
    pub(super) fn block(&self, offset: u32) -> Block {
        Block::from_word(self.blocks[(offset / GRAIN) as usize])
    }

    #[inline]
    pub(super) fn set_block(&mut self, offset: u32, b: Block) {
        self.blocks[(offset / GRAIN) as usize] = b.word();
    }

    fn new() -> Page {
        Page {
            state: PageState::Free,
            used: 0,
            run: 0,
            blocks: vec![0; GRAINS_PER_PAGE],
        }
    }

    pub(super) fn release(&mut self) {
        let used = self.used.div_ceil(GRAIN) as usize;
        self.blocks[..used].fill(0);
        self.state = PageState::Free;
        self.used = 0;
        self.run = 0;
    }
}

/// One large object: `n_pages` contiguous pages holding `total` bytes.
#[derive(Copy, Clone, Debug)]
pub(super) struct Run {
    pub(super) start_page: u32,
    pub(super) n_pages: u32,
    pub(super) total: u32,
}

impl Run {
    pub(super) fn addr(&self) -> u32 {
        (self.start_page << PAGE_BITS) | RUN_OBJ_OFFSET
    }

    pub(super) fn pages(&self) -> std::ops::Range<usize> {
        self.start_page as usize..(self.start_page + self.n_pages) as usize
    }
}

#[derive(Copy, Clone, Debug)]
pub struct HeapConfig {
    /// Page-table cap, [`DEFAULT_MAX_PAGES`] by default. Addresses allow no more than `MAX_PAGE_ID
    /// + 1`.
    pub max_pages: usize,
    /// Collect once the bytes in use exceed the last live set times `gc_factor_num /
    /// gc_factor_den`.
    pub gc_factor_num: u64,
    pub gc_factor_den: u64,
    /// Never collect below this many bytes in use.
    pub min_gc_bytes: u64,
}

impl Default for HeapConfig {
    fn default() -> HeapConfig {
        HeapConfig {
            max_pages: DEFAULT_MAX_PAGES,
            gc_factor_num: DEFAULT_GC_FACTOR_NUM,
            gc_factor_den: DEFAULT_GC_FACTOR_DEN,
            min_gc_bytes: PAGE_SIZE as u64,
        }
    }
}

/// The paged heap. Shared access goes through [`HeapLock`].
#[derive(Debug)]
pub struct Heap {
    pub(super) cfg: HeapConfig,
    pub(super) arena: Arena,
    pub(super) pages: Vec<Page>,
    pub(super) runs: Vec<Run>,
    /// Coalesced free-page runs `(start, len)`, ascending.
    pub(super) free_runs: Vec<(u32, u32)>,
    /// Dead small blocks by size class (index `total / GRAIN - 1`).
    pub(super) free: Vec<Vec<u32>>,
    /// The page small and medium allocations bump in.
    pub(super) active: Option<u32>,
    pub(super) bytes_in_use: u64,
    pub(super) last_gc_live_bytes: u64,
    pub(super) last_gc_live_objects: u64,
    /// Collect at the next opportunity, however little was allocated.
    pub(super) collection_wanted: bool,
    pub(super) collect_always: bool,
    stress_points: Cell<u64>,
    next_identity: u32,
    pub(super) identities: HashMap<u32, u32>,
    /// Offsets of objects whose map is [`RefMap::SIDE`].
    pub(super) side_maps: HashMap<u32, Box<[u32]>>,
    pub(super) stats: HeapStats,
}

static COLLECT_ALWAYS: Switch = Switch::new("BODYJAR_VM_COLLECT_ALWAYS");

impl Heap {
    /// An empty heap; nothing is reserved until the first allocation.
    pub fn new(cfg: HeapConfig) -> Heap {
        Heap {
            cfg,
            arena: Arena::EMPTY,
            pages: Vec::new(),
            runs: Vec::new(),
            free_runs: Vec::new(),
            free: vec![Vec::new(); NUM_CLASSES],
            active: None,
            bytes_in_use: 0,
            last_gc_live_bytes: 0,
            last_gc_live_objects: 0,
            collection_wanted: false,
            collect_always: COLLECT_ALWAYS.is_on(),
            stress_points: Cell::new(0),
            next_identity: 1,
            identities: HashMap::new(),
            side_maps: HashMap::new(),
            stats: HeapStats::new(),
        }
    }

    /// The arena's base pointer: `base + addr` is an object's header. Null
    /// before the first allocation, stable until [`Heap::reset_session`].
    pub(crate) fn base(&self) -> *mut u8 {
        self.arena.base()
    }

    pub(super) fn reserve_arena(&mut self) -> Result<(), MemError> {
        if !self.arena.is_reserved() {
            let what = "heap reservation";
            self.arena = Arena::reserve(self.max_pages()).ok_or(MemError::OutOfMemory { what })?;
        }
        Ok(())
    }

    fn max_pages(&self) -> usize {
        self.cfg.max_pages.clamp(1, MAX_PAGE_ID as usize + 1)
    }

    /// The live block starting exactly at `addr`.
    #[inline]
    pub(super) fn block(&self, addr: u32) -> Option<Block> {
        if !addr.is_multiple_of(GRAIN) {
            return None;
        }
        let b = self.pages.get((addr >> PAGE_BITS) as usize)?.block(addr & OFFSET_MASK);
        b.is_live().then_some(b)
    }

    #[inline]
    pub(super) fn set_block(&mut self, addr: u32, b: Block) {
        self.pages[(addr >> PAGE_BITS) as usize].set_block(addr & OFFSET_MASK, b);
    }

    /// Every live object, by address.
    pub(super) fn live_blocks(&self) -> impl Iterator<Item = (u32, Block)> + '_ {
        self.pages.iter().enumerate().flat_map(|(i, page)| {
            let base = (i as u32) << PAGE_BITS;
            let mut at = if i == 0 || page.run != 0 { GRAIN } else { 0 };
            std::iter::from_fn(move || {
                while at < page.used {
                    let (here, b) = (at, page.block(at));
                    // A run is one block; its later pages hold no block words.
                    at = if page.run != 0 { page.used } else { at + b.total() };
                    if b.is_live() {
                        return Some((base | here, b));
                    }
                }
                None
            })
        })
    }

    /// Total bytes (header included) of the live object at `addr`.
    #[inline]
    pub(super) fn total_of(&self, addr: u32) -> Option<u32> {
        let b = self.block(addr)?;
        if b.is_run() {
            let run = self.pages[(addr >> PAGE_BITS) as usize].run;
            return self.runs.get(run.checked_sub(1)? as usize).map(|r| r.total);
        }
        Some(b.total())
    }

    /// Arena position of `len` bytes at `offset` inside the object at `addr`.
    #[inline]
    fn span(&self, addr: u32, offset: u32, len: u32) -> Result<u32, MemError> {
        let total = self.total_of(addr).ok_or(MemError::InvalidAddress)?;
        match offset.checked_add(len) {
            Some(end) if end <= total => Ok(addr + offset),
            _ => Err(MemError::InvalidAddress),
        }
    }

    /// Borrow `len` bytes at `offset` inside the object at `addr`.
    #[inline]
    pub fn slice(&self, addr: u32, offset: u32, len: u32) -> Result<&[u8], MemError> {
        let at = self.span(addr, offset, len)?;
        self.arena.bytes(at, len).ok_or(MemError::Internal)
    }

    #[inline]
    pub fn slice_mut(&mut self, addr: u32, offset: u32, len: u32) -> Result<&mut [u8], MemError> {
        let at = self.span(addr, offset, len)?;
        self.arena.bytes_mut(at, len).ok_or(MemError::Internal)
    }

    pub fn read_bytes(&self, addr: u32, offset: u32, len: u32) -> Result<Vec<u8>, MemError> {
        self.slice(addr, offset, len).map(<[u8]>::to_vec)
    }

    #[inline]
    pub fn write_bytes(&mut self, addr: u32, offset: u32, bytes: &[u8]) -> Result<(), MemError> {
        let len = u32::try_from(bytes.len()).map_err(|_| MemError::InvalidAddress)?;
        self.slice_mut(addr, offset, len)?.copy_from_slice(bytes);
        Ok(())
    }

    #[inline]
    fn read_word<const N: usize>(&self, addr: u32, offset: u32) -> Result<[u8; N], MemError> {
        let s = self.slice(addr, offset, N as u32)?;
        s.try_into().map_err(|_| MemError::Internal)
    }

    #[inline]
    pub fn read_u32(&self, addr: u32, offset: u32) -> Result<u32, MemError> {
        self.read_word(addr, offset).map(u32::from_le_bytes)
    }

    #[inline]
    pub fn write_u32(&mut self, addr: u32, offset: u32, v: u32) -> Result<(), MemError> {
        self.write_bytes(addr, offset, &v.to_le_bytes())
    }

    pub fn read_u64(&self, addr: u32, offset: u32) -> Result<u64, MemError> {
        self.read_word(addr, offset).map(u64::from_le_bytes)
    }

    pub fn write_u64(&mut self, addr: u32, offset: u32, v: u64) -> Result<(), MemError> {
        self.write_bytes(addr, offset, &v.to_le_bytes())
    }

    /// Read a reference slot (a heap address, 0 = null).
    pub fn read_ref(&self, addr: u32, offset: u32) -> Result<u32, MemError> {
        self.read_u32(addr, offset)
    }

    /// Write a reference slot (a heap address, 0 = null).
    pub fn write_ref(&mut self, addr: u32, offset: u32, value: u32) -> Result<(), MemError> {
        self.write_u32(addr, offset, value)
    }

    pub fn read_u16_slice(&self, addr: u32, offset: u32, n: u32) -> Result<Vec<u16>, MemError> {
        let bytes = self.slice(addr, offset, n.checked_mul(2).ok_or(MemError::InvalidAddress)?)?;
        Ok(bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect())
    }

    pub fn write_u16_slice(&mut self, addr: u32, offset: u32, units: &[u16]) -> Result<(), MemError> {
        let len = u32::try_from(units.len() * 2).map_err(|_| MemError::InvalidAddress)?;
        let out = self.slice_mut(addr, offset, len)?;
        for (dst, u) in out.as_chunks_mut::<2>().0.iter_mut().zip(units) {
            *dst = u.to_le_bytes();
        }
        Ok(())
    }

    /// Allocate `size` payload bytes for `class`. `refs` lists the byte offsets
    /// (from the header) of the object's reference slots. The payload is zeroed.
    pub fn alloc(&mut self, size: u32, class: u32, refs: &[u32]) -> Result<u32, MemError> {
        let total = total_size(size)?;
        for &off in refs {
            if off.checked_add(4).is_none_or(|e| e > total) {
                return Err(MemError::InvalidRefOffset);
            }
        }
        let map = RefMap::intern(refs);
        let addr = self.alloc_mapped(size, class, map)?;
        if map == RefMap::SIDE {
            self.side_maps.insert(addr, refs.into());
        }
        Ok(addr)
    }

    /// [`Heap::alloc`] with an already interned reference map.
    #[inline]
    pub(crate) fn alloc_mapped(&mut self, size: u32, class: u32, map: RefMap) -> Result<u32, MemError> {
        let total = total_size(size)?;
        let addr = if total <= SMALL_MAX {
            match self.free[(total / GRAIN) as usize - 1].pop() {
                Some(addr) => {
                    self.stats.free_list_hits += 1;
                    addr
                }
                None => self.bump(total)?,
            }
        } else if total <= LARGE_THRESHOLD {
            self.bump(total)?
        } else {
            return self.alloc_large(total, class, map);
        };
        self.set_block(addr, Block::live(total, map));
        let bytes = self.arena.bytes_mut(addr, total).ok_or(MemError::Internal)?;
        clear(bytes);
        bytes[..4].copy_from_slice(&class.to_le_bytes());
        self.count_alloc(total);
        Ok(addr)
    }

    #[inline]
    fn count_alloc(&mut self, total: u32) {
        self.bytes_in_use += u64::from(total);
        self.stats.peak_bytes_in_use = self.stats.peak_bytes_in_use.max(self.bytes_in_use);
        self.stats.alloc_bytes += u64::from(total);
        self.stats.alloc_objects += 1;
    }

    #[inline]
    fn bump(&mut self, total: u32) -> Result<u32, MemError> {
        let page = match self.active {
            Some(a) if self.pages[a as usize].used + total <= PAGE_SIZE as u32 => a,
            _ => self.next_bump_page(total)?,
        };
        let p = &mut self.pages[page as usize];
        let off = p.used;
        p.used += total;
        if p.used == PAGE_SIZE as u32 {
            p.state = PageState::Full;
        }
        Ok((page << PAGE_BITS) | off)
    }

    /// The active page is out of room: make another page with room active.
    #[cold]
    fn next_bump_page(&mut self, total: u32) -> Result<u32, MemError> {
        // Medium holes make pages with a lot of bump room left worth revisiting.
        if total > SMALL_MAX {
            let fits = |p: &Page| p.state == PageState::Partial && p.used + total <= PAGE_SIZE as u32;
            if let Some(i) = self.pages.iter().position(fits) {
                self.active = Some(i as u32);
                return Ok(i as u32);
            }
        }
        let page = self.take_pages(1, "page")?;
        let p = &mut self.pages[page as usize];
        p.state = PageState::Partial;
        p.used = if page == 0 { GRAIN } else { 0 };
        self.active = Some(page);
        Ok(page)
    }

    /// Take `n` contiguous free pages, growing the page table if needed.
    fn take_pages(&mut self, n: u32, what: &'static str) -> Result<u32, MemError> {
        if let Some(pos) = self.free_runs.iter().position(|&(_, len)| len >= n) {
            let (start, len) = self.free_runs[pos];
            if len == n {
                self.free_runs.remove(pos);
            } else {
                self.free_runs[pos] = (start + n, len - n);
            }
            return Ok(start);
        }
        let start = self.pages.len();
        if start + n as usize > self.max_pages() {
            return Err(MemError::OutOfMemory { what });
        }
        self.reserve_arena()?;
        self.pages.resize_with(start + n as usize, Page::new);
        Ok(start as u32)
    }

    fn alloc_large(&mut self, total: u32, class: u32, map: RefMap) -> Result<u32, MemError> {
        const WHAT: &str = "large-object run";
        let t0 = Instant::now();
        let n_pages = total
            .checked_add(RUN_OBJ_OFFSET)
            .ok_or(MemError::OutOfMemory { what: WHAT })?
            .div_ceil(PAGE_SIZE as u32);
        let start_page = self.take_pages(n_pages, WHAT)?;
        let run = Run { start_page, n_pages, total };
        self.runs.push(run);
        let id = self.runs.len() as u32;
        for p in &mut self.pages[run.pages()] {
            p.state = PageState::Full;
            p.used = PAGE_SIZE as u32;
            p.run = id;
        }
        let addr = run.addr();
        self.set_block(addr, Block::live_run(map));
        let bytes = self.arena.bytes_mut(addr, total).ok_or(MemError::Internal)?;
        bytes.fill(0);
        bytes[..4].copy_from_slice(&class.to_le_bytes());
        self.count_alloc(total);
        let ns = t0.elapsed().as_nanos() as u64;
        self.stats.large_allocs += 1;
        self.stats.large_bytes += u64::from(total);
        self.stats.large_total_ns += ns;
        self.stats.large_max_ns = self.stats.large_max_ns.max(ns);
        Ok(addr)
    }

    /// Free the object at `addr` now. `false` when there is none.
    pub fn dealloc(&mut self, addr: u32) -> bool {
        let Some(block) = self.block(addr) else {
            return false;
        };
        self.forget(addr, block);
        if block.is_run() {
            let id = self.pages[(addr >> PAGE_BITS) as usize].run as usize - 1;
            let run = self.runs.remove(id);
            self.bytes_in_use -= u64::from(run.total);
            self.release_run(run);
            self.renumber_runs();
            self.coalesce();
        } else {
            self.bytes_in_use -= u64::from(block.total());
            self.set_block(addr, block.killed());
            if block.total() <= SMALL_MAX {
                self.free[(block.total() / GRAIN) as usize - 1].push(addr);
            }
        }
        true
    }

    /// Drop the side-table entries of a dying object.
    pub(super) fn forget(&mut self, addr: u32, block: Block) {
        if block.has_identity() {
            self.identities.remove(&addr);
        }
        if block.map() == RefMap::SIDE {
            self.side_maps.remove(&addr);
        }
    }

    pub(super) fn release_run(&mut self, run: Run) {
        for p in &mut self.pages[run.pages()] {
            p.release();
        }
    }

    pub(super) fn renumber_runs(&mut self) {
        for (i, run) in self.runs.iter().enumerate() {
            for p in &mut self.pages[run.pages()] {
                p.run = i as u32 + 1;
            }
        }
    }

    /// The object's identity hash, assigned on first use.
    pub fn assign_identity(&mut self, addr: u32) -> Result<u32, MemError> {
        let block = self.block(addr).ok_or(MemError::InvalidAddress)?;
        if let Some(&id) = self.identities.get(&addr).filter(|_| block.has_identity()) {
            return Ok(id);
        }
        let id = self.next_identity;
        self.next_identity = self.next_identity.checked_add(1).unwrap_or(1);
        self.identities.insert(addr, id);
        self.set_block(addr, block.with_identity());
        Ok(id)
    }

    /// The assigned identity (0 = none yet); `None` when there is no object.
    pub fn identity_of(&self, addr: u32) -> Option<u32> {
        let b = self.block(addr)?;
        Some(if b.has_identity() { self.identities.get(&addr).copied().unwrap_or(0) } else { 0 })
    }

    /// Move a pending object to finalized; `false` if it was not pending.
    pub fn set_finalized(&mut self, addr: u32) -> bool {
        self.transition_fin(addr, FinState::Finalized)
    }

    /// Undo a pending mark whose hand-off failed, so a later cycle retries.
    pub fn discard_finalization(&mut self, addr: u32) {
        self.transition_fin(addr, FinState::None);
    }

    fn transition_fin(&mut self, addr: u32, to: FinState) -> bool {
        match self.block(addr) {
            Some(b) if b.fin() == FinState::Pending => {
                self.set_block(addr, b.with_fin(to));
                true
            }
            _ => false,
        }
    }

    /// In-use bytes (live plus garbage).
    pub fn bytes_in_use(&self) -> u64 {
        self.bytes_in_use
    }

    /// Test mode, not in release builds: collect at every safepoint, but ever more
    /// rarely in a long run, whose loops would take hours.
    #[inline(always)]
    pub(crate) fn collects_always(&self) -> bool {
        cfg!(debug_assertions) && self.collect_always && {
            let n = self.stress_points.get() + 1;
            self.stress_points.set(n);
            n.is_multiple_of(1 + n / 1000)
        }
    }

    /// Has the heap grown enough since the last collection to run another?
    pub fn should_collect(&self) -> bool {
        let num = self.cfg.gc_factor_num.max(1);
        let den = self.cfg.gc_factor_den.max(1);
        let threshold = (self.last_gc_live_bytes.saturating_mul(num) / den).max(self.cfg.min_gc_bytes);
        self.collection_wanted || self.bytes_in_use > threshold
    }

    /// Drop every object and page at once (session teardown). Not a collection:
    /// cumulative counters keep their values.
    pub fn reset_session(&mut self) {
        self.arena = Arena::EMPTY;
        self.pages.clear();
        self.runs.clear();
        self.free_runs.clear();
        self.free.iter_mut().for_each(Vec::clear);
        self.active = None;
        self.bytes_in_use = 0;
        self.last_gc_live_bytes = 0;
        self.last_gc_live_objects = 0;
        self.identities.clear();
        self.side_maps.clear();
    }

    /// Page-level view for tests and measurements.
    pub fn layout_debug(&self) -> LayoutDebug {
        LayoutDebug {
            pages_total: self.pages.len(),
            page_states: self.pages.iter().map(|p| p.state).collect(),
            free_runs: self.free_runs.clone(),
            runs: self.runs.len(),
            bytes_in_use: self.bytes_in_use,
            live_objects_estimate: self.live_blocks().count(),
        }
    }

    pub fn snapshot(&self, stalls: u64, stall_ns: u64) -> StatsSnapshot {
        let elapsed_ns = self.stats.started.elapsed().as_nanos() as u64;
        let secs = (elapsed_ns as f64) / 1e9;
        let rate = |n: u64| if secs > 0.0 { n as f64 / secs } else { 0.0 };
        let mut pauses = self.stats.pauses_ns.clone();
        pauses.sort_unstable();
        let pct = |p: f64| -> u64 {
            if pauses.is_empty() {
                0
            } else {
                let rank = ((p / 100.0) * pauses.len() as f64).ceil() as usize;
                pauses[rank.saturating_sub(1).min(pauses.len() - 1)]
            }
        };
        let free_pages = self
            .pages
            .iter()
            .filter(|p| p.state == PageState::Free)
            .count() as u64;
        let largest_free_run = self.free_runs.iter().map(|&(_, l)| l).max().unwrap_or(0);
        StatsSnapshot {
            elapsed_ns,
            alloc_bytes: self.stats.alloc_bytes,
            alloc_objects: self.stats.alloc_objects,
            alloc_bytes_per_sec: rate(self.stats.alloc_bytes),
            alloc_objects_per_sec: rate(self.stats.alloc_objects),
            bytes_in_use: self.bytes_in_use,
            peak_bytes_in_use: self.stats.peak_bytes_in_use,
            gc_count: self.stats.gc_count,
            live_objects: self.last_gc_live_objects,
            live_bytes: self.last_gc_live_bytes,
            pause_p50_ns: pct(50.0),
            pause_p95_ns: pct(95.0),
            pause_p99_ns: pct(99.0),
            pause_max_ns: pauses.last().copied().unwrap_or(0),
            mark_objects: self.stats.mark_objects,
            mark_objects_per_sec: if self.stats.mark_ns > 0 {
                (self.stats.mark_objects as f64) / ((self.stats.mark_ns as f64) / 1e9)
            } else {
                0.0
            },
            sweep_pages: self.stats.sweep_pages,
            sweep_pages_per_sec: if self.stats.sweep_ns > 0 {
                (self.stats.sweep_pages as f64) / ((self.stats.sweep_ns as f64) / 1e9)
            } else {
                0.0
            },
            large_allocs: self.stats.large_allocs,
            large_bytes: self.stats.large_bytes,
            large_max_ns: self.stats.large_max_ns,
            large_avg_ns: self.stats.large_total_ns.checked_div(self.stats.large_allocs).unwrap_or(0),
            pages_total: self.pages.len() as u64,
            free_pages,
            largest_free_run_pages: largest_free_run as u64,
            coalesce_hits: self.stats.coalesce_hits,
            free_list_hits: self.stats.free_list_hits,
            alloc_stalls: stalls,
            alloc_stall_ns: stall_ns,
        }
    }
}

fn total_size(size: u32) -> Result<u32, MemError> {
    size.checked_add(HEADER_LEN)
        .and_then(|n| n.checked_next_multiple_of(GRAIN))
        .ok_or(MemError::AllocationTooLarge)
}

/// Zero a block. Small sizes are spelled out because a `memset` call costs more
/// than the whole rest of the allocation.
#[inline]
fn clear(bytes: &mut [u8]) {
    const G: usize = GRAIN as usize;
    match bytes.len() {
        G => bytes.copy_from_slice(&[0; G]),
        n if n == 2 * G => bytes.copy_from_slice(&[0; 2 * G]),
        n if n == 3 * G => bytes.copy_from_slice(&[0; 3 * G]),
        n if n == 4 * G => bytes.copy_from_slice(&[0; 4 * G]),
        _ => bytes.fill(0),
    }
}
