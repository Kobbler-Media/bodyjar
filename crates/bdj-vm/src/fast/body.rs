//! Translated methods, activation records and the machine's fast-tier state.
#![allow(unsafe_code)] // Owns the op arrays and register stack the loop addresses by pointer.

use std::cell::{Cell, UnsafeCell};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::flow::{self, Kind};
use super::lower::Template;
use super::op::Op;
use super::reentry::NamedCalls;
use crate::interp::Machine;
use crate::leaf::LeafFn;
use crate::mem::{JRef, RefMap};
use crate::monitor::MonitorGuard;
use crate::native::NativeFn;
use crate::resolve::{ClassEntry, MethodData, ScopeId};
use crate::values::Value;

/// A translated method: the template all threads share plus this thread's copy, which
/// resolution rewrites.
pub(super) struct Body {
    pub(super) template: Arc<Template>,
    live: *mut Op,
}

impl Body {
    fn new(template: Arc<Template>) -> Body {
        let copy: Box<[Op]> = template.ops.clone().into();
        Body { live: Box::into_raw(copy).cast(), template }
    }

    pub(super) fn index_of(&self, ip: *const Op) -> usize {
        // SAFETY: frames only hold instruction pointers into this body's ops.
        unsafe { ip.offset_from(self.live) as usize }
    }

    pub(super) fn op(&self, index: usize) -> *mut Op {
        debug_assert!(index < self.template.ops.len());
        // SAFETY: indices come from the template, whose length `live` shares.
        unsafe { self.live.add(index) }
    }

    /// Forget every resolution.
    fn reset(&self) {
        let ops = &self.template.ops;
        // SAFETY: both blocks hold `ops.len()` ops and do not overlap.
        unsafe { std::ptr::copy_nonoverlapping(ops.as_ptr(), self.live, ops.len()) };
    }
}

impl Drop for Body {
    fn drop(&mut self) {
        let slice = std::ptr::slice_from_raw_parts_mut(self.live, self.template.ops.len());
        // SAFETY: `live` came from `Box::into_raw` of a slice of this length.
        drop(unsafe { Box::from_raw(slice) });
    }
}

/// Everything a call needs to know about its target.
pub(crate) struct Callee {
    pub(super) entry: *mut Op,
    pub(super) entry_cost: i64,
    pub(super) nregs: u16,
    /// Can be entered straight from the loop: translated and not synchronized.
    pub(super) direct: bool,
    pub(super) body: Option<Body>,
    pub(super) owner: Arc<ClassEntry>,
    pub(super) method: Arc<MethodData>,
    /// Argument kinds, receiver first.
    pub(super) params: Box<[Kind]>,
    pub(super) ret: Option<Kind>,
    /// Written on first call and by [`FastState::reset`] only.
    pub(super) native: UnsafeCell<Option<NativeFn>>,
    /// Shortcut in front of `native`, known once that is.
    pub(super) leaf: Cell<Option<LeafFn>>,
}

impl Callee {
    fn new(owner: &Arc<ClassEntry>, method: &Arc<MethodData>) -> Callee {
        let body = method.translation.template(owner, method).map(Body::new);
        Callee {
            entry: body.as_ref().map_or(std::ptr::null_mut(), |b| b.op(0)),
            entry_cost: body.as_ref().map_or(0, |b| i64::from(b.template.entry_cost)),
            nregs: body.as_ref().map_or(0, |b| b.template.nregs),
            direct: body.is_some() && !method.is(bdj_classfile::AccessFlags::SYNCHRONIZED),
            body,
            owner: Arc::clone(owner),
            method: Arc::clone(method),
            params: flow::param_kinds(method).into(),
            ret: Kind::of(method.parsed.ret()),
            native: UnsafeCell::new(None),
            leaf: Cell::new(None),
        }
    }

    pub(crate) fn is_translated(&self) -> bool {
        self.body.is_some()
    }
}

/// A heap value addressed by raw pointer for as long as this owner lives.
pub(super) struct Pinned<T>(*mut T);

impl<T> Pinned<T> {
    pub(super) fn new(v: T) -> Pinned<T> {
        Pinned(Box::into_raw(Box::new(v)))
    }

