//! The interpreter: `Machine` holds the shared session state, one thread's call stack and the
//! checked tier's dispatch loop.
//! A `JavaFault` or thrown object unwinds through the exception tables; a `Trap` ends execution.

mod catch;
mod fields;
pub(crate) mod linkage;
mod scopes;
mod unload;

pub use scopes::ClassFinder;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use bdj_classfile::constant_pool::ConstantPool;
use bdj_classfile::{AccessFlags, Constant, MethodDescriptor, Type};
use linkage::{class_descriptor, cp_field_ref};

use crate::decoder::{decode, ArrayKind, Cond, Ins, InvokeKind, RetKind};
use crate::error::{JavaFault, StackElement, Thrown, Trap, VmError};
use crate::frame::Frame;
use crate::id_map::IdMap;
use crate::mem::owner::tid;
use crate::mem::{objmodel, HeapConfig, JRef, MemoryCore};
use crate::leaf::{LeafFn, MAX_ARGS};
use crate::local_frame::Carried;
use crate::native::{NativeBody, NativeCtx, NativeFn, NativeRegistry};
use crate::objects::{self, PrimType};
use crate::resolve::{
    string_constants,
    find_declared_method, ClassEntry, ClassLoader, ClassTable,
    InitState,
    MethodData, ScopeId,
};
use crate::trace::Switch;
use crate::values::Value;

/// Default maximum Java call depth before `StackOverflowError`. Lower in debug builds, whose host
/// stack frames are far larger: calls that pass through natives or the fast tier recurse on the
/// host stack.
pub const DEFAULT_MAX_CALL_DEPTH: usize = if cfg!(debug_assertions) { 64 } else { 512 };

/// How often one method activation may enter a handler that lies inside the range it protects. Such
/// a handler can rethrow into itself forever, so past the cap the frame faults with
/// `StackOverflowError`.
pub(crate) const HANDLER_ENTRY_CAP: usize = 256;

/// Instructions between two safepoints.
const GC_POLL_INTERVAL: u64 = 1 << 10;

/// `BODYJAR_VM_SAMPLE_STACK`: print every thread's Java stack at intervals (`[vm-sample]` lines).
static SAMPLE_STACK: Switch = Switch::new("BODYJAR_VM_SAMPLE_STACK");
const SAMPLE_STACK_INTERVAL: u64 = 1 << 16;

/// `BODYJAR_VM_NATIVE_PROFILE`: count the calls and the time of each native, for
/// `native_profile_top`.
static NATIVE_PROFILE: Switch = Switch::new("BODYJAR_VM_NATIVE_PROFILE");
static NATIVE_PROFILE_TABLE: std::sync::OnceLock<
    std::sync::Mutex<std::collections::HashMap<String, (u64, u64)>>,
> = std::sync::OnceLock::new();

/// The profiled natives as `(name, calls, total nanoseconds)`, largest total first.
pub fn native_profile_top(limit: usize) -> Vec<(String, u64, u64)> {
    let Some(table) = NATIVE_PROFILE_TABLE.get() else {
        return Vec::new();
    };
    let Ok(guard) = table.lock() else {
        return Vec::new();
    };
    let mut rows: Vec<(String, u64, u64)> = guard
        .iter()
        .map(|(k, v)| (k.clone(), v.0, v.1))
        .collect();
    rows.sort_by_key(|a| std::cmp::Reverse(a.2));
    rows.truncate(limit);
    rows
}

/// Milliseconds added to every wall clock read in the process. The timer wheel adds it too, so that
/// deadlines computed from a shifted clock still fire on time.
static WALL_CLOCK_OFFSET_MILLIS: std::sync::atomic::AtomicI64 =
    std::sync::atomic::AtomicI64::new(0);

/// Shift the clock Java sees by `millis`, replacing any earlier offset.
pub fn set_wall_clock_offset_millis(millis: i64) {
    WALL_CLOCK_OFFSET_MILLIS.store(millis, std::sync::atomic::Ordering::Relaxed);
}

pub fn wall_clock_offset_millis() -> i64 {
    WALL_CLOCK_OFFSET_MILLIS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Cap on the length of a super chain. The hierarchy walks recurse once per level, so a hostile
/// chain must fault before it overflows the host stack.
pub(crate) const CLASS_DEPTH_CAP: usize = if cfg!(debug_assertions) { 128 } else { 256 };

/// Cap on array descriptor nesting where the code recurses once per `[`. A class constant can nest
/// about 65,000 deep; javac emits at most 255.
pub(crate) const ARRAY_DEPTH_CAP: usize = 512;

/// Cap on the walk up a scope's parents, which stops there.
pub(crate) const SCOPE_CHAIN_CAP: usize = 64;

/// Cap on one frame's operand stack, which may grow past the declared `max_stack`.
pub const OPERAND_STACK_HARD_CAP: usize = 1024;

/// What a method returned: `None` for `void`.
type Outcome = Option<Value>;

enum StepResult {
    Continue,
    Done(Outcome),
}

/// What the instruction just run asks of the dispatch loop.
enum LoopCtl {
    Continue,
    /// Run this callee on the checked tier.
    PushChild(Frame),
    /// Run this callee on the fast tier with these arguments.
    CallFast(Arc<ClassEntry>, Arc<MethodData>, Vec<Value>),
    Returned(Outcome),
    Fault(VmError),
}

/// Whether `ins` can load or initialize a class, call a native or wait for a monitor.
fn may_run_java(ins: &Ins) -> bool {
    matches!(
        ins,
        Ins::Ldc(_)
            | Ins::LdcW(_)
            | Ins::GetStatic(_)
            | Ins::PutStatic(_)
            | Ins::GetField(_)
            | Ins::PutField(_)
            | Ins::Invoke(..)
            | Ins::New(_)
            | Ins::ANewArray(_)
            | Ins::MultiANewArray { .. }
            | Ins::ArrayStore(_)
            | Ins::CheckCast(_)
            | Ins::InstanceOf(_)
            | Ins::MonitorEnter
    )
}

/// `Frame::pop` for a call's operands. An underflow is reported at the call's `pc`; `frame.pc` has
/// already moved on.
fn pop_invoke_arg(frame: &mut Frame, pc: usize) -> Result<Value, Trap> {
    frame.pop().map_err(|t| match t {
        Trap::StackUnderflow { .. } => Trap::StackUnderflow { pc },
        other => other,
    })
}

/// The operand of `monitorenter`, `monitorexit` or a call as a non-null reference.
fn object_operand(v: Value, pc: usize) -> Result<JRef, VmError> {
    match v {
        Value::Ref(r) if !r.is_null() => Ok(r),
        Value::Ref(_) => Err(JavaFault::NullPointerException.into()),
        other => Err(Trap::StackTypeMismatch {
            pc,
            expected: "reference",
            got: other.kind_name(),
        }
        .into()),
    }
}

/// The state all threads of a session share. Its mutex is not reentrant: never hold it across a
/// call that may lock it again, run Java or a host callback, or block. Clone an `Arc` out and
/// unlock before taking a monitor's, the thread table's or the timer wheel's own lock.
pub(crate) struct Shared {
    /// An `Arc` so that it can be cloned out: `find_class` runs unlocked, as a loader may call back
    /// into the machine.
    loader: Arc<dyn ClassLoader>,
    natives: NativeRegistry,
    /// Classes the host added after `Machine::new`. They shadow the loader's.
    host_classes: Vec<(&'static str, Vec<u8>)>,
    /// By name, then scope. A class found through a parent scope is also entered, as the same
    /// `Arc`, under each scope that looked it up.
    classes: ClassTable,
    /// The parent of every scope but the root.
    scope_parents: HashMap<ScopeId, ScopeId>,
    /// The rest of what is known about those scopes.
    scopes: HashMap<ScopeId, scopes::Scope>,
    /// The last scope id handed out; 0 is `ScopeId::ROOT`.
    next_scope: u32,
    /// Interned strings by their exact UTF-16 units, so that unpaired surrogates stay distinct. The
    /// values are GC roots.
    pub(crate) intern: HashMap<Vec<u16>, JRef>,
    /// The one `java/lang/Class` object per scope and name (internal name, array descriptor or
    /// primitive name). GC roots while the scope is open.
    pub(crate) class_objs: HashMap<(ScopeId, String), JRef>,
    /// `class_objs` the other way round.
    pub(crate) class_obj_names: HashMap<JRef, (ScopeId, String)>,
    /// Initializers written in Rust, by class name. One runs in place of the class's `<clinit>`.
    native_clinits: HashMap<String, crate::native::ClinitHook>,
    /// System properties that were set. The defaults live in `bdj-corelib`.
    sys_props: HashMap<String, String>,
    /// State of `Math.random`. The seed is fixed, so runs are reproducible.
    rng_state: u64,
    /// The zero of `System.nanoTime`.
    boot: std::time::Instant,
    /// `None` makes natives that open files fail with `IOException`.
    vfs: Option<Arc<dyn crate::vfs::Vfs>>,
    /// The root of relative paths. Empty leaves them to the VFS.
    xlet_home: String,
    /// Homes by thread group (`oid.aid`), so that an app's threads resolve relative paths against
    /// their own app.
    xlet_group_homes: HashMap<String, String>,
    /// Where `System.out` and `System.err` go; `None` discards.
    output: Option<Arc<crate::vfs::OutputSink>>,
    /// Class names by id - 1. An unloaded class leaves an empty name until its id is reused. Id 0
    /// means unassigned.
    class_id_names: Vec<String>,
    /// The `objects::KIND_*` bits by id - 1.
    class_kinds: Vec<u8>,
    /// Ids by name, then scope; nested so that a lookup does not allocate.
    class_ids: HashMap<String, HashMap<ScopeId, u32>>,
    /// The scope of each class by id - 1.
    class_id_scopes: Vec<ScopeId>,
    /// Ids of unloaded classes, and the epoch a thread has to reach to have forgotten them.
    free_ids: std::collections::VecDeque<(u64, u32)>,
    /// The epoch every machine's caches are as new as.
    followers: Vec<std::sync::Weak<AtomicU64>>,
    threads: Arc<crate::thread::ThreadTable>,
    /// The references in each thread's frames when it last published them, by owner id (`tid`). A
    /// collection reads these for the threads it stopped.
    published_roots: IdMap<u64, Vec<JRef>>,
    /// The scopes of the code each thread was running when it published its roots.
    published_scopes: IdMap<u64, Vec<ScopeId>>,
    /// Monitors by handle bits, made on first use. Entries of dead handles are dropped after a
    /// collection.
    monitors: IdMap<u32, std::sync::Arc<crate::monitor::Monitor>>,
    pub(crate) timers: std::sync::Arc<crate::timer::TimerWheel>,
    /// Root machines alive. Forked ones do not count: they belong to the session and keep this
    /// struct alive, so the last root's drop has to stop the timers.
    pub(crate) host_machines: std::sync::atomic::AtomicUsize,
    /// The queue of objects to finalize. The Finalizer thread starts with the first of them.
    finalizers: Arc<crate::finalization::FinalizeHub>,
    /// Ids of the classes that declare or inherit a `finalize()` other than Object's. Recomputed by
    /// the next collection once `finalizable_dirty` is set.
    finalizable: std::collections::HashSet<u32>,
    finalizable_dirty: bool,
}

/// One thread's interpreter. Threads of a session have a machine each, over the same shared state
/// and heap.
pub struct Machine {
    pub(crate) shared: Arc<Mutex<Shared>>,
    /// The heap and the handle table, with locks of their own.
    pub(crate) mem: MemoryCore,
    pub(crate) depth: usize,
    pub(crate) max_depth: usize,
    /// The checked tier's live frames, outermost first. The running frame is out of here for its
    /// instruction; `holding` keeps its references alive meanwhile.
    frames: Vec<Frame>,
    /// Native calls and native `<clinit>` hooks active on this thread.
    native_depth: usize,
    /// Scopes of the checked tier's frames that are out of `frames` for their instruction.
    held_scopes: Vec<ScopeId>,
    /// Current class hierarchy recursion depth, capped at `CLASS_DEPTH_CAP`.
    pub(crate) class_depth: usize,
    /// Entries whose layout this thread is building, as pointers; a cyclic super chain stops at one
    /// of them. Other threads build their own copy instead of waiting, so they cannot deadlock.
    pub(crate) building: Vec<usize>,
    /// Classes a `ClassFinder` is looking for on this thread.
    finding: Vec<(ScopeId, String)>,
    /// The classes whose supertypes this thread is loading.
    deriving: Vec<(ScopeId, String)>,
    /// How far this machine's caches have followed `code_epoch`.
    seen_epoch: Arc<AtomicU64>,
    /// Spare argument buffers for native calls, empty; nested calls take one each.
    pub(crate) arg_buffers: Vec<Vec<Value>>,
    pub(crate) lookups: crate::lookup::LookupCache,
    monitors: crate::monitor::MonitorCache,
    /// Bumped when a collection drops monitors: their handles may be reused.
    monitor_epoch: Arc<AtomicU64>,
    /// Translated methods and their frames.
    pub(crate) fast: crate::fast::FastState,
    /// Bumped when a class or native is redefined: cached resolutions made under
    /// another value are void.
    pub(crate) code_epoch: Arc<AtomicU64>,
    /// This machine's host thread is a session member.
    stw_self_member: bool,
    /// Collection totals, printed on drop if `BODYJAR_GC_STATS` is set.
    gc_collects: u64,
    gc_pause_ns: u64,
    gc_marked: u64,
    gc_last_live_bytes: u64,
    pub(crate) steps: u64,
    budget: Option<u64>,
    /// The frames an exception has left so far, innermost first. A handler clears it; otherwise it
    /// moves into the `Thrown`.
    unwind_trace: Vec<StackElement>,
    /// `Shared::published_roots` has an entry of this thread's.
    has_published: bool,
    /// A spare buffer for the next publication.
    spare_roots: Vec<JRef>,
    /// Not in `Shared`: a thread must not hold that lock while it is parked, because the collecting
    /// thread needs it.
    stw: Arc<crate::thread::StwGate>,
    /// Made by `Machine::new`, not forked. The drop of the last root ends the session.
    is_root: bool,
}

/// The error of using a class whose initializer failed.
fn uninitializable(entry: &ClassEntry) -> VmError {
    let name = format!("Could not initialize class {}", entry.name.replace('/', "."));
    JavaFault::NoClassDefFoundError { name }.into()
}

impl Machine {

    pub fn new(loader: Box<dyn ClassLoader>) -> Machine {
        let mut shared = Shared {
            loader: Arc::from(loader),
            natives: {
                let mut r = NativeRegistry::new();
                crate::native::register_object_monitor_natives(&mut r);
                r
            },
            host_classes: Vec::new(),
            classes: HashMap::new(),
            scope_parents: HashMap::new(),
            scopes: HashMap::new(),
            next_scope: 0,
            intern: HashMap::new(),
            class_objs: HashMap::new(),
            class_obj_names: HashMap::new(),
            native_clinits: HashMap::new(),
            sys_props: HashMap::new(),
            rng_state: 0x9E37_79B9_7F4A_7C15,
            boot: std::time::Instant::now(),
            vfs: None,
            xlet_home: String::new(),
            xlet_group_homes: HashMap::new(),
            output: None,
            class_id_names: Vec::new(),
            class_kinds: Vec::new(),
            class_ids: HashMap::new(),
            class_id_scopes: Vec::new(),
            free_ids: Default::default(),
            followers: Vec::new(),
            threads: Arc::new(crate::thread::ThreadTable::new()),
            published_roots: IdMap::default(),
            published_scopes: IdMap::default(),
            monitors: IdMap::default(),
            timers: Arc::new(crate::timer::TimerWheel::new()),
            host_machines: std::sync::atomic::AtomicUsize::new(1),
            finalizers: Arc::new(crate::finalization::FinalizeHub::new()),
            finalizable: std::collections::HashSet::new(),
            finalizable_dirty: false,
        };
        let code_epoch = Arc::new(AtomicU64::new(0));
        let seen_epoch = shared.follow(&code_epoch);
        Machine {
            shared: Arc::new(Mutex::new(shared)),
            mem: MemoryCore::new(HeapConfig::default()),
            depth: 0,
            max_depth: DEFAULT_MAX_CALL_DEPTH,
            frames: Vec::new(),
            native_depth: 0,
            held_scopes: Vec::new(),
            class_depth: 0,
            building: Vec::new(),
            finding: Vec::new(),
            deriving: Vec::new(),
            seen_epoch,
            arg_buffers: Vec::new(),
            lookups: crate::lookup::LookupCache::new(),
            monitors: crate::monitor::MonitorCache::new(),
            fast: crate::fast::FastState::new(),
            code_epoch,
            monitor_epoch: Arc::new(AtomicU64::new(0)),
            stw_self_member: false,
            gc_collects: 0,
            gc_pause_ns: 0,
            gc_marked: 0,
            gc_last_live_bytes: 0,
            steps: 0,
            budget: None,
            unwind_trace: Vec::new(),
            has_published: false,
            spare_roots: Vec::new(),
            stw: Arc::new(crate::thread::StwGate::new()),
            is_root: true,
        }
    }
}

/// What a new thread needs to build its own `Machine` over the same session. The step budget is
/// copied, so each thread counts against its own.
pub struct ForkParts {
    pub(crate) shared: Arc<Mutex<Shared>>,
    pub(crate) stw: Arc<crate::thread::StwGate>,
    pub(crate) table: Arc<crate::thread::ThreadTable>,
    mem: MemoryCore,
    code_epoch: Arc<AtomicU64>,
    monitor_epoch: Arc<AtomicU64>,
    max_depth: usize,
    budget: Option<u64>,
}

impl Machine {
    /// Call this on the thread that spawns.
    pub fn fork_parts(&self) -> ForkParts {
        let table = {
            let s = self.shared.lock().unwrap();
            Arc::clone(&s.threads)
        };
        ForkParts {
            shared: Arc::clone(&self.shared),
            stw: Arc::clone(&self.stw),
            table,
            mem: self.mem.clone(),
            code_epoch: Arc::clone(&self.code_epoch),
            monitor_epoch: Arc::clone(&self.monitor_epoch),
            max_depth: self.max_depth,
            budget: self.budget,
        }
    }

    /// A machine for the calling thread, which must already have joined the session and must be the
    /// one that runs and drops it.
    pub fn from_parts(parts: ForkParts) -> Machine {
        let seen_epoch = parts.shared.lock().unwrap().follow(&parts.code_epoch);
        Machine {
            shared: parts.shared,
            mem: parts.mem,
            depth: 0,
            max_depth: parts.max_depth,
            frames: Vec::new(),
            native_depth: 0,
            held_scopes: Vec::new(),
            class_depth: 0,
            building: Vec::new(),
            finding: Vec::new(),
            deriving: Vec::new(),
            seen_epoch,
            arg_buffers: Vec::new(),
            lookups: crate::lookup::LookupCache::new(),
            monitors: crate::monitor::MonitorCache::new(),
            fast: crate::fast::FastState::new(),
            code_epoch: parts.code_epoch,
            monitor_epoch: parts.monitor_epoch,
            // The run wrapper joined the session before building the machine.
            stw_self_member: true,
            gc_collects: 0,
            gc_pause_ns: 0,
            gc_marked: 0,
            gc_last_live_bytes: 0,
            steps: 0,
            budget: parts.budget,
            unwind_trace: Vec::new(),
            has_published: false,
            spare_roots: Vec::new(),
            stw: parts.stw,
            is_root: false,
        }
    }

    pub fn thread_table(&self) -> Arc<crate::thread::ThreadTable> {
        let s = self.shared.lock().unwrap();
        Arc::clone(&s.threads)
    }

    pub fn thread_accounting(&self) -> crate::thread::ThreadAccounting {
        let table = self.thread_table();
        table.accounting()
    }

    /// A global handle to the object of `r`, which keeps it alive for good.
    pub fn globalize(&mut self, r: JRef) -> Result<JRef, JavaFault> {
        self.mem.globalize(r).map_err(objects::heap_fault)
    }

    /// Make `r` itself a global handle. Unlike `globalize`, this mints no second handle, so Java's
    /// `==` still holds.
    pub fn promote_global(&mut self, r: JRef) -> Result<JRef, JavaFault> {
        self.mem.promote_global(r).map_err(objects::heap_fault)?;
        Ok(r)
    }

    /// Call an instance method, selected by the receiver's class.
    pub fn call_method(
        &mut self,
        receiver: JRef,
        name: &str,
        descriptor: &str,
        args: &[Value],
    ) -> Result<Value, VmError> {
        self.call_method_on(receiver, name, descriptor, args)
    }

    /// Publish the references in this thread's frames, as a thread must before it blocks.
    pub fn publish_thread_roots(&mut self) {
        self.publish_roots_extra(&[], None);
    }

    /// `Thread.interrupt`: ends the thread's `sleep`, `join` or `wait`.
    pub fn interrupt(&self, thread: &crate::thread::ThreadRecord) {
        thread.interrupt();
        self.thread_table().notify_terminated();
    }

    pub fn stw_gate(&self) -> Arc<crate::thread::StwGate> {
        Arc::clone(&self.stw)
    }

    /// The monitor of `obj`, made on first use.
    #[inline]
    fn monitor_of(&mut self, obj: JRef) -> &Arc<crate::monitor::Monitor> {
        let epoch = self.monitor_epoch.load(Ordering::Acquire);
        let shared = &self.shared;
        self.monitors.get_or(epoch, obj.0, || Arc::clone(shared.lock().unwrap().monitors.entry(obj.0).or_default()))
    }

    /// `Thread.holdsLock`.
    pub fn holds_lock(&self, obj: JRef) -> bool {
        self.monitor_lookup(obj).is_some_and(|m| m.is_owned_by(crate::monitor::current_thread()))
    }

    /// Enter the monitor of `obj` if no other thread owns it. `me` is the calling
    /// [`current_thread`](crate::monitor::current_thread).
    #[inline]
    pub(crate) fn try_enter_monitor(&mut self, obj: JRef, me: u32) -> bool {
        self.monitor_of(obj).try_enter_as(me)
    }

    /// The same, for as long as the guard lives.
    #[inline]
    pub(crate) fn try_guard_monitor(&mut self, obj: JRef, me: u32) -> Option<crate::monitor::MonitorGuard> {
        let mon = self.monitor_of(obj);
        mon.try_enter_as(me).then(|| crate::monitor::MonitorGuard::new(Arc::clone(mon), me))
    }

    /// The monitor of `obj` if it has one. None means that nobody owns it.
    pub(crate) fn monitor_lookup(&self, obj: JRef) -> Option<Arc<crate::monitor::Monitor>> {
        let s = self.shared.lock().unwrap();
        s.monitors.get(&obj.0).cloned()
    }

    /// Publish this thread's roots, replacing the last ones. `extra` are values in no frame and
    /// `obj` is the monitor it is about to wait for.
    pub(crate) fn publish_roots_extra(
        &mut self,
        extra: &[Value],
        obj: Option<JRef>,
    ) {
        let mut roots = std::mem::take(&mut self.spare_roots);
        roots.clear();
        self.push_frame_roots(&mut roots);
        let extra = extra.iter().filter_map(|v| if let Value::Ref(r) = v { Some(*r) } else { None });
        roots.extend(extra.chain(obj).filter(|r| !r.is_null()));
        let scopes = self.running_scopes();
        if !roots.is_empty() || self.has_published || !scopes.is_empty() {
            let host = tid();
            let mut s = self.shared.lock().unwrap();
            std::mem::swap(s.published_roots.entry(host).or_default(), &mut roots);
            if scopes.is_empty() {
                s.published_scopes.remove(&host);
            } else {
                s.published_scopes.insert(host, scopes);
            }
            drop(s);
            self.has_published = true;
        }
        self.spare_roots = roots;
    }

    /// Enter the monitor of `obj`, blocking while another thread owns it. `extra` are values
    /// in no frame, roots for collections that happen meanwhile.
    pub(crate) fn enter_monitor(&mut self, obj: JRef, extra: &[Value]) {
        if self.try_enter_monitor(obj, crate::monitor::current_thread()) {
            return;
        }
        let mon = Arc::clone(self.monitor_of(obj));
        let rec = self.thread_table().current();
        if let Some(r) = &rec {
            r.set_state(crate::thread::ThreadState::Blocked);
        }
        self.publish_roots_extra(extra, Some(obj));
        let block = self.stw.begin_block();
        mon.enter();
        block.end();
        if let Some(r) = &rec {
            if !r.is_terminated() {
                r.set_state(crate::thread::ThreadState::Runnable);
            }
        }
    }

    /// Enter the monitor an `ACC_SYNCHRONIZED` method holds while it runs.
    pub(crate) fn enter_method_monitor(
        &mut self,
        owner: &Arc<ClassEntry>,
        method: &MethodData,
        args: &[Value],
    ) -> Result<Option<crate::monitor::MonitorGuard>, VmError> {
        if !method.is(AccessFlags::SYNCHRONIZED) {
            return Ok(None);
        }
        let obj = if method.is(AccessFlags::STATIC) {
            self.class_object_pub_in(owner.scope, &owner.name)?
        } else {
            match args.first() {
                Some(Value::Ref(r)) if !r.is_null() => *r,
                Some(Value::Ref(_)) => return Err(JavaFault::NullPointerException.into()),
                _ => {
                    return Err(JavaFault::IncompatibleClassChangeError {
                        what: format!(
                            "{}.{}{}: synchronized instance method without a receiver",
                            owner.name, method.name, method.descriptor
                        ),
                    }
                    .into())
                }
            }
        };
        let me = crate::monitor::current_thread();
        if let Some(guard) = self.try_guard_monitor(obj, me) {
            return Ok(Some(guard));
        }
        self.enter_monitor(obj, args);
        let mon = Arc::clone(self.monitor_of(obj));
        Ok(Some(crate::monitor::MonitorGuard::new(mon, me)))
    }

    /// `monitorexit` on `obj`.
    pub(crate) fn monitor_exit(&mut self, obj: JRef) -> Result<(), JavaFault> {
        if self.leave_monitor(obj, crate::monitor::current_thread()) {
            return Ok(());
        }
        Err(JavaFault::IllegalMonitorState { what: "monitorexit: monitor not owned by this thread".to_string() })
    }

    /// Leave the monitor of `obj` once. False if `me`, the calling thread, does not own it.
    #[inline]
    pub(crate) fn leave_monitor(&mut self, obj: JRef, me: u32) -> bool {
        let epoch = self.monitor_epoch.load(Ordering::Acquire);
        if let Some(m) = self.monitors.get(epoch, obj.0) {
            return m.exit_as(me);
        }
        self.monitor_lookup(obj).is_some_and(|m| m.exit_as(me))
    }

    /// Drop the monitors of dead handles. A thread still using one has its own `Arc`.
    fn prune_monitors(&mut self) {
        let keys: Vec<u32> = {
            let s = self.shared.lock().unwrap();
            if s.monitors.is_empty() {
                return;
            }
            s.monitors.keys().copied().collect()
        };
        let dead: Vec<u32> = {
            let h = self.mem.handles();
            keys.into_iter().filter(|k| !h.is_live(*k)).collect()
        };
        if dead.is_empty() {
            return;
        }
        let mut s = self.shared.lock().unwrap();
        for k in dead {
            s.monitors.remove(&k);
        }
        self.monitor_epoch.fetch_add(1, Ordering::Release);
    }

    /// Make the calling host thread a member of the session, which it must be before it runs Java:
    /// collections do not wait for other threads. Does nothing if it is attached already.
    pub fn attach_current_thread(&mut self, group: &str) -> crate::thread::ThreadId {
        let table = self.thread_table();
        if let Some(cur) = table.current() {
            return cur.id();
        }
        let id = table.attach(group);
        self.stw.join_session();
        self.stw_self_member = true;
        id
    }

    /// Leave the session. Call it once per attached thread, not for a nested attach that did
    /// nothing.
    pub fn detach_current_thread(&mut self) {
        self.unpublish_roots();
        let table = self.thread_table();
        table.detach();
        self.stw.leave_session();
        self.stw_self_member = false;
    }
}

/// The body of a spawned thread: run the record's `run()`, then leave the session and wake the
/// joiners. A panic in Java or a native is reported to the output sink and swallowed, because a
/// thread that died without leaving would block collections and joiners forever.
pub fn thread_run_wrapper(
    parts: ForkParts,
    record: Arc<crate::thread::ThreadRecord>,
) {
    let table = Arc::clone(&parts.table);
    let stw = Arc::clone(&parts.stw);
    // Before anything that can reach a safepoint.
    stw.join_session();
    table.attach_id(record.id());
    record.set_state(crate::thread::ThreadState::Runnable);
    let mut machine = Machine::from_parts(parts);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        thread_run_body(&mut machine, &table, &record);
    }));
    if let Err(payload) = outcome {
        if let Some(sink) = machine.get_output_sink() {
            let text = match payload.downcast_ref::<String>() {
                Some(s) => s.clone(),
                None => match payload.downcast_ref::<&str>() {
                    Some(s) => (*s).to_string(),
                    None => "<no panic payload>".to_string(),
                },
            };
            sink(&format!("thread {} panicked: {text}\n", record.name()));
        }
    }
    machine.unpublish_roots();
    stw.leave_session();
    record.mark_terminated();
    table.notify_terminated();
    // The host may reuse the thread's id, which must not lead to this record then. The record
    // itself stays for `join` and `getState`.
    table.detach();
}

