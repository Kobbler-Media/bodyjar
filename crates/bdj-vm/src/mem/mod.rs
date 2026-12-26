//! The memory core: a paged, non-moving mark-sweep heap plus the handle table
//! that Java references are resolved through.
//!
//! | module | role |
//! |---|---|
//! | [`heap`] | addresses, object headers, allocation, the heap lock |
//! | `arena` | the contiguous backing store |
//! | `block` | the out-of-line block word (size, liveness, mark, reference map id) |
//! | `refmap` | interned reference maps |
//! | `gc` | mark, finalizer scan, sweep |
//! | [`handles`] | generation-checked 32-bit handles with local/global flags |
//! | [`objmodel`] | object encodings and allocation helpers |
//! | [`owner`] | the single-owner cell behind the heap and table locks |
//!
//! [`MemoryCore`] ties them together.

mod arena;
mod block;
mod direct;
mod gc;
mod groups;
pub mod handles;
pub mod heap;
mod heap_lock;
mod locals;
pub mod objmodel;
pub mod owner;
mod refmap;
mod stats;

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) use groups::Group;
pub(crate) use locals::LocalsMark;
use owner::{OwnGuard, OwnerCell};

pub use handles::{HandleTable, JRef};
pub use heap::{Heap, HeapConfig, HeapLock, PageState};
pub use refmap::RefMap;
pub use stats::{GcReport, HeapStats, LayoutDebug, StatsSnapshot};

/// Every failure is an error rather than a panic, as crafted bytecode can cause most of them.
#[derive(Debug)]
pub enum MemError {
    OutOfMemory {
        what: &'static str,
    },
    /// Larger than anything the heap can hold.
    AllocationTooLarge,
    /// A reference slot does not fit inside the object.
    InvalidRefOffset,
    /// Not the start of a live object.
    InvalidAddress,
    /// The handle's slot was freed or reused.
    StaleHandle,
    NullHandle,
    NegativeArraySize {
        size: i32,
    },
    /// All 24-bit handle indices are in use.
    HandleExhausted,
    /// A broken invariant; should be unreachable.
    Internal,
}

impl fmt::Display for MemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MemError::OutOfMemory { what } => write!(f, "OutOfMemoryError: {what}"),
            MemError::AllocationTooLarge => write!(f, "OutOfMemoryError: allocation too large"),
            MemError::InvalidRefOffset => write!(f, "internal: invalid ref offset"),
            MemError::InvalidAddress => write!(f, "internal: invalid heap address"),
            MemError::StaleHandle => write!(f, "internal: stale handle (generation mismatch)"),
            MemError::NullHandle => write!(f, "internal: null handle"),
            MemError::NegativeArraySize { size } => {
                write!(f, "NegativeArraySizeError: {size}")
            }
            MemError::HandleExhausted => write!(f, "OutOfMemoryError: handle table exhausted"),
            MemError::Internal => write!(f, "internal: memory-core invariant violation"),
        }
    }
}

impl std::error::Error for MemError {}

/// What [`MemoryCore::builder_state`] read from a `StringBuilder`.
pub struct BuilderState {
    /// Address of the value array, 0 = null.
    pub value_word: u32,
    /// Class id of the value array, 0 when it is null.
    pub value_class_id: u32,
    /// Length of the value array as stored, 0 when it is null.
    pub value_len: u32,
    /// The first `count` units. Empty when the array is null or the length or count is invalid.
    pub units: Vec<u16>,
    pub count_word: u32,
}

/// A heap and its handle table.
///
/// Lock order: the heap, then the table. Everything that changes the table holds the heap lock too,
/// so a collection never sees half an allocation. Both locks are re-entrant per thread.
#[derive(Debug)]
pub struct MemoryCore {
    heap: Arc<HeapLock>,
    handles: Arc<OwnerCell<HandleTable>>,
    locals: locals::Locals,
}

impl Clone for MemoryCore {
    /// The clone shares the heap and the handle table, but keeps its own list of local references.
    fn clone(&self) -> MemoryCore {
        MemoryCore {
            heap: Arc::clone(&self.heap),
            handles: Arc::clone(&self.handles),
            locals: locals::Locals::new(),
        }
    }
}