    pub(super) fn get(&self) -> *mut T {
        self.0
    }
}

impl<T> Drop for Pinned<T> {
    fn drop(&mut self) {
        // SAFETY: the pointer came from `Box::into_raw` and is dropped once.
        drop(unsafe { Box::from_raw(self.0) });
    }
}

pub(super) struct FastFrame {
    pub(super) callee: *const Callee,
    /// The op being executed; current only while the frame is not running.
    pub(super) ip: *mut Op,
    pub(super) fp: *mut u64,
    /// Held until the frame goes.
    pub(super) sync: Option<MonitorGuard>,
    /// Entries into handlers inside their own protected range, see `interp::HANDLER_ENTRY_CAP`.
    pub(super) handler_entries: usize,
    /// Pushed by a host or native call rather than by the frame below.
    pub(super) is_entry: bool,
    /// Call depth when pushed; orders frames of the two tiers.
    pub(super) depth: u32,
}

/// Allocation recipe behind a resolved `new`.
pub(super) struct NewClass {
    pub(super) class: u32,
    pub(super) size: u32,
    pub(super) map: RefMap,
}

/// What the loop needs to know about a class id.
#[derive(Copy, Clone)]
pub(crate) struct ClassInfo {
    /// `objects::KIND_*` bits.
    pub(super) kind: u8,
    /// Element type letter of an array (`L`/`[` for references), else 0.
    pub(super) elem: u8,
    pub(super) scope: ScopeId,
}

/// What a site resolved to for one class. The op itself remembers a single class;
/// these cover the others at polymorphic sites.
#[derive(Copy, Clone)]
struct SiteEntry {
    ip: usize,
    class: u32,
    value: u64,
}

impl SiteEntry {
    const EMPTY: SiteEntry = SiteEntry { ip: 0, class: 0, value: 0 };
}

/// Two-way set associative: two hot sites must not evict each other forever.
const SITE_SETS: usize = 1024;

pub(crate) struct FastState {
    pub(super) frames: Vec<FastFrame>,
    regs: Vec<u64>,
    /// By `MethodData` address; the callee keeps the method alive.
    callees: HashMap<usize, Pinned<Callee>>,
    pub(super) new_classes: Vec<Pinned<NewClass>>,
    /// Native closures replaced while they may still be running.
    retired: Vec<NativeFn>,
    /// Some callees outlived their class because a native was running.
    leftovers: bool,
    /// Classes whose static cells resolved ops point at, by address.
    pub(super) pinned_classes: HashMap<usize, Arc<ClassEntry>>,
    /// By id - 1; `None` for one that was unloaded when this thread looked.
    classes: Vec<Option<(ClassInfo, Box<str>)>>,
    sites: Box<[[SiteEntry; 2]]>,
    pub(super) named_calls: NamedCalls,
    /// The host thread running, as monitors know it.
    pub(super) thread: u32,
    /// Run everything on the checked tier (see [`Machine::set_checked_only`]).
    pub(crate) disabled: bool,
    /// The `Shared::code_epoch` the current resolutions were made under.
    pub(super) epoch: u64,
}

// SAFETY: every raw pointer in here targets a heap block owned by this same
// struct, and the struct is only used through `&mut Machine`.
unsafe impl Send for FastState {}

const INITIAL_REGS: usize = 1024;

impl FastState {
    pub(crate) fn new() -> FastState {
        FastState {
            frames: Vec::new(),
            regs: Vec::new(),
            callees: HashMap::new(),
            new_classes: Vec::new(),
            retired: Vec::new(),
            leftovers: false,
            pinned_classes: HashMap::new(),
            classes: Vec::new(),
            sites: vec![[SiteEntry::EMPTY; 2]; SITE_SETS].into(),
            named_calls: NamedCalls::new(),
            thread: 0,
            disabled: false,
            epoch: 0,
        }
    }

    /// `objects::KIND_*` bits of a class this thread already knows.
    #[inline]
    pub(crate) fn class_kind(&self, id: u32) -> Option<u8> {
        self.class(id).map(|c| c.0.kind)
    }

    /// Registered name of a class this thread already knows.
    #[inline]
    pub(crate) fn class_name(&self, id: u32) -> Option<&str> {
        self.class(id).map(|c| &*c.1)
    }