/// Run the record's `run()` and pass an escaping exception to the uncaught handler. That is Java
/// too, so it happens before the thread leaves the session.
fn thread_run_body(
    machine: &mut Machine,
    table: &Arc<crate::thread::ThreadTable>,
    record: &Arc<crate::thread::ThreadRecord>,
) {
    // Such a record belongs to a thread of the host.
    let obj = match record.object() {
        Some(o) => o,
        None => return,
    };
    if let Err(escaped) = machine.call_void_method(obj, "run") {
        report_uncaught(machine, table, record, &escaped);
    }
}

/// Pass the exception that ends the thread of `record` to the uncaught handler.
pub(crate) fn report_uncaught(
    machine: &mut Machine,
    table: &crate::thread::ThreadTable,
    record: &crate::thread::ThreadRecord,
    escaped: &VmError,
) {
    // The message of a thrown object is not read back, and the handler gets a new `Throwable` of
    // the same class.
    let (class, msg) = match escaped {
        VmError::Thrown(t) => (t.class_name.clone(), String::new()),
        VmError::Java(f) => (
            f.java_class()
                .unwrap_or("java/lang/VirtualMachineError")
                .to_string(),
            f.java_message().unwrap_or_default(),
        ),
        other => (
            "java/lang/VirtualMachineError".to_string(),
            format!("{other:?}"),
        ),
    };
    record.record_uncaught(&class, &msg);
    table.dispatch_uncaught(record, machine);
}

impl Drop for Machine {
    fn drop(&mut self) {
        if std::env::var_os("BODYJAR_GC_STATS").is_some() {
            eprintln!(
                "GC stats: collects={} pause_ms={:.1} marked={} last_live_bytes={} steps={}",
                self.gc_collects,
                self.gc_pause_ns as f64 / 1.0e6,
                self.gc_marked,
                self.gc_last_live_bytes,
                self.steps,
            );
        }
        self.unpublish_roots();
        // The timer and finalizer threads keep `Shared` alive through their own machines, so nothing
        // but this can tell them that the session is over.
        if self.is_root {
            let last = {
                let s = self.shared.lock().unwrap_or_else(|p| p.into_inner());
                let n = s
                    .host_machines
                    .fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
                if n > 1 {
                    None
                } else {
                    Some((Arc::clone(&s.timers), Arc::clone(&s.finalizers)))
                }
            };
            if let Some((wheel, finalizers)) = last {
                wheel.shutdown();
                finalizers.queue.request_stop();
            }
        }
    }
}

impl Machine {

    /// Initialize `class` (internal name) by `hook` instead of its `<clinit>`, after its
    /// superclass. A hook that fails makes the class unusable, as a failing `<clinit>` does.
    pub fn add_native_clinit(&mut self, class: &str, hook: crate::native::ClinitHook) {
        self.shared.lock().unwrap().native_clinits.insert(class.to_string(), hook);
    }

    /// Install the file system the `java.io` natives use.
    pub fn set_vfs(&mut self, vfs: Arc<dyn crate::vfs::Vfs>) {
        self.shared.lock().unwrap().vfs = Some(vfs);
    }

    /// `None` makes natives that open files fail with `IOException`.
    pub fn get_vfs(&self) -> Option<Arc<dyn crate::vfs::Vfs>> {
        self.shared.lock().unwrap().vfs.clone()
    }

    /// Set the home for all threads and forget the homes of groups.
    pub fn set_xlet_home(&mut self, home: impl Into<String>) {
        let mut shared = self.shared.lock().unwrap();
        shared.xlet_home = home.into();
        shared.xlet_group_homes.clear();
    }

    /// Set the home for one thread group (`oid.aid`).
    pub fn set_xlet_home_for_group(&mut self, group: impl Into<String>, home: impl Into<String>) {
        self.shared
            .lock()
            .unwrap()
            .xlet_group_homes
            .insert(group.into(), home.into());
    }

    /// The home of the calling thread's group, or else the one for all threads.
    pub fn xlet_home(&self) -> String {
        let group = self.thread_table().current().map(|record| record.group());
        let shared = self.shared.lock().unwrap();
        if let Some(home) = group
            .as_ref()
            .and_then(|group| shared.xlet_group_homes.get(group))
        {
            return home.clone();
        }
        shared.xlet_home.clone()
    }

    /// Send `System.out` and `System.err` to `sink`, one call per print. Without one the text is
    /// discarded.
    pub fn set_output_sink(&mut self, sink: Arc<crate::vfs::OutputSink>) {
        self.shared.lock().unwrap().output = Some(sink);
    }

    pub fn get_output_sink(&self) -> Option<Arc<crate::vfs::OutputSink>> {
        self.shared.lock().unwrap().output.clone()
    }

    /// `System.identityHashCode`: assigned on first use and stable for the object's lifetime. 0 for
    /// a null or stale handle.
    pub fn identity_hash(&mut self, obj: JRef) -> i32 {
        match self.mem.assign_identity(obj) {
            Ok(id) => id as i32,
            Err(_) => 0,
        }
    }

    /// The id of `name` in the root scope, assigned on first sight. Array names have ids too, and
    /// no class is loaded.
    pub fn class_id(&mut self, name: &str) -> u32 {
        self.class_id_in(ScopeId::ROOT, name)
    }

    /// The id of `name` in `scope`. Ids start at 1, and those of unloaded classes are reused.
    pub fn class_id_in(&mut self, scope: ScopeId, name: &str) -> u32 {
        if let Some(id) = self.lookups.class_id(scope, name) {
            return id;
        }
        let id = self.register_class_id(scope, name);
        self.lookups.put_class_id(scope, name, id);
        id
    }

    fn register_class_id(&mut self, scope: ScopeId, name: &str) -> u32 {
        let mut s = self.shared.lock().unwrap();
        if let Some(&id) = s
            .class_ids
            .get(name)
            .and_then(|m| m.get(&scope))
        {
            return id;
        }
        let kind = crate::objects::kind_bits(name);
        let id = match s.reusable_id() {
            Some(id) => {
                let i = id as usize - 1;
                s.class_id_names[i] = name.to_string();
                s.class_kinds[i] = kind;
                s.class_id_scopes[i] = scope;
                id
            }
            None => {
                s.class_id_names.push(name.to_string());
                s.class_kinds.push(kind);
                s.class_id_scopes.push(scope);
                s.class_id_names.len() as u32
            }
        };
        s.class_ids
            .entry(name.to_string())
            .or_default()
            .insert(scope, id);
        drop(s);
        self.class_info(id);
        id
    }

    /// `None` for an id that was never assigned.
    pub fn class_scope(&self, id: u32) -> Option<ScopeId> {
        if id == 0 {
            return None;
        }
        self.shared
            .lock()
            .unwrap()
            .class_id_scopes
            .get(id as usize - 1)
            .copied()
    }

    /// The id of a linked class, cached in its entry.
    pub(crate) fn entry_class_id(&mut self, entry: &Arc<ClassEntry>) -> u32 {
        let cached = entry.class_id.load(std::sync::atomic::Ordering::Relaxed);
        if cached != 0 {
            return cached;
        }
        let id = self.class_id_in(entry.scope, &entry.name);
        // A racing thread stores the same id.
        entry
            .class_id
            .store(id, std::sync::atomic::Ordering::Relaxed);
        id
    }

    /// `None` for an id that was never assigned.
    pub fn class_name(&self, id: u32) -> Option<String> {
        if id == 0 {
            return None;
        }
        if let Some(name) = self.fast.class_name(id) {
            return Some(name.to_string());
        }
        self.shared
            .lock()
            .unwrap()
            .class_id_names
            .get(id as usize - 1)
            .cloned()
    }

    /// The `objects::KIND_*` bits of `id`; `None` if it was never assigned.
    pub fn class_kind(&self, id: u32) -> Option<u8> {
        if id == 0 {
            return None;
        }
        if let Some(kind) = self.fast.class_kind(id) {
            return Some(kind);
        }
        self.shared
            .lock()
            .unwrap()
            .class_kinds
            .get(id as usize - 1)
            .copied()
    }