impl MemoryCore {
    pub fn new(cfg: HeapConfig) -> MemoryCore {
        MemoryCore {
            heap: Arc::new(HeapLock::new(cfg)),
            handles: Arc::new(OwnerCell::new(HandleTable::new())),
            locals: locals::Locals::new(),
        }
    }

    /// Lock the handle table. Take the heap lock first.
    fn table(&self) -> OwnGuard<'_, HandleTable> {
        self.handles.enter()
    }

    /// Allocate `size` payload bytes and mint a local handle. `refs` are the offsets of the
    /// reference slots, see [`Heap::alloc`].
    pub fn alloc(&mut self, size: u32, class: u32, refs: &[u32]) -> Result<JRef, MemError> {
        let mut h = self.heap.lock();
        let addr = h.alloc(size, class, refs)?;
        self.mint(&mut h, addr, false)
    }

    /// [`MemoryCore::alloc`] with an already interned reference map.
    #[inline]
    pub fn alloc_mapped(&mut self, size: u32, class: u32, map: RefMap) -> Result<JRef, MemError> {
        let mut h = self.heap.lock();
        let addr = h.alloc_mapped(size, class, map)?;
        self.mint(&mut h, addr, false)
    }

    /// Mint the handle of a fresh object and record it in the header.
    fn mint(&self, h: &mut Heap, addr: u32, global: bool) -> Result<JRef, MemError> {
        let minted = self.table().add(addr, global);
        match minted {
            Ok(r) => {
                h.write_u32(addr, heap::HANDLE_OFF, r.0)?;
                self.record(r);
            }
            Err(_) => {
                h.dealloc(addr);
            }
        }
        minted
    }

    /// The handle of the live object at `addr`: the one minted last, or a new local
    /// one when it has none. `None` when no object is there.
    pub fn handle_for_addr(&self, addr: u32) -> Option<JRef> {
        let r = self.handle_at(addr)?;
        self.record(r);
        Some(r)
    }

    /// [`Self::handle_for_addr`] for code that keeps no reference across a safepoint.
    pub(crate) fn handle_at(&self, addr: u32) -> Option<JRef> {
        let mut h = self.heap.lock();
        let r = JRef(h.read_u32(addr, heap::HANDLE_OFF).ok()?);
        if self.table().resolve(r).ok() == Some(addr) {
            return Some(r);
        }
        let r = self.table().add(addr, false).ok()?;
        h.write_u32(addr, heap::HANDLE_OFF, r.0).ok()?;
        Some(r)
    }

    /// Collect everything not reachable from `roots` or a global handle. Unresolvable roots are
    /// skipped. Handles of dead objects are not freed.
    pub fn collect(&self, roots: &[JRef]) -> GcReport {
        let mut h = self.heap.lock();
        let addrs = self.root_addrs(roots);
        h.collect(&addrs)
    }

    /// [`MemoryCore::collect`], or `None` when the heap has not grown enough.
    pub fn collect_if_needed(&self, roots: &[JRef]) -> Option<GcReport> {
        let mut h = self.heap.lock();
        if !h.should_collect() {
            return None;
        }
        let addrs = self.root_addrs(roots);
        Some(h.collect(&addrs))
    }

    /// Whether a collection is due. Cheap enough to ask before gathering roots.
    pub fn pressure(&self) -> bool {
        self.heap.lock().should_collect()
    }

    /// Collect at every safepoint, to find references nothing keeps. No effect in
    /// builds without debug assertions. `BODYJAR_VM_COLLECT_ALWAYS` turns it on for all.
    pub(crate) fn set_collect_always(&self, on: bool) {
        self.heap.lock().collect_always = on;
    }

    #[inline(always)]
    pub(crate) fn collects_always(&self) -> bool {
        cfg!(debug_assertions) && self.heap.lock().collects_always()
    }

    /// The addresses of `roots` and of all global handles.
    fn root_addrs(&self, roots: &[JRef]) -> Vec<u32> {
        let mut addrs: Vec<u32> = Vec::with_capacity(roots.len());
        let t = self.table();
        for &r in roots {
            if let Ok(addr) = t.resolve(r) {
                addrs.push(addr);
            }
        }
        addrs.extend(t.live_global_addrs());
        addrs
    }

    /// [`MemoryCore::collect`] that also frees the local handles of dead objects.
    pub fn collect_with_reclaim(&mut self, roots: &[JRef]) -> GcReport {
        let mut h = self.heap.lock();
        self.cycle(&mut h, roots, &HashSet::new(), &mut []).0
    }

    /// Mark, reclaim dead local handles, sweep. Also returns the addresses newly
    /// queued for finalization.
    fn cycle(
        &self,
        h: &mut Heap,
        roots: &[JRef],
        finalizable: &HashSet<u32>,
        groups: &mut [Group],
    ) -> (GcReport, Vec<u32>) {
        let mut cycle = h.mark(&self.root_addrs(roots));
        self.mark_groups(h, &mut cycle, groups);
        let queued = h.queue_finalizable(&mut cycle, finalizable);
        self.mark_groups(h, &mut cycle, groups);
        let reclaimed = self.table().reclaim_dead_locals(|addr| h.is_marked(addr));
        let mut report = h.sweep(cycle);
        report.handles_reclaimed = reclaimed as u64;
        (report, queued)
    }

    /// Make the next [`Self::pressure`] check ask for a collection.
    pub fn want_collection(&self) {
        self.heap.lock().collection_wanted = true;
    }

    /// [`MemoryCore::collect_with_reclaim`], or `None` when the heap has not grown enough.
    pub fn collect_if_needed_with_reclaim(&mut self, roots: &[JRef]) -> Option<GcReport> {
        let mut h = self.heap.lock();
        h.should_collect().then(|| self.cycle(&mut h, roots, &HashSet::new(), &mut []).0)
    }

    /// [`MemoryCore::collect_if_needed_with_reclaim`] that also returns the unreachable objects to
    /// run `finalize()` on. Their handles are global until [`MemoryCore::finalize_completed`].
    ///
    /// `finalizable` holds the ids of the classes that declare or inherit `finalize()`.
    pub fn collect_if_needed_finalize(
        &mut self,
        roots: &[JRef],
        finalizable: &HashSet<u32>,
    ) -> Option<(GcReport, Vec<JRef>)> {
        self.collect_groups_if_needed(roots, finalizable, &mut [])
    }

    /// The same, deciding which of `groups` live.
    pub(crate) fn collect_groups_if_needed(
        &mut self,
        roots: &[JRef],
        finalizable: &HashSet<u32>,
        groups: &mut [Group],
    ) -> Option<(GcReport, Vec<JRef>)> {
        let mut h = self.heap.lock();
        if !h.should_collect() {
            return None;
        }
        let (report, newly) = self.cycle(&mut h, roots, finalizable, groups);
        let mut queued: Vec<JRef> = Vec::with_capacity(newly.len());
        for addr in newly {
            let known = JRef(h.read_u32(addr, heap::HANDLE_OFF).unwrap_or(0));
            let global = if self.table().resolve(known).ok() == Some(addr) {
                self.table().promote_global(known).map(|()| known)
            } else {
                let minted = self.table().add(addr, true);
                minted.and_then(|r| h.write_u32(addr, heap::HANDLE_OFF, r.0).map(|()| r))
            };
            match global {
                Ok(r) => queued.push(r),
                // Table full: leave the object for a later cycle.
                Err(_) => h.discard_finalization(addr),
            }
        }
        Some((report, queued))
    }

    /// `finalize()` has returned for `r`: it never runs again for this object, and the object is no
    /// root any more. The handle stays valid, because `finalize()` may have stored it.
    pub fn finalize_completed(&mut self, r: JRef) -> Result<(), MemError> {
        let mut h = self.heap.lock();
        let addr = self.table().resolve(r)?;
        h.set_finalized(addr);
        self.table().demote_global(r)
    }

    /// The identity hash of `r`, assigned on first use.
    pub fn assign_identity(&mut self, r: JRef) -> Result<u32, MemError> {
        // Resolved under the heap lock, so that the address cannot be reused in between.
        let mut h = self.heap.lock();
        let addr = self.table().resolve(r)?;
        h.assign_identity(addr)
    }

    /// Allocate an object with a global handle, which is a collection root.
    pub fn alloc_global(&mut self, size: u32, class: u32, refs: &[u32]) -> Result<JRef, MemError> {
        let mut h = self.heap.lock();
        let addr = h.alloc(size, class, refs)?;
        self.mint(&mut h, addr, true)
    }

    /// Free a handle's slot. The object goes with the next collection that finds it unreachable.
    pub fn delete(&mut self, r: JRef) -> Result<(), MemError> {
        let _h = self.heap.lock();
        self.table().delete(r)
    }

    /// Mint a second, global handle for the object. References read from the heap give the new
    /// handle from then on, and it does not compare equal to `r`. Use [`Self::promote_global`] to
    /// keep the identity.
    pub fn globalize(&self, r: JRef) -> Result<JRef, MemError> {
        let mut h = self.heap.lock();
        let addr = self.table().resolve(r)?;
        let twin = self.table().add(addr, true)?;
        h.write_u32(addr, heap::HANDLE_OFF, twin.0)?;
        Ok(twin)
    }

    /// Make `r` itself a collection root. All copies of the handle stay valid.
    pub fn promote_global(&self, r: JRef) -> Result<(), MemError> {
        let _h = self.heap.lock();
        self.table().promote_global(r)
    }

    /// Undo [`Self::promote_global`]. All copies of the handle stay valid.
    pub fn demote_global(&self, r: JRef) -> Result<(), MemError> {
        let _h = self.heap.lock();
        self.table().demote_global(r)
    }

    /// The heap address of `r`. Fails for null and for stale handles.
    #[inline]
    pub fn resolve(&self, r: JRef) -> Result<u32, MemError> {
        if let Some(res) = self.owned_resolve(r) {
            return res;
        }
        let _h = self.heap.lock();
        self.table().resolve(r)
    }

    /// Read the 4-byte word at `off` in `r`. Resolving and reading are one critical section, as are
    /// those of the accessors below.
    #[inline]
    pub fn read_word(&self, r: JRef, off: u32) -> Result<u32, MemError> {
        if let Some(res) = self.owned_read_u32(r, off) {
            return res;
        }
        let h = self.heap.lock();
        let addr = self.table().resolve(r)?;
        h.read_u32(addr, off)
    }

    pub fn read_word64(&self, r: JRef, off: u32) -> Result<u64, MemError> {
        if let Some(res) = self.owned_read_u64(r, off) {
            return res;
        }
        let h = self.heap.lock();
        let addr = self.table().resolve(r)?;
        h.read_u64(addr, off)
    }

    #[inline]
    pub fn write_word(&self, r: JRef, off: u32, v: u32) -> Result<(), MemError> {
        if let Some(res) = self.owned_write_u32(r, off, v) {
            return res;
        }
        let mut h = self.heap.lock();
        let addr = self.table().resolve(r)?;
        h.write_u32(addr, off, v)
    }

    pub fn write_word64(&self, r: JRef, off: u32, v: u64) -> Result<(), MemError> {
        if let Some(res) = self.owned_write_u64(r, off, v) {
            return res;
        }
        let mut h = self.heap.lock();
        let addr = self.table().resolve(r)?;
        h.write_u64(addr, off, v)
    }

    /// Read a builder's fields and content in one critical section. The whole array is validated
    /// even though only `count` units are copied.
    pub fn builder_state(
        &self,
        r: JRef,
        value_off: u32,
        count_off: u32,
    ) -> Result<BuilderState, MemError> {
        let h = self.heap.lock();
        let addr = self.table().resolve(r)?;
        let value_word = h.read_u32(addr, value_off)?;
        let count_word = h.read_u32(addr, count_off)?;
        let (value_class_id, value_len, units) = if value_word == 0 {
            (0, 0, Vec::new())
        } else {
            let cid = h.read_u32(value_word, 0)?;
            let len = h.read_u32(value_word, objmodel::PRIM_ARRAY_LEN_OFF)?;
            // The caller reports the bad length.
            let len_i = len as i32;
            if len_i < 0 {
                (cid, len, Vec::new())
            } else {
                // The length is heap data: check it before it sizes anything.
                let byte_len = (len_i as u32)
                    .checked_mul(objmodel::RAW_WORD)
                    .ok_or(MemError::AllocationTooLarge)?;
                let count = count_word as i32;
                let logical_len = if count >= 0 && (count as u32) <= len {
                    count as u32
                } else {
                    // The caller reports the bad count.
                    0
                };
                let prefix_len = logical_len
                    .checked_mul(objmodel::RAW_WORD)
                    .ok_or(MemError::AllocationTooLarge)?;
                h.slice(value_word, objmodel::PRIM_ARRAY_DATA_OFF, byte_len)?;
                let bytes = h.slice(value_word, objmodel::PRIM_ARRAY_DATA_OFF, prefix_len)?;
                let words = bytes.as_chunks::<{ objmodel::RAW_WORD as usize }>().0;
                let units = words.iter().map(|w| u16::from_le_bytes([w[0], w[1]])).collect();
                (cid, len, units)
            }
        };
        Ok(BuilderState {
            value_word,
            value_class_id,
            value_len,
            units,
            count_word,
        })
    }

    /// Overwrite the start of a builder's value array and store `count`. `value_word` and
    /// `value_len` must come from a [`Self::builder_state`] of `r` with no safepoint in between.
    pub fn builder_write_in_place(
        &self,
        r: JRef,
        value_word: u32,
        value_len: u32,
        count_off: u32,
        units: &[u16],
        count: i32,
    ) -> Result<(), MemError> {
        let mut h = self.heap.lock();
        let addr = self.table().resolve(r)?;
        if units.len() as i64 > value_len as i64 {
            return Err(MemError::Internal);
        }
        write_units(&mut h, value_word, units)?;
        h.write_u32(addr, count_off, count as u32)?;
        Ok(())
    }

    /// Make `new_arr`, with `units` written to its start, the builder's value array and store
    /// `count`.
    pub fn builder_store(
        &self,
        r: JRef,
        new_arr: JRef,
        value_off: u32,
        count_off: u32,
        units: &[u16],
        count: i32,
    ) -> Result<(), MemError> {
        let mut h = self.heap.lock();
        let addr = self.table().resolve(r)?;
        let naddr = self.table().resolve(new_arr)?;
        let length = h.read_u32(naddr, objmodel::PRIM_ARRAY_LEN_OFF)?;
        if units.len() as i64 > length as i64 {
            return Err(MemError::Internal);
        }
        write_units(&mut h, naddr, units)?;
        h.write_u32(addr, value_off, naddr)?;
        h.write_u32(addr, count_off, count as u32)?;
        Ok(())
    }

    /// Drop all objects and handles at once, without a collection.
    pub fn reset_session(&mut self) {
        let mut h = self.heap.lock();
        h.reset_session();
        self.table().reset();
    }

    pub fn snapshot(&self) -> StatsSnapshot {
        self.heap.snapshot()
    }

    pub fn layout_debug(&self) -> LayoutDebug {
        let h = self.heap.lock();
        h.layout_debug()
    }

    pub fn live_handles(&self) -> usize {
        let _h = self.heap.lock();
        self.table().live_count()
    }

    /// Lock the handle table alone. The caller must not take the heap lock while holding the guard,
    /// unless it owned the heap before.
    pub fn handles(&self) -> OwnGuard<'_, HandleTable> {
        self.table()
    }

    pub fn heap_lock(&self) -> &HeapLock {
        &self.heap
    }

    /// Objects queued for finalization and not yet completed.
    pub fn pending_finalization(&self) -> usize {
        self.heap.lock().pending_finalization()
    }

    /// Own the heap and the handle table until the token drops, so that nested locking on this
    /// thread only counts up. Holds nest.
    ///
    /// A holder that blocks must suspend the hold with `mem_hold_suspend`, or every thread that
    /// needs the heap waits for it.
    pub fn hold(&self) -> HoldToken {
        hold_enter(&self.heap, &self.handles)
    }

    /// The safepoint of a long-running holder: once others have waited [`SLICE`] for
    /// the heap, let the whole line go first. Cheap when nobody waits.
    #[inline]
    pub(crate) fn yield_hold_if_wanted(&self) {
        if self.wanted() {
            self.end_slice(SLICE);
        }
    }

    /// `Thread.yield`: let every thread in line for the heap go first, or just give up
    /// the CPU when there is none.
    pub fn yield_hold(&self) {
        if self.wanted() {
            self.end_slice(Duration::ZERO);
        } else {
            std::thread::yield_now();
        }
    }

    fn wanted(&self) -> bool {
        self.heap.owned_and_wanted() || self.handles.owned_and_wanted()
    }

    #[cold]
    fn end_slice(&self, slice: Duration) {
        CUR_HOLD.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                let since = *st.wanted_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= slice {
                    st.disengage();
                    st.engage();
                }
            }
        });
    }

    /// Sleep without the heap, so that others can use it meanwhile.
    pub(crate) fn sleep_unheld(&self, time: Duration) {
        let suspended = mem_hold_suspend();
        std::thread::sleep(time);
        mem_hold_resume(suspended);
    }
}