    #[inline]
    fn class(&self, id: u32) -> Option<&(ClassInfo, Box<str>)> {
        self.classes.get((id as usize).checked_sub(1)?)?.as_ref()
    }

    /// The scope of the code in each frame.
    pub(crate) fn scopes(&self) -> impl Iterator<Item = ScopeId> + '_ {
        // SAFETY: a frame's callee outlives it.
        self.frames.iter().map(|f| unsafe { &(*f.callee).owner }.scope)
    }

    /// First register past the top frame, after making room for `n` more.
    pub(super) fn reserve(&mut self, n: u16) -> *mut u64 {
        let base = self.regs.as_mut_ptr();
        let used = self.frames.last().map_or(0, |f| {
            // SAFETY: `fp` points into `regs`; the callee outlives its frame.
            unsafe { f.fp.offset_from(base) as usize + usize::from((*f.callee).nregs) }
        });
        let need = used + usize::from(n);
        if need > self.regs.len() {
            let offsets: Vec<usize> =
                // SAFETY: as above.
                self.frames.iter().map(|f| unsafe { f.fp.offset_from(base) as usize }).collect();
            self.regs.resize(need.next_power_of_two().max(INITIAL_REGS), 0);
            let base = self.regs.as_mut_ptr();
            for (f, off) in self.frames.iter_mut().zip(offsets) {
                // SAFETY: `off` was in bounds of the smaller buffer.
                f.fp = unsafe { base.add(off) };
            }
        }
        // SAFETY: `used <= need <= regs.len()`.
        unsafe { self.regs.as_mut_ptr().add(used) }
    }

    /// One past the last allocated register.
    #[inline(always)]
    pub(super) fn limit(&self) -> *const u64 {
        self.regs.as_ptr().wrapping_add(self.regs.len())
    }

    #[inline(always)]
    fn site_set(ip: *const Op, class: u32) -> usize {
        let h = (ip as usize >> 4) ^ (class as usize).wrapping_mul(0x9E37_79B1);
        h % SITE_SETS
    }

    #[inline(always)]
    pub(super) fn site_get(&self, ip: *const Op, class: u32) -> Option<u64> {
        let hit = |e: &SiteEntry| e.ip == ip as usize && e.class == class;
        let [first, second] = &self.sites[Self::site_set(ip, class)];
        if hit(first) {
            Some(first.value)
        } else {
            hit(second).then_some(second.value)
        }
    }

    pub(super) fn site_put(&mut self, ip: *const Op, class: u32, value: u64) {
        let set = &mut self.sites[Self::site_set(ip, class)];
        set[1] = set[0];
        set[0] = SiteEntry { ip: ip as usize, class, value };
    }

    /// Drop every resolution. Bodies stay, so frames in progress keep running and
    /// resolve again as they go.
    fn reset(&mut self, in_native: bool) {
        if self.frames.is_empty() && !in_native {
            self.retired.clear();
        }
        for c in self.callees.values() {
            // SAFETY: callees are only ever borrowed shared, and no reference into
            // `native` outlives the statement that made it.
            let c = unsafe { &*c.get() };
            self.retired.extend(unsafe { (*c.native.get()).take() });
            c.leaf.set(None);
            if let Some(b) = &c.body {
                b.reset();
            }
        }
        self.sites.fill([SiteEntry::EMPTY; 2]);
        self.named_calls.clear();
        // The ops pointing into these are gone.
        self.pinned_classes.clear();
        self.new_classes.clear();
    }

    /// Drop the methods of scopes that are gone, or later if one is running: a native has no
    /// frame to keep its scope, and a scope can go just before a frame is pushed.
    fn drop_unloaded(&mut self, existing: &HashSet<ScopeId>, in_native: bool) {
        let exists = |s: ScopeId| s == ScopeId::ROOT || existing.contains(&s);
        self.leftovers = false;
        let framed: HashSet<*const Callee> = self.frames.iter().map(|f| f.callee).collect();
        self.callees.retain(|_, c| {
            let ptr = c.get().cast_const();
            // SAFETY: as in `reset`.
            let c = unsafe { &*ptr };
            let stays = exists(c.owner.scope);
            let running = !stays && (framed.contains(&ptr) || in_native && c.method.is_native);
            self.leftovers |= running;
            stays || running
        });
        for class in self.classes.iter_mut().filter(|c| c.as_ref().is_some_and(|c| !exists(c.0.scope))) {
            *class = None;
        }
    }
}