    /// `class_name(id) == name` without a copy.
    pub fn class_name_is(&self, id: u32, name: &str) -> bool {
        if id == 0 {
            return false;
        }
        if let Some(known) = self.fast.class_name(id) {
            return known == name;
        }
        self.shared
            .lock()
            .unwrap()
            .class_id_names
            .get(id as usize - 1)
            .is_some_and(|n| n == name)
    }

    /// (name, `objects::KIND_*` bits, scope) of the classes registered after the first
    /// `known` ids; `None` for one that is unloaded.
    pub(crate) fn registered_classes<T>(&self, known: usize, f: impl Fn(&str, u8, ScopeId) -> T) -> Vec<Option<T>> {
        let s = self.shared.lock().unwrap();
        let rows = s.class_id_names.iter().zip(&s.class_kinds).zip(&s.class_id_scopes);
        rows.skip(known).map(|((name, &kind), &scope)| (!name.is_empty()).then(|| f(name, kind, scope))).collect()
    }

    /// Classes loaded and not unloaded, over all scopes.
    pub fn class_count(&self) -> usize {
        let s = self.shared.lock().unwrap();
        s.classes.values().flatten().filter(|(scope, e)| **scope == e.scope).count()
    }

    /// Class ids handed out, including those free for reuse.
    pub fn class_id_count(&self) -> usize {
        self.shared.lock().unwrap().class_id_names.len()
    }

    /// `None` if it was never set; `bdj-corelib` knows the defaults.
    pub fn get_property(&self, name: &str) -> Option<String> {
        self.shared.lock().unwrap().sys_props.get(name).cloned()
    }

    pub fn set_property(&mut self, name: String, value: String) {
        self.shared.lock().unwrap().sys_props.insert(name, value);
    }

    /// The next `Math.random` value, in `[0, 1)`: the top 53 bits of an xorshift64 state.
    pub fn next_random(&mut self) -> f64 {
        let mut s = self.shared.lock().unwrap();
        let mut v = s.rng_state;
        v ^= v << 13;
        v ^= v >> 7;
        v ^= v << 17;
        s.rng_state = v;
        ((v >> 11) as f64) * (1.0 / (1u64 << 53) as f64)
    }