/// How long a running thread keeps the heap while others wait for it. A hand-off
/// costs a thread switch, so much shorter slices would mostly measure the scheduler.
const SLICE: Duration = Duration::from_micros(500);

/// Store `units` as the leading elements of the `char[]` at `array`.
fn write_units(h: &mut Heap, array: u32, units: &[u16]) -> Result<(), MemError> {
    const W: usize = objmodel::RAW_WORD as usize;
    let len = u32::try_from(units.len() * W).map_err(|_| MemError::AllocationTooLarge)?;
    let out = h.slice_mut(array, objmodel::PRIM_ARRAY_DATA_OFF, len)?;
    for (dst, &u) in out.as_chunks_mut::<W>().0.iter_mut().zip(units) {
        *dst = u64::from(u).to_le_bytes();
    }
    Ok(())
}

thread_local! {
    /// How many [`HoldToken`]s this thread has.
    static HOLD_NEST: Cell<u32> = const { Cell::new(0) };
    /// What this thread holds; `None` also while the hold is suspended.
    static CUR_HOLD: RefCell<Option<HoldState>> = const { RefCell::new(None) };
}

pub(crate) struct HoldState {
    heap: Arc<HeapLock>,
    handles: Arc<OwnerCell<HandleTable>>,
    /// When this holder first saw another thread in line.
    wanted_since: Option<Instant>,
}