impl Machine {
    /// The call record of a method, translating it on first use.
    pub(crate) fn callee(&mut self, owner: &Arc<ClassEntry>, method: &Arc<MethodData>) -> *const Callee {
        let key = Arc::as_ptr(method) as usize;
        let make = || Pinned::new(Callee::new(owner, method));
        self.fast.callees.entry(key).or_insert_with(make).get()
    }

    pub(crate) fn is_fast(&mut self, owner: &Arc<ClassEntry>, method: &Arc<MethodData>) -> bool {
        let callee = self.callee(owner, method);
        // SAFETY: just looked up.
        !self.fast.disabled && unsafe { &*callee }.is_translated()
    }

    /// Re-resolve everything if classes or natives were redefined since.
    #[inline]
    pub(crate) fn sync_epoch(&mut self) {
        let now = self.code_epoch.load(std::sync::atomic::Ordering::Acquire);
        if now != self.fast.epoch || self.fast.leftovers {
            self.follow_epoch(now);
        }
    }

    #[cold]
    fn follow_epoch(&mut self, now: u64) {
        let in_native = self.native_depth() > 0;
        if now != self.fast.epoch {
            self.fast.epoch = now;
            self.fast.reset(in_native);
            self.lookups();
        } else if in_native {
            return;
        }
        let existing = self.existing_scopes();
        self.fast.drop_unloaded(&existing, in_native);
        self.caught_up(now);
    }

    pub(crate) fn class_info(&mut self, id: u32) -> Option<ClassInfo> {
        let i = (id as usize).checked_sub(1)?;
        if self.fast.class(id).is_none() {
            self.load_class_infos(i);
        }
        self.fast.class(id).map(|c| c.0)
    }

    #[cold]
    fn load_class_infos(&mut self, wanted: usize) {
        let known = self.fast.classes.len().min(wanted);
        let fresh = self.registered_classes(known, |name, kind, scope| {
            let elem = if name.starts_with('[') { *name.as_bytes().get(1).unwrap_or(&0) } else { 0 };
            (ClassInfo { kind, elem, scope }, Box::from(name))
        });
        self.fast.classes.truncate(known);
        self.fast.classes.extend(fresh);
    }

    /// The word for a value of `kind`; `None` when the value has another type.
    pub(super) fn to_word(&self, kind: Kind, v: &Value) -> Option<u64> {
        Some(match (kind, v) {
            (Kind::Int, Value::Int(i)) => u64::from(*i as u32),
            (Kind::Float, Value::Float(f)) => u64::from(f.to_bits()),
            (Kind::Long, Value::Long(l)) => *l as u64,
            (Kind::Double, Value::Double(d)) => d.to_bits(),
            (Kind::Ref, Value::Ref(r)) if r.is_null() => 0,
            (Kind::Ref, Value::Ref(r)) => u64::from(self.mem.resolve(*r).ok()?),
            _ => return None,
        })
    }

    pub(super) fn to_value(&self, kind: Kind, word: u64) -> Value {
        match kind {
            Kind::Float => Value::Float(f32::from_bits(word as u32)),
            Kind::Long => Value::Long(word as i64),
            Kind::Double => Value::Double(f64::from_bits(word)),
            Kind::Ref => Value::Ref(self.handle_of(word as u32)),
            Kind::Int | Kind::Top => Value::Int(word as u32 as i32),
        }
    }

    /// The handle of the object at a register's address.
    #[inline]
    pub(super) fn handle_of(&self, addr: u32) -> JRef {
        if addr == 0 {
            return JRef::NULL;
        }
        debug_assert!(self.mem.held_here());
        // SAFETY: the fast tier runs with the heap owned, and passes addresses from
        // live registers.
        let r = unsafe { self.mem.owned_handle(addr) };
        self.mem.record(r);
        r
    }
}