    /// `System.currentTimeMillis`, shifted by `set_wall_clock_offset_millis`.
    pub fn current_time_millis(&self) -> i64 {
        let wall = match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_millis() as i64,
            Err(_) => 0,
        };
        wall.saturating_add(wall_clock_offset_millis())
    }

    /// `System.nanoTime`, counted from the construction of the session.
    pub fn elapsed_nanos(&self) -> i64 {
        self.shared.lock().unwrap().boot.elapsed().as_nanos() as i64
    }

    /// Register or replace a native.
    pub fn register_native(
        &mut self,
        class: impl Into<String>,
        name: impl Into<String>,
        descriptor: impl Into<String>,
        f: impl for<'a> Fn(&[Value], &mut NativeCtx<'a>) -> Result<Option<Value>, JavaFault>
            + Send
            + Sync
            + 'static,
    ) {
        self.shared
            .lock()
            .unwrap()
            .natives
            .register(class, name, descriptor, f);
        self.code_epoch.fetch_add(1, Ordering::Release);
    }

    /// Register natives in bulk. `f` must not use the machine: the shared lock is held.
    pub fn with_natives(&mut self, f: impl FnOnce(&mut NativeRegistry)) {
        f(&mut self.shared.lock().unwrap().natives);
        self.code_epoch.fetch_add(1, Ordering::Release);
    }

    pub fn native_count(&self) -> usize {
        self.shared.lock().unwrap().natives.len()
    }

    pub fn set_max_call_depth(&mut self, depth: usize) {
        self.max_depth = depth;
    }

    /// Native calls active on this thread: a native sees at least 1, and one reached from it
    /// through Java sees 2.
    pub fn native_depth(&self) -> usize {
        self.native_depth
    }

    /// Instructions this thread may run before `Trap::StepBudgetExhausted`; `None` for no limit.
    pub fn set_step_budget(&mut self, budget: Option<u64>) {
        self.budget = budget;
    }

    /// Run all bytecode on the checked interpreter, the reference the fast tier is
    /// compared with in tests. Results, faults and step counts must not change.
    #[doc(hidden)]
    pub fn set_checked_only(&mut self, on: bool) {
        self.fast.disabled = on;
    }

    /// Collect at every safepoint and every call from Rust, so that tests notice a
    /// reference nothing keeps. Only in builds with debug assertions.
    pub fn set_collect_always(&mut self, on: bool) {
        self.mem.set_collect_always(on);
    }

    /// Instructions executed by this machine.
    pub fn steps_executed(&self) -> u64 {
        self.steps
    }

    /// Add classes that shadow the loader's; the latest addition of a name wins. Classes already
    /// loaded stay as they are.
    pub fn add_host_classes(&mut self, classes: impl IntoIterator<Item = (&'static str, Vec<u8>)>) {
        self.shared.lock().unwrap().host_classes.extend(classes);
    }

    /// Forget the loaded classes of these names in every scope, so that they are looked up again.
    /// Frames and objects keep the class they have.
    pub fn evict_cached_classes(&mut self, names: &[&str]) -> usize {
        let mut s = self.shared.lock().unwrap();
        let before = s.classes.len();
        s.classes
            .retain(|name, _| !names.contains(&name.as_str()));
        self.code_epoch.fetch_add(1, Ordering::Release);
        before - s.classes.len()
    }

    /// Whether any scope has linked the class.
    pub fn is_class_loaded(&self, name: &str) -> bool {
        self.shared.lock().unwrap().classes.contains_key(name)
    }

    /// Load, link and verify a class in the root scope.
    pub fn load_class(&mut self, name: &str) -> Result<Arc<ClassEntry>, VmError> {
        self.load_class_in(ScopeId::ROOT, name)
    }

    /// Run `<clinit>` if needed, superclass first. A no-op for the thread that is already running
    /// it (JVMS 5.5); another thread waits. If it fails, later uses raise `NoClassDefFoundError`.
    pub(crate) fn ensure_initialized(
        &mut self,
        entry: &Arc<ClassEntry>,
    ) -> Result<(), VmError> {
        if self.class_depth >= CLASS_DEPTH_CAP {
            return Err(JavaFault::StackOverflowError.into());
        }
        self.class_depth += 1;
        let mark = self.mem.open_locals(true);
        let result = self.ensure_initialized_inner(entry);
        self.mem.close_locals(mark);
        self.class_depth -= 1;
        self.carry(&result);
        result
    }

    fn ensure_initialized_inner(&mut self, entry: &Arc<ClassEntry>) -> Result<(), VmError> {
        // The check and the change to `Initializing` must be one critical section, or two threads
        // could both run `<clinit>`. The lock is not reentrant, so it is released before any Java
        // runs.
        {
            let mut state = entry.init_state.lock().unwrap();
            match state.state {
                InitState::Initialized => return Ok(()),
                InitState::Failed => {
                    return Err(uninitializable(entry))
                }
                InitState::Initializing => {
                    if state.initializer == Some(std::thread::current().id()) {
                        return Ok(());
                    }
                    drop(state);
                    return self.wait_for_clinit(entry);
                }
                InitState::Loaded => {}
            }
            state.state = InitState::Initializing;
            state.initializer = Some(std::thread::current().id());
        }

        for (slot, text) in string_constants(entry) {
            match self.intern_units(text) {
                Ok(r) => _ = entry.statics.set(slot, &Value::Ref(r)),
                Err(e) => {
                    set_init_state(entry, InitState::Failed);
                    return Err(e.into());
                }
            }
        }

        if let Some(sup_name) = entry.super_name.clone() {
            let sup = match self.load_class_in(entry.scope, &sup_name) {
                Ok(s) => s,
                Err(e) => {
                    set_init_state(entry, InitState::Failed);
                    return Err(e);
                }
            };
            if let Err(e) = self.ensure_initialized(&sup) {
                set_init_state(entry, InitState::Failed);
                return Err(e);
            }
        }

        let hook = self.shared.lock().unwrap().native_clinits.get(&entry.name).cloned();
        if let Some(hook) = hook {
            let hooked = self.in_native(|m| hook(&mut NativeCtx::new_in(m, entry.scope)));
            if let Err(e) = hooked {
                set_init_state(entry, InitState::Failed);
                return Err(self.initializer_failure(e.into()));
            }
        } else if let Some(cl) = find_declared_method(entry, "<clinit>", "()V") {
            let cl = Arc::clone(cl);
            if let Err(e) = self.run_method(entry, &cl, &[]) {
                set_init_state(entry, InitState::Failed);
                return Err(self.initializer_failure(e));
            }
        }
        set_init_state(entry, InitState::Initialized);
        Ok(())
    }

    /// Run Rust code that may hold references and call Java.
    fn in_native<T: Carried>(&mut self, f: impl FnOnce(&mut Machine) -> T) -> T {
        self.native_depth += 1;
        let mark = self.mem.open_locals(true);
        let result = f(self);
        self.mem.close_locals(mark);
        self.native_depth -= 1;
        self.carry(&result);
        result
    }

    /// What an initializer that ended with `e` makes the class's first use throw: an
    /// `Error` as it is, anything else as the cause of an `ExceptionInInitializerError`.
    fn initializer_failure(&mut self, e: VmError) -> VmError {
        const WRAPPER: &str = "java/lang/ExceptionInInitializerError";
        let class = match &e {
            VmError::Trap(_) => return e,
            VmError::Java(f) => f.java_class().map(str::to_string),
            VmError::Thrown(t) => Some(t.class_name.clone()),
        };
        let Some(class) = class else { return e };
        let scope = self.exception_scope(&e);
        if !matches!(self.catch_matches(scope, &class, ScopeId::ROOT, "java/lang/Error"), Ok(false)) {
            return e;
        }
        let Value::Ref(wrapper) = self.materialize_throwable(WRAPPER, None) else { return e };
        let layout = self.runtime_class(wrapper).and_then(|c| self.instance_layout(&c));
        let Ok(layout) = layout else { return e };
        if let Value::Ref(cause) = self.exception_object(e, &class) {
            self.set_cause(wrapper, &layout, cause);
        }
        VmError::Thrown(Thrown { class_name: WRAPPER.to_string(), obj: Some(wrapper), trace: Vec::new() })
    }

    /// Set `Throwable.cause`, unless the world's `Throwable` has none.
    fn set_cause(&mut self, throwable: JRef, layout: &objects::InstanceLayout, cause: JRef) {
        const CAUSE: &str = "Ljava/lang/Throwable;";
        if let Some(slot) = layout.slot_of("cause", CAUSE, "java/lang/Throwable") {
            let _ = self.field_set(throwable, layout.offsets[slot], CAUSE, Value::Ref(cause));
        }
    }

    /// Wait until another thread has finished initializing `entry`.
    fn wait_for_clinit(&mut self, entry: &Arc<ClassEntry>) -> Result<(), VmError> {
        loop {
            // The initializing thread may be parked for a collection, which must then
            // not wait for this one.
            self.stw_safepoint(&[]);
            // It also needs the heap this one holds.
            self.mem.sleep_unheld(std::time::Duration::from_micros(100));
            let rec = *entry.init_state.lock().unwrap();
            match rec.state {
                InitState::Initialized => return Ok(()),
                InitState::Failed => {
                    return Err(uninitializable(entry))
                }
                InitState::Loaded | InitState::Initializing => continue,
            }
        }
    }

    pub(crate) fn build_frame(
        &self,
        owner: &Arc<ClassEntry>,
        method: &Arc<MethodData>,
        args: &[Value],
    ) -> Result<Frame, JavaFault> {
        let code = method.code.clone().ok_or_else(|| {
            JavaFault::AbstractMethodError {
                method: format!("{}.{}{}", owner.name, method.name, method.descriptor),
            }
        })?;
        Frame::build(Arc::clone(owner), Arc::clone(method), code, args)
    }

    /// Call a static method from the host. `args` are the parameters in descriptor order, with one
    /// value for a `long` or `double`; the result is `None` for `void`.
    pub fn invoke_static(
        &mut self,
        class: &str,
        method: &str,
        descriptor: &str,
        args: &[Value],
    ) -> Result<Option<Value>, VmError> {
        self.invoke_static_in(ScopeId::ROOT, class, method, descriptor, args)
    }

    /// `invoke_static` with the class looked up in `scope`.
    pub fn invoke_static_in(
        &mut self,
        scope: ScopeId,
        class: &str,
        method: &str,
        descriptor: &str,
        args: &[Value],
    ) -> Result<Option<Value>, VmError> {
        let owner = self.load_class_in(scope, class)?;
        let (method_owner, mi) = self.find_virtual(&owner, method, descriptor).ok_or_else(|| {
            VmError::Java(JavaFault::NoSuchMethodError {
                owner: class.to_string(),
                name: method.to_string(),
                descriptor: descriptor.to_string(),
            })
        })?;
        if mi.parsed.params().len() != args.len() {
            return Err(VmError::Java(JavaFault::IncompatibleClassChangeError {
                what: format!(
                    "{}.{}{}: {} argument(s) supplied, descriptor takes {}",
                    class,
                    method,
                    descriptor,
                    args.len(),
                    mi.parsed.params().len()
                ),
            }));
        }
        // This comes before initialization and binding: `invokestatic` on an instance native is an
        // `IncompatibleClassChangeError`, not a call without a receiver.
        if mi.access_flags & bdj_classfile::AccessFlags::STATIC == 0 {
            return Err(VmError::Java(JavaFault::IncompatibleClassChangeError {
                what: format!("{}.{} is not static", method_owner.name, method),
            }));
        }
        // An error that escaped before the first instruction may have left frames behind.
        self.unwind_trace.clear();
        // JVMS 5.5: the class that declares the method is initialized, for natives as well.
        self.ensure_initialized(&method_owner)?;
        if mi.is_native {
            let sync_guard = self.enter_method_monitor(&method_owner, &mi, args)?;
            let result = self.call_native(&method_owner, &mi, args, scope);
            drop(sync_guard);
            return result;
        }
        self.run_method(&method_owner, &mi, args).map_err(|e| self.finalize_uncaught(e))
    }

    /// Look up and run a registered native with `args` (receiver first). `scope` is
    /// the class scope the native resolves names in.
    fn call_native(
        &mut self,
        owner: &Arc<ClassEntry>,
        mi: &MethodData,
        args: &[Value],
        scope: ScopeId,
    ) -> Result<Option<Value>, VmError> {
        let f = self.find_native(owner, mi)?;
        self.run_native(&*f, owner, mi, args, scope)
    }

    pub(crate) fn find_native(&self, owner: &ClassEntry, mi: &MethodData) -> Result<NativeFn, VmError> {
        let s = self.shared.lock().unwrap();
        s.natives.get(&owner.name, &mi.name, &mi.descriptor).ok_or_else(|| {
            let method = format!("{}.{}{}", owner.name, mi.name, mi.descriptor);
            if std::env::var("BDJ_SILE_TRACE").is_ok() {
                eprintln!("[SILE] {method}");
            }
            JavaFault::UnsatisfiedLinkError { method }.into()
        })
    }

    pub(crate) fn find_leaf(&self, owner: &ClassEntry, mi: &MethodData) -> Option<LeafFn> {
        let plain = mi.parsed.params().len() < MAX_ARGS && !mi.is(AccessFlags::SYNCHRONIZED) && !NATIVE_PROFILE.is_on();
        let s = self.shared.lock().unwrap();
        plain.then(|| s.natives.leaf(&owner.name, &mi.name, &mi.descriptor))?
    }

    pub(crate) fn run_native(
        &mut self,
        f: &NativeBody,
        owner: &ClassEntry,
        mi: &MethodData,
        args: &[Value],
        scope: ScopeId,
    ) -> Result<Option<Value>, VmError> {
        self.native_depth += 1;
        let locals = self.mem.open_locals(true);
        for arg in args {
            if let Value::Ref(r) = arg {
                self.mem.keep(*r);
            }
        }
        // One ownership span for all of the native's heap accesses.
        let hold = self.mem.hold();
        let started = NATIVE_PROFILE.is_on().then(std::time::Instant::now);
        let result = f(args, &mut NativeCtx::new_in(self, scope));
        drop(hold);
        if let Some(t0) = started {
            let key = format!("{}.{}{}", owner.name, mi.name, mi.descriptor);
            let table = NATIVE_PROFILE_TABLE.get_or_init(Default::default);
            if let Ok(mut guard) = table.lock() {
                let e = guard.entry(key).or_default();
                e.0 += 1;
                e.1 += t0.elapsed().as_nanos() as u64;
            }
        }
        self.native_depth -= 1;
        self.mem.close_locals(locals);
        match &result {
            Ok(Some(Value::Ref(r))) => self.mem.record(*r),
            Ok(_) => {}
            Err(e) => self.carry(e),
        }
        result.map_err(VmError::from)
    }

    /// A new instance with all fields zero.
    pub fn alloc_instance_obj(
        &mut self,
        entry: &Arc<ClassEntry>,
        layout: &objects::InstanceLayout,
    ) -> Result<JRef, JavaFault> {
        let class_id = self.entry_class_id(entry);
        self.mem
            .alloc(layout.size, class_id, &layout.oop_map)
            .map_err(objects::heap_fault)
    }

    /// The scope of the object's class; the root scope if unknown.
    pub(crate) fn runtime_scope(&self, r: JRef) -> ScopeId {
        self.obj_class_id(r)
            .ok()
            .and_then(|id| self.class_scope(id))
            .unwrap_or(ScopeId::ROOT)
    }

    /// The name and scope of class `id`, under one lock. `r` is only for the error message.
    pub(crate) fn name_and_scope_of_id(
        &self,
        r: JRef,
        id: u32,
    ) -> Result<(String, ScopeId), VmError> {
        let s = self.shared.lock().unwrap();
        let name = s
            .class_id_names
            .get(id as usize - 1)
            .cloned()
            .ok_or_else(|| {
                VmError::Java(JavaFault::IncompatibleClassChangeError {
                    what: format!("object at {r} carries unassigned class id {id}"),
                })
            })?;
        let scope = s
            .class_id_scopes
            .get(id as usize - 1)
            .copied()
            .unwrap_or(ScopeId::ROOT);
        Ok((name, scope))
    }

    /// The name and scope of the object's class.
    pub(crate) fn runtime_name_and_scope(&self, r: JRef) -> Result<(String, ScopeId), VmError> {
        let id = self.obj_class_id(r)?;
        self.name_and_scope_of_id(r, id)
    }

    /// The class of the object, resolved in its own scope.
    pub fn runtime_class(&mut self, r: JRef) -> Result<Arc<ClassEntry>, VmError> {
        let id = self.obj_class_id(r)?;
        if let Some(e) = self.lookups().runtime(id) {
            return Ok(Arc::clone(e));
        }
        let (hit, name, scope) = {
            let s = self.shared.lock().unwrap();
            let name = s
                .class_id_names
                .get(id as usize - 1)
                .cloned()
                .ok_or_else(|| {
                    VmError::Java(JavaFault::IncompatibleClassChangeError {
                        what: format!("object at {r} carries unassigned class id {id}"),
                    })
                })?;
            let scope = s
                .class_id_scopes
                .get(id as usize - 1)
                .copied()
                .unwrap_or(ScopeId::ROOT);
            let hit = s
                .classes
                .get(&name)
                .and_then(|m| m.get(&scope))
                .map(Arc::clone);
            (hit, name, scope)
        };
        let entry = match hit {
            Some(e) => e,
            None => self.load_class_in(scope, &name)?,
        };
        self.lookups.put_runtime(id, &entry);
        Ok(entry)
    }

    /// A new `java/lang/String` that is not interned.
    pub fn new_string_obj(&mut self, s: &str) -> Result<JRef, JavaFault> {
        let units = objects::utf16_units(s);
        let class_id = self.class_id(objects::STR_CLASS_NAME);
        objmodel::alloc_string(&mut self.mem, class_id, &units).map_err(objects::heap_fault)
    }

    /// The interned `java/lang/String` for `s`.
    pub(crate) fn intern_string_pub(&mut self, s: &str) -> Result<JRef, JavaFault> {
        self.intern_units(objects::utf16_units(s))
    }

    /// The interned `java/lang/String` with this content, which need not be valid UTF-16.
    pub(crate) fn intern_units(&mut self, units: Vec<u16>) -> Result<JRef, JavaFault> {
        if let Some(&obj) = self.shared.lock().unwrap().intern.get(&units) {
            return Ok(obj);
        }
        let class_id = self.class_id(objects::STR_CLASS_NAME);
        let obj = objmodel::alloc_string(&mut self.mem, class_id, &units)
            .map_err(objects::heap_fault)?;
        self.shared.lock().unwrap().intern.insert(units, obj);
        Ok(obj)
    }

    /// `String.intern()`: the string already interned with these units, or `obj` itself, which then
    /// is the one.
    pub(crate) fn intern_obj_pub(&mut self, units: &[u16], obj: JRef) -> Result<JRef, JavaFault> {
        let key = units.to_vec();
        {
            let g = self.shared.lock().unwrap();
            if let Some(&existing) = g.intern.get(&key) {
                return Ok(existing);
            }
        }
        self.shared.lock().unwrap().intern.insert(key, obj);
        Ok(obj)
    }

    /// The `java/lang/Class` object for `name` in the root scope: an internal name, an array
    /// descriptor or a primitive name. Loads nothing.
    pub(crate) fn class_object_pub(&mut self, name: &str) -> Result<JRef, JavaFault> {
        self.class_object_pub_in(ScopeId::ROOT, name)
    }

    /// The `java/lang/Class` object for `name` as seen from `scope`.
    pub fn class_object_pub_in(
        &mut self,
        scope: ScopeId,
        name: &str,
    ) -> Result<JRef, JavaFault> {
        let key = (self.class_object_scope(scope, name), name.to_string());
        {
            let g = self.shared.lock().unwrap();
            if let Some(&obj) = g.class_objs.get(&key) {
                return Ok(obj);
            }
        }
        // The object has no fields: the class it stands for is in `class_obj_names`.
        let class_id = self.class_id(objects::CLASS_CLASS_NAME);
        let obj = objmodel::alloc_class_obj(&mut self.mem, class_id)
            .map_err(objects::heap_fault)?;
        // Another thread may have been faster. The first object must win, because static
        // synchronized methods lock it.
        let mut g = self.shared.lock().unwrap();
        if let Some(&existing) = g.class_objs.get(&key) {
            return Ok(existing);
        }
        g.class_obj_names.insert(obj, key.clone());
        g.class_objs.insert(key, obj);
        Ok(obj)
    }

    /// The scope defining class `name` as seen from `scope`, so that every scope gets the
    /// same `Class` for a class they share.
    fn class_object_scope(&mut self, scope: ScopeId, name: &str) -> ScopeId {
        const PRIMITIVES: [&str; 9] =
            ["boolean", "byte", "char", "short", "int", "long", "float", "double", "void"];
        if scope == ScopeId::ROOT || PRIMITIVES.contains(&name) {
            return ScopeId::ROOT;
        }
        self.array_scope(name, scope).unwrap_or(scope)
    }

    /// The scope a native called on `r` resolves classes in: that of the receiver's class,
    /// or of the class the receiver stands for.
    pub(crate) fn receiver_scope(&self, r: JRef) -> ScopeId {
        let represented = self.shared.lock().unwrap().class_obj_names.get(&r).map(|(scope, _)| *scope);
        represented.unwrap_or_else(|| self.runtime_scope(r))
    }

    /// The roots of a collection, except for the global handles, which `MemoryCore` adds: this
    /// thread's frames, the published frames of all threads, statics, interned strings, class
    /// objects and `Thread` objects.
    fn gc_roots(&self) -> Vec<JRef> {
        let mut roots = self.frame_root_snapshot();
        let table;
        {
            let s = self.shared.lock().unwrap();
            // A closed scope's statics and class objects are not roots; its group decides whether
            // they live.
            let open = |scope: ScopeId| !s.scopes.get(&scope).is_some_and(|x| x.closed);
            for m in s.classes.values() {
                for e in m.values().filter(|e| open(e.scope)) {
                    roots.extend(e.statics.refs());
                }
            }
            roots.extend(s.intern.values().copied());
            roots.extend(s.class_objs.iter().filter(|((scope, _), _)| open(*scope)).map(|(_, &obj)| obj));
            for published in s.published_roots.values() {
                roots.extend(published.iter().copied());
            }
            table = Arc::clone(&s.threads);
        }
        roots.extend(table.root_objects());
        roots
    }

    /// Withdraw this thread's published roots. Must not panic on a poisoned lock, since `Drop`
    /// calls it.
    pub(crate) fn unpublish_roots(&mut self) {
        if let Ok(mut s) = self.shared.lock() {
            s.published_roots.remove(&tid());
            s.published_scopes.remove(&tid());
        }
        self.has_published = false;
    }

    fn frame_root_snapshot(&self) -> Vec<JRef> {
        let mut roots = Vec::new();
        self.push_frame_roots(&mut roots);
        roots
    }

    fn push_frame_roots(&self, roots: &mut Vec<JRef>) {
        self.mem.push_locals(roots);
        for f in &self.frames {
            f.push_roots(roots);
        }
        self.push_fast_roots(roots);
    }

    /// If a collection is requested, publish this thread's roots (`extra` are values
    /// not yet in any frame) and park until it is over.
    pub(crate) fn stw_safepoint(&mut self, extra: &[Value]) {
        if self.stw.requested() {
            self.publish_roots_extra(extra, None);
            self.stw.poll();
        }
    }

    /// The safepoint at a call from Rust, whose `args` are in no frame yet.
    pub(crate) fn entry_safepoint(&mut self, args: &[Value]) {
        self.stw_safepoint(args);
        if self.mem.collects_always() {
            self.mem.want_collection();
            let mark = self.mem.open_locals(true);
            self.carry_all(args);
            self.stw_collect();
            self.mem.close_locals(mark);
        }
    }

    /// The periodic check both tiers make every [`GC_POLL_INTERVAL`] instructions.
    /// Returns the instructions left until the next one.
    pub(crate) fn poll(&mut self) -> Result<i64, VmError> {
        if let Some(budget) = self.budget.filter(|&b| self.steps > b) {
            self.steps = budget + 1;
            return Err(Trap::StepBudgetExhausted.into());
        }
        self.safepoint();
        Ok(self.poll_interval())
    }

    pub(crate) fn poll_interval(&self) -> i64 {
        self.clamp_fuel((GC_POLL_INTERVAL - self.steps % GC_POLL_INTERVAL) as i64)
    }

    /// Never let `fuel` run past the step budget.
    #[inline]
    pub(crate) fn clamp_fuel(&self, fuel: i64) -> i64 {
        match self.budget {
            Some(b) => fuel.min(b.saturating_sub(self.steps).min(i64::MAX as u64) as i64),
            None => fuel,
        }
    }

    fn safepoint(&mut self) {
        if SAMPLE_STACK.is_on() {
            self.sample_stack();
        }
        // Also inside natives' callbacks, where a collection has to wait.
        self.mem.yield_hold_if_wanted();
        self.stw_safepoint(&[]);
        // Collections do not wait for a thread outside the session, so its roots
        // must always be on display.
        if !self.stw_self_member && self.stw.present_count() > 0 {
            self.publish_thread_roots();
        }
        if self.mem.collects_always() {
            self.mem.want_collection();
        }
        if self.mem.pressure() {
            self.stw_collect();
        }
        self.sync_epoch();
    }

    /// `BODYJAR_VM_SAMPLE_STACK`: print the Java stack now and then, and whenever the
    /// time between two polls shows a stall.
    fn sample_stack(&self) {
        thread_local! {
            static LAST: std::cell::Cell<(u64, Option<std::time::Instant>)> = const { std::cell::Cell::new((0, None)) };
        }
        let (window, now) = (self.steps / SAMPLE_STACK_INTERVAL, std::time::Instant::now());
        let (last_window, last_time) = LAST.replace((window, Some(now)));
        if window != last_window {
            self.emit_stack_sample();
        }
        let gap = last_time.map_or(0.0, |t| (now - t).as_secs_f64() * 1e3);
        if gap > 100.0 {
            println!(
                "[vm-stall] {} gap={gap:.1}ms steps={}{}",
                self.current_thread_name(),
                self.steps,
                self.stack_sample()
            );
        }
    }

    /// Stop the other threads and collect. Only the thread whose request set the flag does so; any
    /// other returns and parks at its next safepoint. No lock may be held here, because the threads
    /// being waited for may need it.
    pub(crate) fn stw_collect(&mut self) {
        if !self.stw.request() {
            return;
        }
        self.publish_thread_roots();
        self.stw.wait_for_parked();
        self.poll_gc();
        self.stw.release();
    }

    fn note_gc_report(&mut self, report: &crate::mem::GcReport) {
        self.gc_collects += 1;
        self.gc_pause_ns += report.pause_ns;
        self.gc_marked += report.marked_objects;
        self.gc_last_live_bytes = report.live_bytes;
    }

    fn poll_gc(&mut self) {
        let roots = self.gc_roots();
        let finalizable = self.finalizable_ids();
        let (scopes, mut groups) = self.closed_scopes();
        let result = self.mem.collect_groups_if_needed(&roots, &finalizable, &mut groups);
        let collected = result.is_some();
        if let Some((report, queued)) = result {
            self.note_gc_report(&report);
            self.handoff_finalization(&queued);
            self.unload(scopes.into_iter().zip(&groups).filter(|(_, g)| !g.live).map(|(s, _)| s).collect());
        }
        self.prune_monitors();
        self.prune_timers();
        if collected {
            self.sweep_thread_records();
        }
    }

    /// Forget the finished threads whose `Thread` object is gone. While the object is alive Java
    /// can still ask for the thread's state or join it. Run this after a collection, which is what
    /// makes the handles stale.
    fn sweep_thread_records(&mut self) {
        let table = self.thread_table();
        let candidates = table.reap_candidates();
        if candidates.is_empty() {
            return;
        }
        let mut dead: Vec<crate::thread::ThreadId> = Vec::new();
        for (id, obj) in candidates {
            match obj {
                // Never had a `Thread` object, so Java cannot ask.
                None => dead.push(id),
                Some(o) => {
                    if self.mem.resolve(o).is_err() {
                        dead.push(id);
                    }
                }
            }
        }
        table.retire(&dead);
    }

    /// The ids of the classes with a `finalize()` below Object's. Recomputed only if classes were
    /// linked or unloaded since.
    fn finalizable_ids(&mut self) -> std::collections::HashSet<u32> {
        let mut s = self.shared.lock().unwrap();
        if s.finalizable_dirty {
            s.finalizable.clear();
            let keys: Vec<(ScopeId, String)> = s
                .classes
                .iter()
                .flat_map(|(n, m)| m.keys().map(move |&sc| (sc, n.clone())))
                .collect();
            for (scope, name) in keys {
                if !Self::chain_declares_finalize(&s, scope, &name) {
                    continue;
                }
                if let Some(&id) = s.class_ids.get(&name).and_then(|m| m.get(&scope)) {
                    s.finalizable.insert(id);
                }
            }
            s.finalizable_dirty = false;
        }
        s.finalizable.clone()
    }

    /// Whether the class or a superclass other than Object declares `finalize()V`. A cyclic chain
    /// stops at the repeat.
    fn chain_declares_finalize(s: &Shared, scope: ScopeId, name: &str) -> bool {
        let mut cur = name.to_string();
        let mut cur_scope = scope;
        let mut visited: Vec<String> = Vec::new();
        loop {
            if cur == "java/lang/Object" || visited.contains(&cur) {
                return false;
            }
            visited.push(cur.clone());
            let entry = match s.classes.get(&cur).and_then(|m| m.get(&cur_scope)) {
                Some(e) => e,
                None => return false,
            };
            if entry
                .methods
                .iter()
                .any(|m| m.name == "finalize" && m.descriptor == "()V")
            {
                return true;
            }
            match entry.super_name.clone() {
                Some(super_name) => {
                    cur_scope = entry.scope;
                    cur = super_name;
                }
                None => return false,
            }
        }
    }

    /// Queue objects for finalization, starting the Finalizer thread the first time.
    fn handoff_finalization(&mut self, queued: &[JRef]) {
        if queued.is_empty() {
            return;
        }
        let hub = {
            let s = self.shared.lock().unwrap();
            Arc::clone(&s.finalizers)
        };
        for &r in queued {
            hub.queue.push(r);
        }
        if hub.try_claim_spawn() {
            let parts = self.fork_parts();
            let table = self.thread_table();
            let record = table.register(true, "system");
            record.set_name("Finalizer");
            std::thread::spawn(move || {
                crate::finalization::finalizer_run_wrapper(parts, record, hub)
            });
        }
    }

    /// To be called when `finalize()` has returned for `r`: the object stops being a root, and the
    /// next collection frees it unless Java stored a reference to it.
    pub fn finalize_completed(&mut self, r: JRef) -> Result<(), VmError> {
        self.mem
            .finalize_completed(r)
            .map_err(|e| objects::heap_fault(e).into())
    }

    /// Tell the Finalizer thread to stop once its queue is empty. Does nothing if it never started.
    pub fn stop_finalizer(&self) {
        let s = self.shared.lock().unwrap();
        s.finalizers.queue.request_stop();
    }

    /// Objects waiting for `finalize()`.
    pub fn finalization_queue_len(&self) -> usize {
        let s = self.shared.lock().unwrap();
        s.finalizers.queue.len()
    }

    /// Run `frame` on the checked tier to completion, on top of whatever is running.
    pub(crate) fn run_frame(&mut self, mut frame: Frame) -> Result<Outcome, VmError> {
        let _hold = self.mem.hold();
        self.entry_safepoint(&frame.locals);
        // Monitor first, depth second: an overflow drops the guard with the frame.
        if frame.sync.is_none() {
            frame.sync = self.enter_method_monitor(&frame.owner.clone(), &frame.method.clone(), &frame.locals)?;
        }
        if self.depth >= self.max_depth {
            return Err(JavaFault::StackOverflowError.into());
        }
        self.depth += 1;
        self.frames.push(frame);
        let entry = self.frames.len() - 1;
        let mark = self.mem.open_locals(false);
        let result = self.dispatch(entry);
        self.mem.close_locals(mark);
        debug_assert_eq!(self.frames.len(), entry);
        self.depth -= 1;
        self.carry(&result);
        result
    }

    /// Print the thread's name and stack as a `[vm-sample]` line.
    fn emit_stack_sample(&self) {
        static T0: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let t0 = T0.get_or_init(std::time::Instant::now);
        println!(
            "[vm-sample] [+{:.1}s] {} steps={}{}",
            t0.elapsed().as_secs_f64(),
            self.current_thread_name(),
            self.steps,
            self.stack_sample()
        );
    }

    /// The Java stack, innermost frame first, each as ` owner.method(desc)@pc` with a leading
    /// space.
    pub fn stack_sample(&self) -> String {
        let mut by_depth = vec![None; self.depth];
        for (depth, line) in self.fast_frame_lines() {
            if let Some(slot) = by_depth.get_mut(depth - 1) {
                *slot = Some(line);
            }
        }
        // The checked tier's frames fill the depths the fast tier's leave free.
        let mut checked = self.frames.iter();
        for slot in by_depth.iter_mut().filter(|s| s.is_none()) {
            *slot = checked
                .next()
                .map(|f| format!("{}.{}{}@{}", f.owner.name, f.method.name, f.method.descriptor, f.pc));
        }
        by_depth.iter().rev().flatten().map(|line| format!(" {line}")).collect()
    }

    /// This thread's record name, if attached (`<none>` otherwise).
    pub fn current_thread_name(&self) -> String {
        self.thread_table()
            .current()
            .map(|r| r.name())
            .unwrap_or_else(|| "<none>".to_string())
    }

    /// The checked tier's loop: run the frame at index `entry` and everything it
    /// calls. The current frame is taken out of the arena while its instruction runs.
    fn dispatch(&mut self, entry: usize) -> Result<Outcome, VmError> {
        loop {
            self.steps += 1;
            if self.budget.is_some_and(|budget| self.steps > budget) {
                self.depth -= self.frames.len() - 1 - entry;
                self.frames.truncate(entry);
                return Err(Trap::StepBudgetExhausted.into());
            }
            if self.steps.is_multiple_of(GC_POLL_INTERVAL) {
                self.safepoint();
            }
            let mut frame = self.frames.pop().expect("top frame");
            let pc = frame.pc;
            let mut ctl = match self.execute_one(&mut frame) {
                Ok(ctl) => ctl,
                Err(e) => LoopCtl::Fault(e),
            };
            if let LoopCtl::CallFast(owner, method, args) = ctl {
                self.frames.push(frame);
                let result = self.run_method(&owner, &method, &args);
                frame = self.frames.pop().expect("the calling frame");
                ctl = match result.and_then(|v| v.map_or(Ok(()), |v| frame.push(v).map_err(VmError::from))) {
                    Ok(()) => LoopCtl::Continue,
                    Err(e) => LoopCtl::Fault(e),
                };
            }
            match ctl {
                LoopCtl::CallFast(..) => unreachable!("replaced by its outcome above"),
                LoopCtl::Continue => self.frames.push(frame),
                LoopCtl::PushChild(child) => {
                    self.frames.push(frame);
                    self.frames.push(child);
                    self.depth += 1;
                }
                LoopCtl::Returned(outcome) => {
                    if self.frames.len() == entry {
                        return Ok(outcome);
                    }
                    self.depth -= 1;
                    let parent = self.frames.len() - 1;
                    if let Some(Err(e)) = outcome.map(|v| self.frames[parent].push(v)) {
                        self.depth -= parent - entry;
                        self.frames.truncate(entry);
                        return Err(e.into());
                    }
                }
                LoopCtl::Fault(e) => self.unwind(entry, frame, pc, e)?,
            }
        }
    }

    fn execute_one(&mut self, frame: &mut Frame) -> Result<LoopCtl, VmError> {
        let pc = frame.pc;
        let (ins, next_pc) = decode(&frame.code, pc, frame.major)?;
        frame.pc = next_pc;
        if !may_run_java(&ins) {
            return self.execute_decoded(frame, ins, pc, next_pc);
        }
        self.holding(frame, |m, frame| m.execute_decoded(frame, ins, pc, next_pc))
    }

    /// Run `f` with the references of `frame`, which is not in the arena, kept.
    fn holding<T>(&mut self, frame: &mut Frame, f: impl FnOnce(&mut Machine, &mut Frame) -> T) -> T {
        let mark = self.mem.open_locals(false);
        for v in frame.locals.iter().chain(&frame.stack) {
            if let Value::Ref(r) = v {
                self.mem.keep(*r);
            }
        }
        self.held_scopes.push(frame.owner.scope);
        let result = f(self, frame);
        self.held_scopes.pop();
        self.mem.close_locals(mark);
        result
    }

    fn execute_decoded(&mut self, frame: &mut Frame, ins: Ins, pc: usize, next_pc: usize) -> Result<LoopCtl, VmError> {
        if let Ins::Invoke(kind, idx) = ins {
            return self.exec_invoke(frame, kind, idx, pc);
        }
        Ok(match self.step(frame, &ins, pc, next_pc)? {
            StepResult::Continue => LoopCtl::Continue,
            StepResult::Done(outcome) => LoopCtl::Returned(outcome),
        })
    }

    /// Deliver `err`, raised by `frame` at `pc`, to the nearest handler down to frame
    /// `entry`; `Err` when there is none.
    fn unwind(&mut self, entry: usize, mut frame: Frame, mut pc: usize, mut err: VmError) -> Result<(), VmError> {
        loop {
            let (owner, method) = (Arc::clone(&frame.owner), Arc::clone(&frame.method));
            let caught = self.holding(&mut frame, |m, f| m.catch(&owner, &method, pc, err, &mut f.handler_entries));
            match caught {
                Ok(caught) => {
                    frame.stack.clear();
                    frame.stack.push(caught.exception);
                    frame.pc = caught.handler_pc;
                    self.frames.push(frame);
                    return Ok(());
                }
                Err(e) => err = e,
            }
            if self.frames.len() == entry {
                return Err(err);
            }
            self.depth -= 1;
            pc = frame.raise_pc;
            frame = self.frames.pop().expect("caller frame during unwind");
        }
    }

    /// A new instance of `class_name` without running its constructor, for a fault raised by the
    /// VM. Null if the class cannot be loaded or instantiated.
    pub fn materialize_throwable(&mut self, class_name: &str, message: Option<&str>) -> Value {
        let entry = match self.load_class(class_name) {
            Ok(e) if !e.is_interface && !e.is_abstract => e,
            _ => return Value::Ref(JRef::NULL),
        };
        match self.instance_layout(&entry) {
            Ok(layout) => {
                match self.alloc_instance_obj(&entry, &layout) {
                    Ok(obj) => {
                        // Minimal test worlds have a `Throwable` without this field.
                        if let Some(m) = message {
                            if let Some(slot) = layout
                                .slot_of("message", "Ljava/lang/String;", "java/lang/Throwable")
                            {
                                let units = objects::utf16_units(m);
                                let sid = self.class_id(objects::STR_CLASS_NAME);
                                if let Ok(mobj) =
                                    objmodel::alloc_string(&mut self.mem, sid, &units)
                                {
                                    let _ = self.field_set(
                                        obj,
                                        layout.offsets[slot],
                                        "Ljava/lang/String;",
                                        Value::Ref(mobj),
                                    );
                                }
                            }
                        }
                        // Its own cause: the sentinel for "not set yet".
                        self.set_cause(obj, &layout, obj);
                        Value::Ref(obj)
                    }
                    Err(_) => Value::Ref(JRef::NULL),
                }
            }
            Err(_) => Value::Ref(JRef::NULL),
        }
    }

    /// Attach the unwound frames to a thrown object that nobody caught. The buffer is emptied in
    /// any case, so that no frames leak into the next call's trace.
    fn finalize_uncaught(&mut self, e: VmError) -> VmError {
        let trace = core::mem::take(&mut self.unwind_trace);
        match e {
            VmError::Thrown(mut t) => {
                t.trace = trace;
                VmError::Thrown(t)
            }
            other => other,
        }
    }

    /// Run one instruction. `pc` is its offset and `next_pc` the offset after it.
    fn step(
        &mut self,
        frame: &mut Frame,
        ins: &Ins,
        pc: usize,
        next_pc: usize,
    ) -> Result<StepResult, VmError> {
        match ins {
            Ins::Nop => {}
            Ins::AconstNull => frame.push(Value::Ref(JRef::NULL))?,

            Ins::Iconst(i) => frame.push(Value::Int(*i))?,
            Ins::Lconst(l) => frame.push(Value::Long(*l))?,
            Ins::Fconst(f) => frame.push(Value::Float(*f))?,
            Ins::Dconst(d) => frame.push(Value::Double(*d))?,
            Ins::Bipush(i) => frame.push(Value::Int(*i))?,
            Ins::Sipush(i) => frame.push(Value::Int(*i))?,
            Ins::Ldc(idx) | Ins::LdcW(idx) => {
                let owner = Arc::clone(&frame.owner);
                let pool = owner.cf.constant_pool();
                let v = match pool.slot(*idx) {
                    Some(Constant::Integer(i)) => Value::Int(*i),
                    Some(Constant::Float(f)) => Value::Float(*f),
                    _ => Value::Ref(self.ldc_object(&owner, *idx)?),
                };
                frame.push(v)?;
            }
            Ins::Ldc2W(idx) => {
                let v = match frame.owner.cf.constant_pool().slot(*idx) {
                    Some(Constant::Long(l)) => Value::Long(*l),
                    Some(Constant::Double(d)) => Value::Double(*d),
                    _ => {
                        return Err(VmError::Java(JavaFault::VerifyError {
                            reason: format!("ldc2_w index {idx} is not long/double"),
                        }))
                    }
                };
                frame.push(v)?;
            }

            Ins::LoadLocal(idx) => {
                let v = frame.local(*idx)?.clone();
                frame.push(v)?;
            }
            Ins::StoreLocal(idx) => {
                let v = frame.pop()?;
                frame.set_local(*idx, v)?;
            }
            Ins::Iinc { idx, inc } => {
                let cur = match frame.local(*idx)?.clone() {
                    Value::Int(i) => i,
                    other => {
                        return Err(Trap::StackTypeMismatch {
                            pc,
                            expected: "int",
                            got: other.kind_name(),
                        }
                        .into())
                    }
                };
                frame.set_local(*idx, Value::Int(cur.wrapping_add(*inc)))?;
            }

            Ins::Pop => {
                frame.pop()?;
            }
            Ins::Pop2 => {
                let top = frame.pop()?;
                if !top.is_category2() {
                    frame.pop()?;
                }
            }
            Ins::Dup => {
                let v = frame.pop()?;
                frame.push(v.clone())?;
                frame.push(v)?;
            }
            Ins::DupX1 => {
                let v1 = frame.pop()?;
                let v2 = frame.pop()?;
                frame.push(v1.clone())?;
                frame.push(v2.clone())?;
                frame.push(v1)?;
            }
            Ins::DupX2 => {
                // JVMS 6.5: value1 is category 1 and the category of value2 selects the form.
                let v1 = frame.pop()?;
                if v1.is_category2() {
                    // No JVMS form allows a category 2 value1. `verify` does not track types, so
                    // hostile code can get here; handle it like form 2.
                    let v2 = frame.pop()?;
                    frame.push(v1.clone())?;
                    frame.push(v2)?;
                    frame.push(v1)?;
                } else {
                    let v2 = frame.pop()?;
                    if v2.is_category2() {
                        // Form 2: [..., v2, v1] to [..., v1, v2, v1]
                        frame.push(v1.clone())?;
                        frame.push(v2.clone())?;
                        frame.push(v1)?;
                    } else {
                        // Form 1: [..., v3, v2, v1] to [..., v1, v3, v2, v1]
                        let v3 = frame.pop()?;
                        frame.push(v1.clone())?;
                        frame.push(v3)?;
                        frame.push(v2)?;
                        frame.push(v1)?;
                    }
                }
            }
            Ins::Dup2 => {
                let v = frame.pop()?;
                if v.is_category2() {
                    frame.push(v.clone())?;
                    frame.push(v)?;
                } else {
                    let v2 = frame.pop()?;
                    frame.push(v2.clone())?;
                    frame.push(v.clone())?;
                    frame.push(v2)?;
                    frame.push(v)?;
                }
            }
            Ins::Dup2X1 => {
                // JVMS 6.5: the category of value1 selects the form.
                let v1 = frame.pop()?;
                if v1.is_category2() {
                    // Form 2: [..., v2, v1] to [..., v1, v2, v1]
                    let v2 = frame.pop()?;
                    frame.push(v1.clone())?;
                    frame.push(v2)?;
                    frame.push(v1)?;
                } else {
                    // Form 1: [..., v3, v2, v1] to [..., v2, v1, v3, v2, v1]. Hostile code can have
                    // a category 2 value below v1, which counts as one entry.
                    let v2 = frame.pop()?;
                    let v3 = frame.pop()?;
                    frame.push(v2.clone())?;
                    frame.push(v1.clone())?;
                    frame.push(v3)?;
                    frame.push(v2)?;
                    frame.push(v1)?;
                }
            }
            Ins::Dup2X2 => {
                // JVMS 6.5: the categories of the values select one of four forms.
                let v1 = frame.pop()?;
                if v1.is_category2() {
                    let v2 = frame.pop()?;
                    if v2.is_category2() {
                        // Form 4: [..., v2, v1] to [..., v1, v2, v1]
                        frame.push(v1.clone())?;
                        frame.push(v2.clone())?;
                        frame.push(v1)?;
                    } else {
                        // Form 2: [..., v3, v2, v1] to [..., v1, v3, v2, v1]
                        let v3 = frame.pop()?;
                        frame.push(v1.clone())?;
                        frame.push(v3)?;
                        frame.push(v2)?;
                        frame.push(v1)?;
                    }
                } else {
                    let v2 = frame.pop()?;
                    if v2.is_category2() {
                        // No JVMS form has a category 2 value2 below a category 1 value1. Only
                        // hostile code gets here; any total behaviour will do.
                        let v3 = frame.pop()?;
                        frame.push(v3)?;
                        frame.push(v2)?;
                    } else {
                        let v3 = frame.pop()?;
                        if v3.is_category2() {
                            // Form 3: [..., v3, v2, v1] to [..., v2, v1, v3, v2, v1]
                            frame.push(v2.clone())?;
                            frame.push(v1.clone())?;
                            frame.push(v3.clone())?;
                            frame.push(v2)?;
                            frame.push(v1)?;
                        } else {
                            // Form 1: [..., v4, v3, v2, v1] to [..., v2, v1, v4, v3, v2, v1]
                            let v4 = frame.pop()?;
                            frame.push(v2.clone())?;
                            frame.push(v1.clone())?;
                            frame.push(v4)?;
                            frame.push(v3)?;
                            frame.push(v2)?;
                            frame.push(v1)?;
                        }
                    }
                }
            }
            Ins::Swap => {
                let v1 = frame.pop()?;
                let v2 = frame.pop()?;
                frame.push(v1)?;
                frame.push(v2)?;
            }

            Ins::IAdd => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                frame.push(Value::Int(a.wrapping_add(b)))?;
            }
            Ins::ISub => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                frame.push(Value::Int(a.wrapping_sub(b)))?;
            }
            Ins::IMul => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                frame.push(Value::Int(a.wrapping_mul(b)))?;
            }
            Ins::IDiv => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                if b == 0 {
                    return Err(JavaFault::ArithmeticByZero.into());
                }
                // MIN / -1 wraps to MIN.
                frame.push(Value::Int(if b == -1 {
                    a.wrapping_div(b)
                } else {
                    a / b
                }))?;
            }
            Ins::IRem => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                if b == 0 {
                    return Err(JavaFault::ArithmeticByZero.into());
                }
                // MIN % -1 is 0, but Rust's `%` would overflow.
                frame.push(Value::Int(if b == -1 {
                    0
                } else {
                    a % b
                }))?;
            }
            Ins::LAdd => {
                let b = frame.pop_long()?;
                let a = frame.pop_long()?;
                frame.push(Value::Long(a.wrapping_add(b)))?;
            }
            Ins::LSub => {
                let b = frame.pop_long()?;
                let a = frame.pop_long()?;
                frame.push(Value::Long(a.wrapping_sub(b)))?;
            }
            Ins::LMul => {
                let b = frame.pop_long()?;
                let a = frame.pop_long()?;
                frame.push(Value::Long(a.wrapping_mul(b)))?;
            }
            Ins::LDiv => {
                let b = frame.pop_long()?;
                let a = frame.pop_long()?;
                if b == 0 {
                    return Err(JavaFault::ArithmeticByZero.into());
                }
                frame.push(Value::Long(if b == -1 {
                    a.wrapping_div(b)
                } else {
                    a / b
                }))?;
            }
            Ins::LRem => {
                let b = frame.pop_long()?;
                let a = frame.pop_long()?;
                if b == 0 {
                    return Err(JavaFault::ArithmeticByZero.into());
                }
                frame.push(Value::Long(if b == -1 { 0 } else { a % b }))?;
            }
            Ins::FAdd => {
                let b = frame.pop_float()?;
                let a = frame.pop_float()?;
                frame.push(Value::Float(a + b))?;
            }
            Ins::FSub => {
                let b = frame.pop_float()?;
                let a = frame.pop_float()?;
                frame.push(Value::Float(a - b))?;
            }
            Ins::FMul => {
                let b = frame.pop_float()?;
                let a = frame.pop_float()?;
                frame.push(Value::Float(a * b))?;
            }
            Ins::FDiv => {
                let b = frame.pop_float()?;
                let a = frame.pop_float()?;
                frame.push(Value::Float(a / b))?;
            }
            Ins::FRem => {
                let b = frame.pop_float()?;
                let a = frame.pop_float()?;
                frame.push(Value::Float(a % b))?;
            }
            Ins::DAdd => {
                let b = frame.pop_double()?;
                let a = frame.pop_double()?;
                frame.push(Value::Double(a + b))?;
            }
            Ins::DSub => {
                let b = frame.pop_double()?;
                let a = frame.pop_double()?;
                frame.push(Value::Double(a - b))?;
            }
            Ins::DMul => {
                let b = frame.pop_double()?;
                let a = frame.pop_double()?;
                frame.push(Value::Double(a * b))?;
            }
            Ins::DDiv => {
                let b = frame.pop_double()?;
                let a = frame.pop_double()?;
                frame.push(Value::Double(a / b))?;
            }
            Ins::DRem => {
                // Java's `%` on floating point is fmod, as is Rust's. x % 0 is NaN.
                let b = frame.pop_double()?;
                let a = frame.pop_double()?;
                frame.push(Value::Double(a % b))?;
            }
            Ins::INeg => {
                let a = frame.pop_int()?;
                frame.push(Value::Int(a.wrapping_neg()))?;
            }
            Ins::LNeg => {
                let a = frame.pop_long()?;
                frame.push(Value::Long(a.wrapping_neg()))?;
            }
            Ins::FNeg => {
                // Flips the sign of zero and NaN too, unlike 0 - x.
                let a = frame.pop_float()?;
                frame.push(Value::Float(f32::from_bits(a.to_bits() ^ 0x8000_0000)))?;
            }
            Ins::DNeg => {
                let a = frame.pop_double()?;
                frame.push(Value::Double(f64::from_bits(a.to_bits() ^ (1u64 << 63))))?;
            }
            Ins::IShl => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                frame.push(Value::Int(a << (b & 31)))?;
            }
            Ins::IShr => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                frame.push(Value::Int(a >> (b & 31)))?;
            }
            Ins::IUShr => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                frame.push(Value::Int(((a as u32) >> (b & 31)) as i32))?;
            }
            Ins::LShl => {
                let b = frame.pop_int()?;
                let a = frame.pop_long()?;
                frame.push(Value::Long(a << (b & 63)))?;
            }
            Ins::LShr => {
                let b = frame.pop_int()?;
                let a = frame.pop_long()?;
                frame.push(Value::Long(a >> (b & 63)))?;
            }
            Ins::LUShr => {
                let b = frame.pop_int()?;
                let a = frame.pop_long()?;
                frame.push(Value::Long(((a as u64) >> (b & 63)) as i64))?;
            }
            Ins::IAnd => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                frame.push(Value::Int(a & b))?;
            }
            Ins::IOr => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                frame.push(Value::Int(a | b))?;
            }
            Ins::IXor => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                frame.push(Value::Int(a ^ b))?;
            }
            Ins::LAnd => {
                let b = frame.pop_long()?;
                let a = frame.pop_long()?;
                frame.push(Value::Long(a & b))?;
            }
            Ins::LOr => {
                let b = frame.pop_long()?;
                let a = frame.pop_long()?;
                frame.push(Value::Long(a | b))?;
            }
            Ins::LXor => {
                let b = frame.pop_long()?;
                let a = frame.pop_long()?;
                frame.push(Value::Long(a ^ b))?;
            }

            // Rust's `as` matches the JVMS conversions: integer to float rounds to nearest even,
            // float to integer truncates, saturates and turns NaN into 0.
            Ins::I2L => {
                let a = frame.pop_int()?;
                frame.push(Value::Long(i64::from(a)))?;
            }
            Ins::L2I => {
                let a = frame.pop_long()?;
                frame.push(Value::Int(a as i32))?;
            }
            Ins::I2F => {
                let a = frame.pop_int()?;
                frame.push(Value::Float(a as f32))?;
            }
            Ins::L2F => {
                let a = frame.pop_long()?;
                frame.push(Value::Float(a as f32))?;
            }
            Ins::I2D => {
                let a = frame.pop_int()?;
                frame.push(Value::Double(f64::from(a)))?;
            }
            Ins::L2D => {
                let a = frame.pop_long()?;
                frame.push(Value::Double(a as f64))?;
            }
            Ins::F2I => {
                let a = frame.pop_float()?;
                frame.push(Value::Int(a as i32))?;
            }
            Ins::F2L => {
                let a = frame.pop_float()?;
                frame.push(Value::Long(a as i64))?;
            }
            Ins::F2D => {
                let a = frame.pop_float()?;
                frame.push(Value::Double(f64::from(a)))?;
            }
            Ins::D2I => {
                let a = frame.pop_double()?;
                frame.push(Value::Int(a as i32))?;
            }
            Ins::D2L => {
                let a = frame.pop_double()?;
                frame.push(Value::Long(a as i64))?;
            }
            Ins::D2F => {
                let a = frame.pop_double()?;
                frame.push(Value::Float(a as f32))?;
            }
            Ins::I2B => {
                let a = frame.pop_int()?;
                frame.push(Value::Int(a as i8 as i32))?;
            }
            Ins::I2C => {
                let a = frame.pop_int()?;
                frame.push(Value::Int((a as u16) as i32))?;
            }
            Ins::I2S => {
                let a = frame.pop_int()?;
                frame.push(Value::Int(a as i16 as i32))?;
            }
            Ins::LCmp => {
                let b = frame.pop_long()?;
                let a = frame.pop_long()?;
                frame.push(Value::Int(a.cmp(&b) as i32))?;
            }
            Ins::FCmpL | Ins::FCmpG | Ins::DCmpL | Ins::DCmpG => {
                let nan_result = matches!(ins, Ins::FCmpG | Ins::DCmpG);
                let cmp = match *ins {
                    Ins::FCmpL | Ins::FCmpG => {
                        let b = frame.pop_float()?;
                        let a = frame.pop_float()?;
                        a.partial_cmp(&b)
                    }
                    _ => {
                        let b = frame.pop_double()?;
                        let a = frame.pop_double()?;
                        a.partial_cmp(&b)
                    }
                };
                let r = match cmp {
                    Some(o) => o as i32,
                    // JVMS 6.5: NaN gives 1 for fcmpg and dcmpg, -1 for fcmpl and dcmpl.
                    None => {
                        if nan_result {
                            1
                        } else {
                            -1
                        }
                    }
                };
                frame.push(Value::Int(r))?;
            }

            Ins::If { cond, target } => {
                let a = frame.pop_int()?;
                if cond_holds(*cond, a, 0) {
                    frame.pc = branch_target(pc, *target, &frame.code)?;
                }
            }
            Ins::IfICmp { cond, target } => {
                let b = frame.pop_int()?;
                let a = frame.pop_int()?;
                if cond_holds(*cond, a, b) {
                    frame.pc = branch_target(pc, *target, &frame.code)?;
                }
            }
            Ins::IfAcmp { ne, target } => {
                let b = frame.pop()?;
                let a = frame.pop()?;
                let equal = refs_equal(&a, &b)?;
                if equal != *ne {
                    frame.pc = branch_target(pc, *target, &frame.code)?;
                }
            }
            Ins::IfNull { non, target } => {
                let v = frame.pop()?;
                let is_null = matches!(v, Value::Ref(r) if r.is_null());
                if is_null != *non {
                    frame.pc = branch_target(pc, *target, &frame.code)?;
                }
            }
            Ins::Goto(target) => {
                frame.pc = branch_target(pc, *target, &frame.code)?;
            }
            Ins::GotoW(target) => {
                frame.pc = branch_target(pc, *target, &frame.code)?;
            }
            Ins::Jsr(target) | Ins::JsrW(target) => {
                let addr = u16::try_from(next_pc)
                    .map_err(|_| Trap::PcOutOfBounds { pc: next_pc })?;
                frame.push(Value::ReturnAddr(addr))?;
                frame.pc = branch_target(pc, *target, &frame.code)?;
            }
            Ins::Ret(idx) => {
                let addr = match frame.local(*idx)?.clone() {
                    Value::ReturnAddr(a) => a,
                    other => {
                        return Err(Trap::StackTypeMismatch {
                            pc,
                            expected: "jsr return address",
                            got: other.kind_name(),
                        }
                        .into())
                    }
                };
                let target = usize::from(addr);
                if target >= frame.code.len() {
                    return Err(Trap::PcOutOfBounds { pc: target }.into());
                }
                frame.pc = target;
            }
            Ins::TableSwitch {
                default,
                low,
                targets,
            } => {
                let (default, low, targets) = (*default, *low, &**targets);
                let key = frame.pop_int()?;
                let rel = if (low..=low.wrapping_add(targets.len() as i32 - 1)).contains(&key)
                {
                    targets[(key - low) as usize]
                } else {
                    default
                };
                frame.pc = branch_target(pc, rel, &frame.code)?;
            }
            Ins::LookupSwitch { default, pairs } => {
                let key = frame.pop_int()?;
                // A linear scan also copes with unsorted keys, which the JVMS forbids.
                let rel = pairs
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, t)| *t)
                    .unwrap_or(*default);
                frame.pc = branch_target(pc, rel, &frame.code)?;
            }

            Ins::Return(kind) => {
                let kind = *kind;
                let expected = ret_kind_for(frame.method.parsed.ret());
                if kind != expected {
                    return Err(Trap::StackTypeMismatch {
                        pc,
                        expected: "return matching the method descriptor",
                        got: kind_name(kind),
                    }
                    .into());
                }
                return Ok(StepResult::Done(match kind {
                    RetKind::Void => None,
                    RetKind::Int => Some(Value::Int(frame.pop_int()?)),
                    RetKind::Long => Some(Value::Long(frame.pop_long()?)),
                    RetKind::Float => Some(Value::Float(frame.pop_float()?)),
                    RetKind::Double => Some(Value::Double(frame.pop_double()?)),
                    RetKind::Ref => Some(frame.pop()?),
                }));
            }

            Ins::GetStatic(idx) => {
                let (cls, name, desc) = cp_field_ref(frame.owner.cf.constant_pool(), *idx)?;
                let (owner, field) = self.resolve_static_field(&frame.owner, &cls, &name, &desc)?;
                let v = owner.statics.get(usize::from(field.slot));
                frame.push(v.ok_or(Trap::LocalIndexOutOfBounds { index: field.slot })?)?;
            }
            Ins::PutStatic(idx) => {
                let (cls, name, desc) = cp_field_ref(frame.owner.cf.constant_pool(), *idx)?;
                let (owner, field) = self.resolve_static_field(&frame.owner, &cls, &name, &desc)?;
                let v = frame.pop()?;
                if !owner.statics.set(usize::from(field.slot), &v) {
                    return Err(Trap::StackTypeMismatch {
                        pc,
                        expected: "value matching the field descriptor",
                        got: v.kind_name(),
                    }
                    .into());
                }
            }
            Ins::GetField(idx) => {
                let (cls, name, desc) = cp_field_ref(frame.owner.cf.constant_pool(), *idx)?;
                let declared = self.find_field_owner(frame.owner.scope, &cls, &name, &desc)?;
                let obj = object_operand(frame.pop()?, pc)?;
                let offset = self.runtime_field_offset(obj, &declared, &name, &desc)?;
                frame.push(self.field_get(obj, offset, &desc)?)?;
            }
            Ins::PutField(idx) => {
                let (cls, name, desc) = cp_field_ref(frame.owner.cf.constant_pool(), *idx)?;
                let declared = self.find_field_owner(frame.owner.scope, &cls, &name, &desc)?;
                let value = frame.pop()?;
                let receiver = frame.pop()?;
                let kind_ok = matches!(
                    (&desc[..1], &value),
                    ("L" | "[", Value::Ref(_))
                        | ("J", Value::Long(_))
                        | ("D", Value::Double(_))
                        | ("F", Value::Float(_))
                        | ("I" | "Z" | "C" | "B" | "S", Value::Int(_))
                );
                if !kind_ok {
                    return Err(Trap::StackTypeMismatch {
                        pc,
                        expected: "reference/primitive value matching the field descriptor",
                        got: value.kind_name(),
                    }
                    .into());
                }
                let obj = object_operand(receiver, pc)?;
                let offset = self.runtime_field_offset(obj, &declared, &name, &desc)?;
                self.field_set(obj, offset, &desc, value)?;
            }
            Ins::Invoke(..) => unreachable!("the dispatch loop runs calls"),
            Ins::InvokeDynamic(_) => {
                // `verify` rejects these at load.
                return Err(JavaFault::Unsupported {
                    what: "invokedynamic",
                }
                .into());
            }

            Ins::New(idx) => {
                let name = class_descriptor(frame.owner.cf.constant_pool(), *idx)?;
                let entry = self.instantiable_class(frame.owner.scope, &name)?;
                let obj = self.new_object(&entry, &name)?;
                frame.push(Value::Ref(obj))?;
            }
            Ins::MonitorEnter => {
                let obj = object_operand(frame.pop()?, pc)?;
                self.enter_monitor(obj, &[]);
            }
            Ins::MonitorExit => {
                let obj = object_operand(frame.pop()?, pc)?;
                self.monitor_exit(obj)?;
            }
            Ins::AThrow => {
                // Whether the object is a `Throwable` is not checked; a real JVM's verifier does
                // that at load.
                let v = frame.pop()?;
                match v {
                    Value::Ref(r) if r.is_null() => {
                        return Err(JavaFault::NullPointerException.into())
                    }
                    Value::Ref(obj) => {
                        let class_name = self.runtime_type_name(obj)?;
                        return Err(VmError::Thrown(Thrown {
                            class_name,
                            obj: Some(obj),
                            trace: Vec::new(),
                        }));
                    }
                    other => {
                        return Err(Trap::StackTypeMismatch {
                            pc,
                            expected: "reference (Throwable)",
                            got: other.kind_name(),
                        }
                        .into());
                    }
                }
            }

            Ins::ArrayLoad(kind) => {
                let idx = frame.pop_int()?;
                let arr = frame.pop()?;
                let v = array_load(self, &arr, *kind, idx, pc)?;
                frame.push(v)?;
            }
            Ins::ArrayStore(kind) => {
                let kind = *kind;
                let v = frame.pop()?;
                let idx = frame.pop_int()?;
                let arr = frame.pop()?;
                if kind == ArrayKind::Ref {
                    self.array_store_ref(&arr, idx, &v)?;
                } else {
                    array_store(self, &arr, kind, idx, &v)?;
                }
            }
            Ins::NewArray(atype) => {
                let count = frame.pop_int()?;
                let elem = PrimType::from_atype(*atype).ok_or(Trap::InvalidOpcode {
                    pc,
                    opcode: *atype,
                })?;
                let arr_name = format!("[{}", elem.letter());
                let class_id = self.class_id(&arr_name);
                let obj = objmodel::alloc_prim_array(&mut self.mem, class_id, count)
                    .map_err(objects::heap_fault)?;
                frame.push(Value::Ref(obj))?;
            }
            Ins::ANewArray(idx) => {
                let count = frame.pop_int()?;
                let (class, elem) = self.ref_array_classes(&frame.owner, *idx)?;
                let obj = objmodel::alloc_ref_array(&mut self.mem, class, elem, count)
                    .map_err(objects::heap_fault)?;
                frame.push(Value::Ref(obj))?;
            }
            Ins::MultiANewArray { index, dims } => {
                let mut counts = Vec::with_capacity(usize::from(*dims));
                for _ in 0..*dims {
                    counts.push(frame.pop_int()?);
                }
                counts.reverse();
                let obj = self.new_multi_array_of(&frame.owner, *index, &counts)?;
                frame.push(Value::Ref(obj))?;
            }
            Ins::ArrayLength => {
                let arr = frame.pop()?;
                let len = match &arr {
                    Value::Ref(r) if !r.is_null() => {
                        if !self.is_arr_obj(*r) {
                            return Err(Trap::StackTypeMismatch {
                                pc,
                                expected: "array reference",
                                got: "instance",
                            }
                            .into());
                        }
                        self.arr_len_of(*r)? as usize
                    }
                    Value::Ref(_) => return Err(JavaFault::NullPointerException.into()),
                    other => {
                        return Err(Trap::StackTypeMismatch {
                            pc,
                            expected: "array reference",
                            got: other.kind_name(),
                        }
                        .into())
                    }
                };
                frame.push(Value::Int(len as i32))?;
            }

            Ins::CheckCast(idx) => {
                let v = frame.pop()?;
                let target = class_descriptor(frame.owner.cf.constant_pool(), *idx)?;
                if matches!(v, Value::Ref(r) if r.is_null()) {
                    frame.push(v)?;
                } else if !self.assignable(&v, &target, frame.owner.scope)? {
                    let from = match &v {
                        Value::Ref(r) => self.runtime_type_name(*r).unwrap_or_else(|_| "reference".into()),
                        other => other.kind_name().to_string(),
                    };
                    return Err(JavaFault::ClassCastException {
                        from: Some(from),
                        to: target,
                    }
                    .into());
                } else {
                    frame.push(v)?;
                }
            }
            Ins::InstanceOf(idx) => {
                let v = frame.pop()?;
                let target = class_descriptor(frame.owner.cf.constant_pool(), *idx)?;
                let ok = match &v {
                    Value::Ref(r) if r.is_null() => false,
                    other => self.assignable(other, &target, frame.owner.scope)?,
                };
                frame.push(Value::Int(i32::from(ok)))?;
            }
        }
        Ok(StepResult::Continue)
    }

    /// Pop the operands of the call at `pc` and resolve its target. Natives run here; bytecode
    /// callees go back to the dispatch loop.
    fn exec_invoke(&mut self, frame: &mut Frame, kind: InvokeKind, idx: u16, pc: usize) -> Result<LoopCtl, VmError> {
        let owner = Arc::clone(&frame.owner);
        let n_params = call_param_count(owner.cf.constant_pool(), idx)?;
        let mut args = Vec::with_capacity(n_params + 1);
        for _ in 0..n_params {
            args.push(pop_invoke_arg(frame, pc)?);
        }
        if kind == InvokeKind::Static {
            args.reverse();
            let site = self.resolve_call_site(&owner, kind, idx)?;
            return self.invoke_finish(frame, pc, site.owner, site.method, args);
        }
        let receiver = pop_invoke_arg(frame, pc)?;
        if !matches!(receiver, Value::Ref(_)) {
            object_operand(receiver.clone(), pc)?;
        }
        args.push(receiver.clone());
        args.reverse();
        let site = self.resolve_call_site(&owner, kind, idx)?;
        let recv = object_operand(receiver, pc)?;
        let (owner, method) = self.select_target(&owner, recv, kind, &site)?;
        self.invoke_finish(frame, pc, owner, method, args)
    }

    fn invoke_finish(
        &mut self,
        frame: &mut Frame,
        pc: usize,
        owner: Arc<ClassEntry>,
        method: Arc<MethodData>,
        args: Vec<Value>,
    ) -> Result<LoopCtl, VmError> {
        if method.is(AccessFlags::ABSTRACT) {
            return Err(JavaFault::AbstractMethodError {
                method: format!("{}.{}{}", owner.name, method.name, method.descriptor),
            }
            .into());
        }
        if method.is_native {
            let _sync = self.enter_method_monitor(&owner, &method, &args)?;
            let scope = match args.first() {
                Some(Value::Ref(r)) if !method.is(AccessFlags::STATIC) && !r.is_null() => self.receiver_scope(*r),
                _ => frame.owner.scope,
            };
            let result = self.call_native(&owner, &method, &args, scope)?;
            if let Some(v) = result.filter(|_| !matches!(method.parsed.ret(), Type::Void)) {
                frame.push(v)?;
            }
            return Ok(LoopCtl::Continue);
        }
        if self.is_fast(&owner, &method) {
            return Ok(LoopCtl::CallFast(owner, method, args));
        }
        if self.depth >= self.max_depth {
            return Err(JavaFault::StackOverflowError.into());
        }
        let sync = self.enter_method_monitor(&owner, &method, &args)?;
        let mut child = self.build_frame(&owner, &method, &args)?;
        child.raise_pc = pc;
        child.sync = sync;
        Ok(LoopCtl::PushChild(child))
    }

    /// `aastore`: check for null, the bounds and the array's element class.
    fn array_store_ref(
        &mut self,
        arr: &Value,
        idx: i32,
        v: &Value,
    ) -> Result<(), VmError> {
        let obj = match arr {
            Value::Ref(r) if !r.is_null() => *r,
            Value::Ref(_) => return Err(JavaFault::NullPointerException.into()),
            other => {
                return Err(Trap::StackTypeMismatch {
                    pc: usize::MAX,
                    expected: "array reference",
                    got: other.kind_name(),
                }
                .into())
            }
        };
        if !self.is_ref_arr_obj(obj) {
            return Err(JavaFault::ArrayStoreException.into());
        }
        let len = self.arr_len_of(obj)?;
        let i = usize::try_from(idx).unwrap_or(usize::MAX);
        if i >= len as usize {
            return Err(JavaFault::ArrayIndexOutOfBounds {
                index: idx,
                length: len as i32,
            }
            .into());
        }
        if let Value::Ref(r) = v {
            if !r.is_null() && !self.array_accepts(obj, v)? {
                return Err(JavaFault::ArrayStoreException.into());
            }
        }
        match v {
            Value::Ref(r) => self.set_ref_slot(obj, i as u32, *r)?,
            _ => return Err(JavaFault::ArrayStoreException.into()),
        }
        Ok(())
    }


}