impl HoldState {
    fn engage(&mut self) {
        self.wanted_since = None;
        self.heap.hold_acquire();
        self.handles.acquire();
    }
    fn disengage(&mut self) {
        self.handles.release();
        self.heap.hold_release();
    }
}

// Every hold ends here: with its last [`HoldToken`], on resume when that token is already gone, or
// when the state from [`MemoryCore::own`] goes.
impl Drop for HoldState {
    fn drop(&mut self) {
        self.disengage();
    }
}

/// Ends a [`MemoryCore::hold`] when dropped. The state is in a thread-local.
pub struct HoldToken;

impl Drop for HoldToken {
    fn drop(&mut self) {
        HOLD_NEST.with(|n| {
            let d = n.get();
            if d == 0 {
                return;
            }
            n.set(d - 1);
            if d == 1 {
                CUR_HOLD.with(|c| drop(c.borrow_mut().take()));
            }
        });
    }
}

fn hold_enter(heap: &Arc<HeapLock>, handles: &Arc<OwnerCell<HandleTable>>) -> HoldToken {
    HOLD_NEST.with(|n| {
        let d = n.get();
        n.set(d + 1);
        if d == 0 {
            let mut st = HoldState {
                heap: Arc::clone(heap),
                handles: Arc::clone(handles),
                wanted_since: None,
            };
            st.engage();
            CUR_HOLD.with(|c| *c.borrow_mut() = Some(st));
        }
    });
    HoldToken
}

/// Release this thread's hold, if any, before blocking. The result must go to [`mem_hold_resume`]:
/// dropping it instead would release the locks a second time.
pub(crate) fn mem_hold_suspend() -> Option<HoldState> {
    let active = HOLD_NEST.with(|n| n.get() > 0);
    if !active {
        return None;
    }
    let mut st = CUR_HOLD.with(|c| c.borrow_mut().take())?;
    st.disengage();
    Some(st)
}

/// Take the locks again after [`mem_hold_suspend`].
pub(crate) fn mem_hold_resume(st: Option<HoldState>) {
    let Some(mut st) = st else { return };
    st.engage();
    let ok = HOLD_NEST.with(|n| n.get() != 0);
    if ok {
        CUR_HOLD.with(|c| {
            debug_assert!(c.borrow().is_none());
            *c.borrow_mut() = Some(st);
        });
    } // The hold ended meanwhile: dropping `st` releases the locks.
}