fn call_param_count(pool: &ConstantPool, idx: u16) -> Result<usize, VmError> {
    let (_, _, desc) = linkage::cp_method_ref(pool, idx)?;
    Ok(match MethodDescriptor::parse(&desc) {
        Ok(bdj_classfile::descriptor::MemberDescriptor::Method(m)) => m.params().len(),
        _ => 0,
    })
}

fn branch_target(pc: usize, rel: i32, code: &[u8]) -> Result<usize, Trap> {
    let target = i64::from(pc as i32) + i64::from(rel);
    if target < 0 || target >= code.len() as i64 {
        return Err(Trap::PcOutOfBounds { pc: target as usize });
    }
    Ok(target as usize)
}

fn cond_holds(cond: Cond, a: i32, b: i32) -> bool {
    match cond {
        Cond::Eq => a == b,
        Cond::Ne => a != b,
        Cond::Lt => a < b,
        Cond::Ge => a >= b,
        Cond::Gt => a > b,
        Cond::Le => a <= b,
    }
}

/// There is one handle per object, so comparing handles compares objects.
fn refs_equal(a: &Value, b: &Value) -> Result<bool, Trap> {
    match (a, b) {
        (Value::Ref(x), Value::Ref(y)) => Ok(x == y),
        _ => Err(Trap::StackTypeMismatch {
            pc: usize::MAX,
            expected: "reference",
            got: a.kind_name(),
        }),
    }
}

fn ret_kind_for(ty: &Type) -> RetKind {
    match ty {
        Type::Void => RetKind::Void,
        Type::Long => RetKind::Long,
        Type::Float => RetKind::Float,
        Type::Double => RetKind::Double,
        Type::Object { .. } | Type::Array { .. } => RetKind::Ref,
        _ => RetKind::Int,
    }
}

fn kind_name(k: RetKind) -> &'static str {
    match k {
        RetKind::Void => "void",
        RetKind::Int => "int",
        RetKind::Long => "long",
        RetKind::Float => "float",
        RetKind::Double => "double",
        RetKind::Ref => "reference",
    }
}

/// Load an array element after checking for null, the kind and the bounds.
fn array_load(m: &Machine, arr: &Value, kind: ArrayKind, idx: i32, pc: usize) -> Result<Value, VmError> {
    let obj = match arr {
        Value::Ref(r) if !r.is_null() => *r,
        Value::Ref(_) => return Err(JavaFault::NullPointerException.into()),
        other => {
            return Err(Trap::StackTypeMismatch {
                pc,
                expected: "array reference",
                got: other.kind_name(),
            }
            .into())
        }
    };
    if !m.is_arr_obj(obj) {
        return Err(JavaFault::ArrayStoreException.into());
    }
    let name = m.runtime_type_name(obj)?;
    let elem = PrimType::from_letter(name.as_bytes()[1]);
    match (elem, kind) {
        (None, ArrayKind::Ref) => {
            let len = m.arr_len_of(obj)?;
            let i = usize::try_from(idx).unwrap_or(usize::MAX);
            if i >= len as usize {
                return Err(JavaFault::ArrayIndexOutOfBounds {
                    index: idx,
                    length: len as i32,
                }
                .into());
            }
            Ok(Value::Ref(m.ref_slot(obj, i as u32)?))
        }
        (Some(a), k) => {
            let want = match k {
                ArrayKind::Byte => PrimType::Byte,
                ArrayKind::Char => PrimType::Char,
                ArrayKind::Short => PrimType::Short,
                ArrayKind::Int => PrimType::Int,
                ArrayKind::Long => PrimType::Long,
                ArrayKind::Float => PrimType::Float,
                ArrayKind::Double => PrimType::Double,
                ArrayKind::Ref => return Err(JavaFault::ArrayStoreException.into()),
            };
            // boolean arrays use the byte opcodes.
            if a != want && !(want == PrimType::Byte && a == PrimType::Boolean) {
                return Err(JavaFault::ArrayStoreException.into());
            }
            let raw = m.prim_word(obj, idx)?;
            Ok(a.load_raw(raw))
        }
        (None, _) => Err(JavaFault::ArrayStoreException.into()),
    }
}

/// Store into a primitive array. Reference arrays go through `array_store_ref`, which checks the
/// element class.
fn array_store(m: &mut Machine, arr: &Value, kind: ArrayKind, idx: i32, v: &Value) -> Result<(), VmError> {
    let obj = match arr {
        Value::Ref(r) if !r.is_null() => *r,
        Value::Ref(_) => return Err(JavaFault::NullPointerException.into()),
        _ => {
            return Err(Trap::StackTypeMismatch {
                pc: usize::MAX,
                expected: "array reference",
                got: arr.kind_name(),
            }
            .into())
        }
    };
    if !m.is_arr_obj(obj) {
        return Err(JavaFault::ArrayStoreException.into());
    }
    let name = m.runtime_type_name(obj)?;
    let elem = PrimType::from_letter(name.as_bytes()[1]);
    match (elem, kind) {
        (None, ArrayKind::Ref) => {
            Err(JavaFault::ArrayStoreException.into())
        }
        (Some(a), k) => {
            let want = match k {
                ArrayKind::Byte => PrimType::Byte,
                ArrayKind::Char => PrimType::Char,
                ArrayKind::Short => PrimType::Short,
                ArrayKind::Int => PrimType::Int,
                ArrayKind::Long => PrimType::Long,
                ArrayKind::Float => PrimType::Float,
                ArrayKind::Double => PrimType::Double,
                ArrayKind::Ref => return Err(JavaFault::ArrayStoreException.into()),
            };
            if a != want && !(want == PrimType::Byte && a == PrimType::Boolean) {
                return Err(JavaFault::ArrayStoreException.into());
            }
            let raw = a.store_raw(v)?;
            m.set_prim_word(obj, idx, raw)?;
            Ok(())
        }
        (None, _) => Err(JavaFault::ArrayStoreException.into()),
    }
}

/// Register the natives of `exec/NativeHost`, a test class. They must give the results of
/// `exec.NativeStub`, which the JDK runs to produce `expected.txt`.
pub fn register_demo_natives(machine: &mut Machine) {
    fn int_arg(args: &[Value], i: usize) -> Result<i32, JavaFault> {
        match args.get(i) {
            Some(Value::Int(v)) => Ok(*v),
            _ => Err(JavaFault::IncompatibleClassChangeError {
                what: "demo native called with a non-int argument".into(),
            }),
        }
    }
    machine.register_native(
        "exec/NativeHost",
        "addII",
        "(II)I",
        |args, _ctx| Ok(Some(Value::Int(int_arg(args, 0)?.wrapping_add(int_arg(args, 1)?)))),
    );
    machine.register_native(
        "exec/NativeHost",
        "addFF",
        "(FF)F",
        |args, _ctx| {
            let (a, b) = match (args.first(), args.get(1)) {
                (Some(Value::Float(a)), Some(Value::Float(b))) => (*a, *b),
                _ => {
                    return Err(JavaFault::IncompatibleClassChangeError {
                        what: "demo native called with a non-float argument".into(),
                    })
                }
            };
            Ok(Some(Value::Float(a + b)))
        },
    );
    machine.register_native(
        "exec/NativeHost",
        "bitsToFloat",
        "(I)I",
        |args, _ctx| {
            let bits = int_arg(args, 0)? as u32;
            Ok(Some(Value::Int(f32::from_bits(bits).to_bits() as i32)))
        },
    );
    machine.register_native(
        "exec/NativeHost",
        "roundtripLongs",
        "(JJ)J",
        |args, _ctx| {
            let long_arg = |i: usize| -> Result<i64, JavaFault> {
                match args.get(i) {
                    Some(Value::Long(v)) => Ok(*v),
                    _ => Err(JavaFault::IncompatibleClassChangeError {
                        what: "demo native called with a non-long argument".into(),
                    }),
                }
            };
            let a = long_arg(0)?;
            let b = long_arg(1)?;
            Ok(Some(Value::Long(a.wrapping_mul(b).wrapping_sub(a))))
        },
    );
}

/// Leaves `initializer` stale: it is only read while the state is `Initializing`.
fn set_init_state(entry: &Arc<ClassEntry>, state: InitState) {
    entry.init_state.lock().unwrap().state = state;
}

#[cfg(test)]
mod stw_tests {
    use super::*;
    use crate::resolve::MapClassLoader;

    fn machine() -> Machine {
        Machine::new(Box::new(MapClassLoader::new()))
    }

    fn host() -> u64 {
        tid()
    }

    /// A class with no superclass and no members.
    fn roots_class_entry() -> Arc<ClassEntry> {
        let mut b: Vec<u8> = Vec::new();
        b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]); // magic
        b.extend_from_slice(&[0x00, 0x00]); // minor 0
        b.extend_from_slice(&[0x00, 0x31]); // major 49
        b.extend_from_slice(&[0x00, 0x03]); // constant_pool_count = 3
        b.push(0x07); // #1: CONSTANT_Class
        b.extend_from_slice(&[0x00, 0x02]); //   name_index = 2
        b.push(0x01); // #2: CONSTANT_Utf8
        b.extend_from_slice(&[0x00, 0x07]); //   length 7
        b.extend_from_slice(b"t/Roots");
        b.extend_from_slice(&[0x00, 0x21]); // access_flags = ACC_PUBLIC
        b.extend_from_slice(&[0x00, 0x01]); // this_class = 1
        b.extend_from_slice(&[0x00, 0x00]); // super_class = 0
        b.extend_from_slice(&[0x00, 0x00]); // interfaces_count
        b.extend_from_slice(&[0x00, 0x00]); // fields_count
        b.extend_from_slice(&[0x00, 0x00]); // methods_count
        b.extend_from_slice(&[0x00, 0x00]); // attributes_count
        Arc::new(crate::resolve::load_and_link_bytes(&b).expect("minimal class links"))
    }

    fn frame(locals: Vec<Value>, stack: Vec<Value>) -> Frame {
        Frame {
            owner: roots_class_entry(),
            method: Arc::new(MethodData {
                name: "m".into(),
                descriptor: "()V".into(),
            parsed: match bdj_classfile::MethodDescriptor::parse("()V")
                .expect("descriptor parses")
            {
                bdj_classfile::descriptor::MemberDescriptor::Method(md) => md,
                _ => unreachable!(),
            },
                access_flags: 0x0001,
                is_native: false,
                code: None,
                translation: Default::default(),
            }),
            code: Arc::new(Vec::new()),
            major: 49,
            locals,
            stack,
            pc: 0,
            handler_entries: 0,
            raise_pc: 0,
            sync: None,
        }
    }

    #[test]
    fn publish_records_snapshot_unpublish_removes_entry() {
        let mut m = machine();
        let shared = Arc::clone(&m.shared);
        assert!(shared.lock().unwrap().published_roots.is_empty());

        m.publish_thread_roots();
        assert!(shared.lock().unwrap().published_roots.is_empty());
        assert!(!m.has_published);

        m.frames.push(frame(
            vec![Value::Ref(JRef(1)), Value::Ref(JRef::NULL), Value::Int(7)],
            vec![Value::Ref(JRef(2))],
        ));
        m.publish_thread_roots();
        {
            let s = shared.lock().unwrap();
            assert_eq!(
                s.published_roots.get(&host()),
                Some(&vec![JRef(1), JRef(2)])
            );
        }
        assert!(m.has_published);

        m.unpublish_roots();
        assert!(shared.lock().unwrap().published_roots.is_empty());
        assert!(!m.has_published);
    }

    #[test]
    fn publish_replaces_rather_than_appends() {
        let mut m = machine();
        let shared = Arc::clone(&m.shared);
        shared
            .lock()
            .unwrap()
            .published_roots
            .insert(host(), vec![JRef(0xFFFF)]);
        m.has_published = true;
        m.frames.push(frame(vec![Value::Ref(JRef(3))], Vec::new()));
        m.publish_thread_roots();
        let s = shared.lock().unwrap();
        assert_eq!(s.published_roots.get(&host()), Some(&vec![JRef(3)]));
    }

    #[test]
    fn gc_roots_scan_covers_the_published_union() {
        let m = machine();
        let sentinel = JRef(0xDEAD);
        m.shared
            .lock()
            .unwrap()
            .published_roots
            .insert(host(), vec![sentinel]);
        let roots = m.gc_roots();
        assert!(roots.contains(&sentinel), "published root in gc_roots");
    }

    #[test]
    fn stw_collect_round_trips_the_flag_single_threaded() {
        let mut m = machine();
        m.frames
            .push(frame(vec![Value::Ref(JRef(1))], Vec::new()));
        m.stw_collect();
        assert!(!m.stw.requested(), "flag released after the collect");
        assert_eq!(m.stw.parked_count(), 0);
        assert!(
            m.shared.lock().unwrap().published_roots.contains_key(&host()),
            "the initiate published (entry remains until thread exit)"
        );
    }

    #[test]
    fn safepoint_is_inert_when_the_flag_is_clear() {
        let mut m = machine();
        m.stw_safepoint(&[]);
        assert!(m.shared.lock().unwrap().published_roots.is_empty());
        assert_eq!(m.stw.parked_count(), 0);
    }

    #[test]
    fn drop_unpublishes_the_exiting_thread() {
        let mut m = machine();
        m.frames.push(frame(vec![Value::Ref(JRef(1))], Vec::new()));
        m.publish_thread_roots();
        let shared = Arc::clone(&m.shared);
        assert!(shared.lock().unwrap().published_roots.contains_key(&host()));
        drop(m);
        assert!(shared.lock().unwrap().published_roots.is_empty());
    }
}

#[cfg(test)]
mod i3a_tests {
    //! Two machines over one `Shared`, on real threads. Waits are bounded, so a hang fails the
    //! test.

    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::sync::Barrier;
    use std::time::{Duration, Instant};

    /// A class with one static `int` field `v`.
    fn class_with_static_int(name: &str) -> Vec<u8> {
        let mut b: Vec<u8> = Vec::new();
        b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]); // magic
        b.extend_from_slice(&[0x00, 0x00]); // minor 0
        b.extend_from_slice(&[0x00, 0x31]); // major 49
        b.extend_from_slice(&[0x00, 0x05]); // constant_pool_count = 5
        b.push(0x07); // #1: CONSTANT_Class
        b.extend_from_slice(&[0x00, 0x02]); //   name_index = 2
        b.push(0x01); // #2: CONSTANT_Utf8 (the class name)
        b.extend_from_slice(&(name.len() as u16).to_be_bytes());
        b.extend_from_slice(name.as_bytes());
        b.push(0x01); // #3: CONSTANT_Utf8 "v"
        b.extend_from_slice(&[0x00, 0x01, 0x76]);
        b.push(0x01); // #4: CONSTANT_Utf8 "I"
        b.extend_from_slice(&[0x00, 0x01, 0x49]);
        b.extend_from_slice(&[0x00, 0x21]); // access_flags = ACC_PUBLIC
        b.extend_from_slice(&[0x00, 0x01]); // this_class = 1
        b.extend_from_slice(&[0x00, 0x00]); // super_class = 0
        b.extend_from_slice(&[0x00, 0x00]); // interfaces_count
        b.extend_from_slice(&[0x00, 0x01]); // fields_count = 1
        b.extend_from_slice(&[0x00, 0x08]); //   ACC_STATIC
        b.extend_from_slice(&[0x00, 0x03]); //   name_index = 3 ("v")
        b.extend_from_slice(&[0x00, 0x04]); //   descriptor_index = 4 ("I")
        b.extend_from_slice(&[0x00, 0x00]); //   attributes_count
        b.extend_from_slice(&[0x00, 0x00]); // methods_count
        b.extend_from_slice(&[0x00, 0x00]); // class attributes_count
        b
    }

    fn spin_for(d: Duration) {
        let start = Instant::now();
        while start.elapsed() < d {
            std::hint::spin_loop();
        }
    }

    /// Stalls in `find_class`, so that two threads reliably race for the same class.
    struct SlowLoader {
        inner: crate::resolve::MapClassLoader,
        delay: Duration,
    }

    impl ClassLoader for SlowLoader {
        fn find_class(&self, name: &str) -> Option<Vec<u8>> {
            std::thread::sleep(self.delay);
            self.inner.find_class(name)
        }
    }

    // (round, side, entry pointer, verdict)
    type Msg = (usize, usize, usize, String);

    fn recv_watchdog(rx: &mpsc::Receiver<Msg>, what: &str) -> Msg {
        match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(m) => m,
            Err(_) => panic!("stalled: {what} (watchdog fired)"),
        }
    }

    #[test]
    fn concurrent_class_load_converges_on_one_entry() {
        const ROUNDS: usize = 200;
        let name = "t/Race".to_string();
        let bytes = class_with_static_int(&name);
        let slow = SlowLoader {
            inner: {
                let mut l = crate::resolve::MapClassLoader::new();
                l.insert(name.clone(), bytes.clone());
                l
            },
            delay: Duration::from_millis(5),
        };
        let a = Machine::new(Box::new(slow));
        let mut b = Machine::new(Box::new(crate::resolve::MapClassLoader::new()));
        b.shared = Arc::clone(&a.shared);

        let delays = [
            Duration::ZERO,
            Duration::from_micros(200),
            Duration::from_micros(500),
            Duration::from_millis(1),
            Duration::from_millis(2),
            Duration::from_millis(3),
            Duration::from_millis(4),
        ];
        let sentinel = 0x00C0_FFEEu32 as i32;
        let barrier = Arc::new(Barrier::new(2));
        let (tx, rx) = mpsc::channel();
        let workers: Vec<_> = [(a, 0usize), (b, 1usize)]
            .into_iter()
            .map(|(mut m, side)| {
                let barrier = Arc::clone(&barrier);
                let tx = tx.clone();
                let name = name.clone();
                std::thread::spawn(move || {
                    for round in 0..ROUNDS {
                        if side == 0 {
                            // Both threads miss again next round. The barrier at the end of the
                            // loop keeps the other one out meanwhile.
                            let mut s = m.shared.lock().unwrap();
                            if let Some(m) = s.classes.get_mut(&name) {
                                m.remove(&ScopeId::ROOT);
                            }
                        }
                        barrier.wait();
                        if side == 1 {
                            spin_for(delays[round % delays.len()]);
                        }
                        let entry = match m.load_class(&name) {
                            Ok(e) => e,
                            Err(e) => {
                                let _ = tx.send((
                                    round,
                                    side,
                                    0,
                                    format!("load fault: {e:?}"),
                                ));
                                return;
                            }
                        };
                        let ptr = Arc::as_ptr(&entry) as usize;
                        // The writer sets the static through its entry and the reader looks through
                        // its own, which differ if the class was linked twice.
                        barrier.wait();
                        if side == 0 {
                            entry.statics.lock().unwrap()[0] = Value::Int(sentinel);
                        }
                        barrier.wait();
                        let verdict = if side == 1 {
                            let v = &entry.statics.lock().unwrap()[0];
                            if matches!(v, Value::Int(s) if *s == sentinel) {
                                "ok".to_string()
                            } else {
                                format!("statics diverged: reader sees {v:?}")
                            }
                        } else {
                            "ok".to_string()
                        };
                        tx.send((round, side, ptr, verdict)).unwrap();
                        barrier.wait();
                    }
                })
            })
            .collect();
        drop(tx);
        let mut by_round: HashMap<usize, [Option<Msg>; 2]> = HashMap::new();
        for _ in 0..ROUNDS * 2 {
            let m = recv_watchdog(&rx, "class-load identity hammer");
            let slot = &mut by_round.entry(m.0).or_insert([None, None]);
            assert!(slot[m.1].is_none(), "duplicate report for round {}", m.0);
            slot[m.1] = Some(m.clone());
            let _ = m;
        }
        for w in workers {
            w.join().unwrap();
        }
        assert_eq!(by_round.len(), ROUNDS, "every round reported");
        for round in 0..ROUNDS {
            let r = &by_round[&round];
            let [m0, m1] = [r[0].clone(), r[1].clone()];
            let (m0, m1) = (m0.expect("side 0 reported"), m1.expect("side 1 reported"));
            assert_eq!(
                (m0.2, m1.2),
                (m0.2, m0.2),
                "round {round}: Arc::ptr_eq failed: {m0:?} vs {m1:?}"
            );
            assert_eq!(m0.3, "ok", "round {round} side 0: {}", m0.3);
            assert_eq!(m1.3, "ok", "round {round} side 1: {}", m1.3);
        }
    }
    /// Another thread must not use a class whose initializer is still running.
    #[test]
    fn concurrent_clinit_waiter_observes_initialized_statics() {
        let name = "t/Init".to_string();
        let bytes = class_with_static_int(&name);
        let mut loader = crate::resolve::MapClassLoader::new();
        loader.insert(name.clone(), bytes);
        let mut a = Machine::new(Box::new(loader));
        let mut b = Machine::new(Box::new(crate::resolve::MapClassLoader::new()));
        b.shared = Arc::clone(&a.shared);
        let entry = a.load_class(&name).expect("A loads");
        let entry_b = b.load_class(&name).expect("B loads");
        assert!(Arc::ptr_eq(&entry, &entry_b), "one table, one Arc");

        let counter = Arc::new(AtomicUsize::new(0));
        let started = Arc::new(AtomicBool::new(false));
        let sentinel = 0x0051_DEADu32 as i32;

        let counter_h = Arc::clone(&counter);
        let started_h = Arc::clone(&started);
        let entry_h = Arc::clone(&entry);
        a.add_native_clinit(&name, Arc::new(move |_ctx: &mut NativeCtx<'_>| {
            counter_h.fetch_add(1, Ordering::SeqCst);
            started_h.store(true, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(150));
            entry_h.statics.lock().unwrap()[0] = Value::Int(sentinel);
            Ok(())
        }));

        let (tx, rx) = mpsc::channel();
        let entry_a = Arc::clone(&entry);
        let tx_a = tx.clone();
        let h_a = std::thread::spawn(move || {
            let r = a.ensure_initialized(&entry_a);
            let _ = tx_a.send(match r {
                Ok(()) => "ok".to_string(),
                Err(e) => format!("initializer fault: {e:?}"),
            });
        });
        let tx_b = tx.clone();
        let h_b = std::thread::spawn(move || {
            while !started.load(Ordering::SeqCst) {
                std::hint::spin_loop();
            }
            let r = b.ensure_initialized(&entry_b);
            let report = match r {
                Ok(()) => {
                    let seen = entry_b.statics.lock().unwrap()[0].clone();
                    if matches!(seen, Value::Int(x) if x == sentinel) {
                        "ok".to_string()
                    } else {
                        format!("waiter saw an UNINITIALIZED static: {seen:?}")
                    }
                }
                Err(e) => format!("waiter fault: {e:?}"),
            };
            let _ = tx_b.send(report);
        });
        drop(tx);
        for h in [&h_a, &h_b] {
            match rx.recv_timeout(Duration::from_secs(30)) {
                Ok(m) => assert_eq!(m, "ok", "report: {m}"),
                Err(_) => panic!("clinit-wait red stalled (watchdog fired)"),
            }
            let _ = h;
        }
        h_a.join().unwrap();
        h_b.join().unwrap();
        assert_eq!(counter.load(Ordering::SeqCst), 1, "the initializer must run once");
    }
}

#[cfg(test)]
mod reload_tests {
    //! A warm call site must notice that a class it calls was replaced.

    use super::*;
    use crate::resolve::MapClassLoader;

    /// `t/RlTarget` with one static `m()I` that returns `k`.
    fn target_bytes(k: u8) -> Vec<u8> {
        let mut b: Vec<u8> = Vec::new();
        b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]); // magic
        b.extend_from_slice(&[0x00, 0x00]); // minor 0
        b.extend_from_slice(&[0x00, 0x31]); // major 49
        b.extend_from_slice(&[0x00, 0x06]); // constant_pool_count
        b.push(0x07);
        b.extend_from_slice(&[0x00, 0x02]); // #1: Class -> #2
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x0a]);
        b.extend_from_slice(b"t/RlTarget"); // #2: Utf8 name
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x01, 0x6d]); // #3: Utf8 "m"
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x03]);
        b.extend_from_slice(b"()I"); // #4: Utf8 "()I"
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x04]);
        b.extend_from_slice(b"Code"); // #5: Utf8 "Code"
        b.extend_from_slice(&[0x00, 0x01]); // access_flags public
        b.extend_from_slice(&[0x00, 0x01]); // this_class
        b.extend_from_slice(&[0x00, 0x00]); // super_class
        b.extend_from_slice(&[0x00, 0x00]); // interfaces_count
        b.extend_from_slice(&[0x00, 0x00]); // fields_count
        b.extend_from_slice(&[0x00, 0x01]); // methods_count
        b.extend_from_slice(&[0x00, 0x09]); //   public static m
        b.extend_from_slice(&[0x00, 0x03]); //     name_index "m"
        b.extend_from_slice(&[0x00, 0x04]); //     descriptor_index "()I"
        b.extend_from_slice(&[0x00, 0x01]); //     attributes_count 1
        b.extend_from_slice(&[0x00, 0x05]); //       Code
        b.extend_from_slice(&[0x00, 0x00, 0x00, 0x0f]); //       length 15
        b.extend_from_slice(&[0x00, 0x01]); //       max_stack 1
        b.extend_from_slice(&[0x00, 0x01]); //       max_locals 1
        b.extend_from_slice(&[0x00, 0x00, 0x00, 0x03]); //       code_length 3
        b.push(0x10);
        b.push(k);
        b.push(0xac); //       bipush k; ireturn
        b.extend_from_slice(&[0x00, 0x00]); //       exceptions_count 0
        b.extend_from_slice(&[0x00, 0x00]); //       Code attributes_count 0
        b.extend_from_slice(&[0x00, 0x00]); // class attributes
        b
    }

    /// `t/RlCaller` with one static `call()I` that calls `t/RlTarget.m`.
    fn caller_bytes() -> Vec<u8> {
        let mut b: Vec<u8> = Vec::new();
        b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
        b.extend_from_slice(&[0x00, 0x00]);
        b.extend_from_slice(&[0x00, 0x31]);
        b.extend_from_slice(&[0x00, 0x0c]); // constant_pool_count 12
        b.push(0x07);
        b.extend_from_slice(&[0x00, 0x02]); // #1: Class -> #2
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x0a]);
        b.extend_from_slice(b"t/RlCaller"); // #2
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x04]);
        b.extend_from_slice(b"call"); // #3: Utf8 "call"
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x03]);
        b.extend_from_slice(b"()I"); // #4: Utf8 "()I"
        b.push(0x07);
        b.extend_from_slice(&[0x00, 0x06]); // #5: Class -> #6
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x0a]);
        b.extend_from_slice(b"t/RlTarget"); // #6
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x01, 0x6d]); // #7: Utf8 "m"
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x03]);
        b.extend_from_slice(b"()I"); // #8: Utf8 "()I"
        b.push(0x0c);
        b.extend_from_slice(&[0x00, 0x07, 0x00, 0x08]); // #9: NameAndType
        b.push(0x0a);
        b.extend_from_slice(&[0x00, 0x05, 0x00, 0x09]); // #10: Methodref
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x04]);
        b.extend_from_slice(b"Code"); // #11: Utf8 "Code"
        b.extend_from_slice(&[0x00, 0x01]); // access_flags public
        b.extend_from_slice(&[0x00, 0x01]); // this_class
        b.extend_from_slice(&[0x00, 0x00]); // super_class
        b.extend_from_slice(&[0x00, 0x00]); // interfaces_count
        b.extend_from_slice(&[0x00, 0x00]); // fields_count
        b.extend_from_slice(&[0x00, 0x01]); // methods_count
        b.extend_from_slice(&[0x00, 0x09]); //   public static call
        b.extend_from_slice(&[0x00, 0x03]); //     name_index "call"
        b.extend_from_slice(&[0x00, 0x04]); //     descriptor_index "()I"
        b.extend_from_slice(&[0x00, 0x01]); //     attributes_count 1
        b.extend_from_slice(&[0x00, 0x0b]); //       Code
        b.extend_from_slice(&[0x00, 0x00, 0x00, 0x10]); //       length 16
        b.extend_from_slice(&[0x00, 0x01]); //       max_stack 1
        b.extend_from_slice(&[0x00, 0x00]); //       max_locals 0
        b.extend_from_slice(&[0x00, 0x00, 0x00, 0x04]); //       code_length 4
        b.push(0xb8);
        b.extend_from_slice(&[0x00, 0x0a]); //       invokestatic #10
        b.push(0xac); //       ireturn
        b.extend_from_slice(&[0x00, 0x00]); //       exceptions_count 0
        b.extend_from_slice(&[0x00, 0x00]); //       Code attributes_count 0
        b.extend_from_slice(&[0x00, 0x00]); // class attributes
        b
    }

    #[test]
    fn warm_call_observes_class_table_reload() {
        let mut loader = MapClassLoader::new();
        loader.insert("t/RlCaller", caller_bytes());
        loader.insert("t/RlTarget", target_bytes(1));
        let mut m = Machine::new(Box::new(loader));

        assert_eq!(
            m.invoke_static("t/RlCaller", "call", "()I", &[])
                .expect("call() executes"),
            Some(Value::Int(1))
        );
        assert_eq!(
            m.invoke_static("t/RlCaller", "call", "()I", &[])
                .expect("call() executes (warm)"),
            Some(Value::Int(1))
        );

        // Replace the class under the warm call site.
        {
            let mut s = m.shared.lock().unwrap();
            if let Some(m) = s.classes.get_mut("t/RlTarget") {
                m.remove(&ScopeId::ROOT);
            }
            let entry = Arc::new(
                crate::resolve::load_and_link_bytes(&target_bytes(9)).expect("reloaded class links"),
            );
            s.classes
                .entry("t/RlTarget".to_string())
                .or_default()
                .insert(ScopeId::ROOT, entry);
        }
        m.code_epoch.fetch_add(1, Ordering::Release);

        assert_eq!(
            m.invoke_static("t/RlCaller", "call", "()I", &[])
                .expect("call() executes (post-reload)"),
            Some(Value::Int(9))
        );
}
}

#[cfg(test)]
mod safepoint_tests {
    //! Loops reach safepoints; handlers restore the frame that faulted.

    use super::*;
    use crate::resolve::MapClassLoader;
    use std::time::{Duration, Instant};

    /// `t/RlSpin` with one static `spin(I)I`, a counting loop without calls, so that only the
    /// periodic poll can stop it.
    fn spin_bytes() -> Vec<u8> {
        let mut b: Vec<u8> = Vec::new();
        b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]); // magic
        b.extend_from_slice(&[0x00, 0x00]); // minor 0
        b.extend_from_slice(&[0x00, 0x31]); // major 49
        b.extend_from_slice(&[0x00, 0x06]); // constant_pool_count
        b.push(0x07);
        b.extend_from_slice(&[0x00, 0x02]); // #1: Class -> #2
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x08]);
        b.extend_from_slice(b"t/RlSpin"); // #2: Utf8 name
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x04]);
        b.extend_from_slice(b"spin"); // #3: Utf8 "spin"
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x04]);
        b.extend_from_slice(b"(I)I"); // #4: Utf8 "(I)I"
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x04]);
        b.extend_from_slice(b"Code"); // #5: Utf8 "Code"
        b.extend_from_slice(&[0x00, 0x01]); // access_flags public
        b.extend_from_slice(&[0x00, 0x01]); // this_class
        b.extend_from_slice(&[0x00, 0x00]); // super_class
        b.extend_from_slice(&[0x00, 0x00]); // interfaces_count
        b.extend_from_slice(&[0x00, 0x00]); // fields_count
        b.extend_from_slice(&[0x00, 0x01]); // methods_count
        b.extend_from_slice(&[0x00, 0x09]); //   public static spin
        b.extend_from_slice(&[0x00, 0x03]); //     name_index "spin"
        b.extend_from_slice(&[0x00, 0x04]); //     descriptor_index
        b.extend_from_slice(&[0x00, 0x01]); //     attributes_count 1
        b.extend_from_slice(&[0x00, 0x05]); //       Code
        // attribute length 27 = 2+2+4+15+2+2
        b.extend_from_slice(&[0x00, 0x00, 0x00, 0x1b]);
        b.extend_from_slice(&[0x00, 0x02]); //       max_stack 2
        b.extend_from_slice(&[0x00, 0x02]); //       max_locals 2
        b.extend_from_slice(&[0x00, 0x00, 0x00, 0x0f]); //       code_length 15
        b.extend_from_slice(&[
            0x03, //               iconst_0      pc0
            0x3c, //               istore_1      pc1
            0x1b, //               iload_1       pc2  (loop head)
            0x1a, //               iload_0       pc3
            0xa2, 0x00, 0x09, //   if_icmpge +9 pc4  -> pc13 (end)
            0x84, 0x01, 0x01, //   iinc 1, 1     pc7
            0xa7, 0xff, 0xf8, //   goto -8       pc10 -> pc2
            0x1b, //               iload_1       pc13
            0xac, //               ireturn       pc14
        ]);
        b.extend_from_slice(&[0x00, 0x00]); //       exceptions_count 0
        b.extend_from_slice(&[0x00, 0x00]); //       Code attributes_count 0
        b.extend_from_slice(&[0x00, 0x00]); // class attributes
        b
    }

    /// `t/RlTry` with one static `run()I`: it sets a local to 7, divides by zero, and its handler
    /// returns the local.
    fn try_bytes() -> Vec<u8> {
        let mut b: Vec<u8> = Vec::new();
        b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
        b.extend_from_slice(&[0x00, 0x00]);
        b.extend_from_slice(&[0x00, 0x31]);
        b.extend_from_slice(&[0x00, 0x06]); // constant_pool_count
        b.push(0x07);
        b.extend_from_slice(&[0x00, 0x02]); // #1: Class -> #2
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x07]);
        b.extend_from_slice(b"t/RlTry"); // #2 (7 bytes)
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x03]);
        b.extend_from_slice(b"run"); // #3 (3 bytes)
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x03]);
        b.extend_from_slice(b"()I"); // #4: Utf8 "()I"
        b.push(0x01);
        b.extend_from_slice(&[0x00, 0x04]);
        b.extend_from_slice(b"Code"); // #5
        b.extend_from_slice(&[0x00, 0x01]); // access_flags public
        b.extend_from_slice(&[0x00, 0x01]); // this_class
        b.extend_from_slice(&[0x00, 0x00]); // super_class
        b.extend_from_slice(&[0x00, 0x00]); // interfaces_count
        b.extend_from_slice(&[0x00, 0x00]); // fields_count
        b.extend_from_slice(&[0x00, 0x01]); // methods_count
        b.extend_from_slice(&[0x00, 0x09]); //   public static run
        b.extend_from_slice(&[0x00, 0x03]); //     name_index "run"
        b.extend_from_slice(&[0x00, 0x04]); //     descriptor_index
        b.extend_from_slice(&[0x00, 0x01]); //     attributes_count 1
        b.extend_from_slice(&[0x00, 0x05]); //       Code
        //       attribute length 30 = 2+2+4+10+2+8+2
        b.extend_from_slice(&[0x00, 0x00, 0x00, 0x1e]);
        b.extend_from_slice(&[0x00, 0x02]); //       max_stack 2
        b.extend_from_slice(&[0x00, 0x01]); //       max_locals 1
        b.extend_from_slice(&[0x00, 0x00, 0x00, 0x0a]); //       code_length 10
        b.extend_from_slice(&[
            0x10, 0x07, //         bipush 7       pc0
            0x36, 0x00, //         istore_0       pc2
            0x04, //               iconst_1       pc4 <- try start
            0x03, //               iconst_0       pc5
            0x6c, //               idiv           pc6 -> ArithmeticByZero
            0xac, //               ireturn        pc7
            0x1a, //               iload_0        pc8 <- handler
            0xac, //               ireturn        pc9
        ]);
        b.extend_from_slice(&[0x00, 0x01]); //       exceptions_count 1
        b.extend_from_slice(&[0x00, 0x04]); //         start   4
        b.extend_from_slice(&[0x00, 0x08]); //         end     8
        b.extend_from_slice(&[0x00, 0x08]); //         handler 8
        b.extend_from_slice(&[0x00, 0x00]); //         catch_type 0 (catch-all)
        b.extend_from_slice(&[0x00, 0x00]); //       Code attributes_count 0
        b.extend_from_slice(&[0x00, 0x00]); // class attributes
        b
    }

    #[test]
    fn running_loop_parks_when_a_collection_is_requested() {
        let mut loader = MapClassLoader::new();
        loader.insert("t/RlSpin", spin_bytes());
        let mut m = Machine::new(Box::new(loader));
        m.set_collect_always(false);
        let gate = m.stw_gate();
        gate.join_session();
        // Large enough that the loop is still running when the flag is set.
        const N: i32 = 30_000_000;
        let handle = std::thread::spawn(move || {
            m.attach_current_thread("runner");
            m.invoke_static("t/RlSpin", "spin", "(I)I", &[Value::Int(N)])
        });
        let deadline = Instant::now() + Duration::from_secs(10);
        while gate.present_count() < 2 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(gate.present_count(), 2, "the runner never joined");
        std::thread::sleep(Duration::from_millis(5));
        assert!(gate.request(), "the test thread initiates the round");
        let deadline = Instant::now() + Duration::from_secs(10);
        while gate.parked_count() + gate.blocked_count() < gate.present_count() - 1
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(1));
        }
        let satisfied = gate.parked_count() + gate.blocked_count() >= gate.present_count() - 1;
        gate.release();
        let out = handle.join().expect("the runner finished");
        assert!(
            satisfied,
            "GC-SAFETY: the watch stayed dark while a second member existed: \
             the gated runner never parked and the round was stranded"
        );
        assert_eq!(out, Ok(Some(Value::Int(N))), "the runner finished correctly");
    }

    #[test]
    fn in_frame_handler_keeps_depth_exact() {
        let mut loader = MapClassLoader::new();
        loader.insert("t/RlTry", try_bytes());
        let mut m = Machine::new(Box::new(loader));
        assert_eq!(
            m.invoke_static("t/RlTry", "run", "()I", &[])
                .expect("run executes"),
            Some(Value::Int(7)),
            "the in-frame handler must catch the divide-by-zero and \
             return the pre-try local"
        );
        assert_eq!(m.frames.len(), 0, "the held frame returned to the arena");
        assert_eq!(m.depth, 0, "the depth bookkeeping is exact");
    }
}
