//! The registry of native methods, and what a native can reach during a call.
//!
//! A native must return a [`JavaFault`] for bad arguments of any kind, never panic.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use crate::error::JavaFault;
use crate::interp::Machine;
use crate::leaf::LeafFn;
use crate::mem::JRef;
use crate::objects::{InstanceLayout, LayoutSource};
use crate::resolve::{ClassEntry, ScopeId};
use crate::values::Value;

/// A native method. The arguments are the receiver, if any, then the parameters. The result is
/// `None` for `void`.
pub type NativeFn = Arc<NativeBody>;

pub type NativeBody =
    dyn for<'a> Fn(&[Value], &mut NativeCtx<'a>) -> Result<Option<Value>, JavaFault> + Send + Sync;

/// Stands in for a class's `<clinit>`. If it fails, so does the class's initialization.
pub type ClinitHook =
    Arc<dyn for<'a> Fn(&mut NativeCtx<'a>) -> Result<(), JavaFault> + Send + Sync>;

#[derive(Default)]
pub struct NativeRegistry {
    // Nested, so that a lookup needs no allocated key.
    map: HashMap<String, HashMap<String, HashMap<String, NativeFn>>>,
    /// By class, name and descriptor.
    leaves: HashMap<(&'static str, &'static str, &'static str), LeafFn>,
}

impl NativeRegistry {
    pub fn new() -> NativeRegistry {
        NativeRegistry {
            map: HashMap::new(),
            leaves: HashMap::new(),
        }
    }

    /// Replaces an earlier one, and drops its leaf.
    pub fn register(
        &mut self,
        class: impl Into<String>,
        name: impl Into<String>,
        descriptor: impl Into<String>,
        f: impl for<'a> Fn(&[Value], &mut NativeCtx<'a>) -> Result<Option<Value>, JavaFault>
            + Send
            + Sync
            + 'static,
    ) {
        let (class, name, descriptor) = (class.into(), name.into(), descriptor.into());
        self.leaves.retain(|key, _| *key != (&*class, &*name, &*descriptor));
        self.map.entry(class).or_default().entry(name).or_default().insert(descriptor, Arc::new(f));
    }

    /// Put a shortcut in front of the native already registered under this key (see
    /// [`crate::leaf`]).
    pub fn register_leaf(&mut self, class: &'static str, name: &'static str, descriptor: &'static str, leaf: LeafFn) {
        debug_assert!(self.get(class, name, descriptor).is_some(), "{class}.{name}{descriptor} has no native");
        self.leaves.insert((class, name, descriptor), leaf);
    }

    pub fn leaf(&self, class: &str, name: &str, descriptor: &str) -> Option<LeafFn> {
        self.leaves.get(&(class, name, descriptor)).copied()
    }

    /// Drop every shortcut: natives alone decide. For comparing the two in tests.
    pub fn clear_leaves(&mut self) {
        self.leaves.clear();
    }

    pub fn get(&self, class: &str, name: &str, descriptor: &str) -> Option<NativeFn> {
        self.map.get(class)?.get(name)?.get(descriptor).cloned()
    }

    pub fn len(&self) -> usize {
        self.map
            .values()
            .map(|methods| {
                methods
                    .values()
                    .map(|descriptors| descriptors.len())
                    .sum::<usize>()
            })
            .sum()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

impl core::fmt::Debug for NativeRegistry {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("NativeRegistry")
            .field("entries", &self.len())
            .finish()
    }
}

/// The machine as a native sees it for the duration of one call.
pub struct NativeCtx<'a> {
    machine: &'a mut Machine,
    depth: usize,
    /// The scope class names are resolved in.
    scope: ScopeId,
}

impl<'a> NativeCtx<'a> {
    pub(crate) fn new_in(machine: &'a mut Machine, scope: ScopeId) -> NativeCtx<'a> {
        NativeCtx {
            machine,
            depth: 0,
            scope,
        }
    }

    /// The same call, resolving class names from `scope`.
    pub fn in_scope(&mut self, scope: ScopeId) -> NativeCtx<'_> {
        NativeCtx { machine: self.machine, depth: self.depth, scope }
    }

    pub fn machine(&mut self) -> &mut Machine {
        self.machine
    }

    fn enter_depth(&mut self) -> Result<(), JavaFault> {
        if self.machine.class_depth >= crate::interp::CLASS_DEPTH_CAP {
            return Err(JavaFault::StackOverflowError);
        }
        self.machine.class_depth += 1;
        self.depth += 1;
        Ok(())
    }

    fn leave_depth(&mut self) {
        self.machine.class_depth -= 1;
        self.depth -= 1;
    }

    pub fn load_class(&mut self, name: &str) -> Result<Arc<ClassEntry>, JavaFault> {
        self.machine.load_class_in(self.scope, name).map_err(JavaFault::from)
    }

    /// The class of `recv`, whichever scope it is from.
    pub fn runtime_class(&mut self, recv: JRef) -> Result<Arc<ClassEntry>, JavaFault> {
        self.machine.runtime_class(recv).map_err(JavaFault::from)
    }

    /// The instance layout of `entry`, as [`Machine::instance_layout`] gives it.
    pub fn instance_layout(
        &mut self,
        entry: &Arc<ClassEntry>,
    ) -> Result<Arc<InstanceLayout>, JavaFault> {
        if let Some(l) = entry.layout.lock().unwrap().as_ref() {
            return Ok(Arc::clone(l));
        }
        // This thread is already building the layout of `entry`: the superclass chain loops.
        let ptr = Arc::as_ptr(entry) as usize;
        if self.machine.building.contains(&ptr) {
            return Ok(Arc::new(InstanceLayout {
                fields: Vec::new(),
                size: 0,
                offsets: Vec::new(),
                oop_map: Vec::new(),
            }));
        }
        self.enter_depth()?;
        self.machine.building.push(ptr);
        let result = crate::objects::build_instance_layout(self, entry);
        self.machine.building.pop();
        self.leave_depth();
        result
    }

    pub fn new_string(&mut self, s: &str) -> Result<JRef, JavaFault> {
        self.machine.new_string_obj(s)
    }

    /// The one string object with this content that `ldc` and `String.intern()` give.
    pub fn intern_string(&mut self, s: &str) -> Result<JRef, JavaFault> {
        self.machine.intern_string_pub(s)
    }

    /// `String.intern()`: the interned string with the content `units`, which becomes `obj` if
    /// there was none.
    pub fn intern_obj(&mut self, units: &[u16], obj: JRef) -> Result<JRef, JavaFault> {
        self.machine.intern_obj_pub(units, obj)
    }

    /// The class object for an internal class name, array descriptor or primitive name. Always the
    /// same object for the same class.
    pub fn class_object(&mut self, name: &str) -> Result<JRef, JavaFault> {
        if self.scope == ScopeId::ROOT {
            self.machine.class_object_pub(name)
        } else {
            self.machine.class_object_pub_in(self.scope, name)
        }
    }

    /// Call this before using a class's static fields, as [`Self::get_static`] and
    /// [`Self::set_static`] do not initialize the class.
    pub fn ensure_class_initialized(&mut self, name: &str) -> Result<(), JavaFault> {
        let entry = self.load_class(name)?;
        self.machine.ensure_initialized(&entry).map_err(JavaFault::from)
    }

    /// The value of `System.identityHashCode`. The caller handles null.
    pub fn identity_hash(&mut self, obj: JRef) -> i32 {
        self.machine.identity_hash(obj)
    }

    /// Read a static field, declared by the class or inherited.
    pub fn get_static(&mut self, class: &str, name: &str, descriptor: &str) -> Result<Value, JavaFault> {
        let entry = self.load_class(class)?;
        let (owner, slot) = self
            .machine
            .static_field_slot(&entry, name, descriptor)
            .map_err(JavaFault::from)?
            .ok_or_else(|| JavaFault::NoSuchFieldError {
                owner: class.to_string(),
                name: name.to_string(),
                descriptor: descriptor.to_string(),
            })?;
        owner.statics.get(slot).ok_or_else(|| JavaFault::NoSuchFieldError {
            owner: class.to_string(),
            name: name.to_string(),
            descriptor: descriptor.to_string(),
        })
    }

    pub fn set_static(
        &mut self,
        class: &str,
        name: &str,
        descriptor: &str,
        v: Value,
    ) -> Result<(), JavaFault> {
        let entry = self.load_class(class)?;
        let (owner, slot) = self
            .machine
            .static_field_slot(&entry, name, descriptor)
            .map_err(JavaFault::from)?
            .ok_or_else(|| JavaFault::NoSuchFieldError {
                owner: class.to_string(),
                name: name.to_string(),
                descriptor: descriptor.to_string(),
            })?;
        if !owner.statics.set(slot, &v) {
            return Err(JavaFault::NoSuchFieldError {
                owner: class.to_string(),
                name: name.to_string(),
                descriptor: descriptor.to_string(),
            });
        }
        Ok(())
    }

    /// Whether `v` is an instance of the platform class `target`. The name resolves in the root
    /// scope, so it must not be one an application's object or array supplied; array stores ask
    /// [`Machine::array_accepts`].
    pub fn value_assignable(&mut self, v: &Value, target: &str) -> Result<bool, JavaFault> {
        self.machine
            .assignable(v, target, ScopeId::ROOT)
            .map_err(JavaFault::from)
    }

    /// The object's class name with dots, as in `java.lang.String`.
    pub fn dotted_type_name(&mut self, obj: JRef) -> String {
        self.machine
            .runtime_type_name(obj)
            .unwrap_or_else(|what| format!("{what}"))
            .replace('/', ".")
    }

    pub fn next_random(&mut self) -> f64 {
        self.machine.next_random()
    }

    pub fn current_time_millis(&self) -> i64 {
        self.machine.current_time_millis()
    }

    /// The value of `System.nanoTime`: nanoseconds since the machine was made.
    pub fn elapsed_nanos(&self) -> i64 {
        self.machine.elapsed_nanos()
    }

    /// A property that has been set. Defaults are not included.
    pub fn get_property(&self, name: &str) -> Option<String> {
        self.machine.get_property(name)
    }

    pub fn set_property(&mut self, name: String, value: String) {
        self.machine.set_property(name, value)
    }

    /// Call a method on `receiver` from a native. `args` leaves out the receiver. Counts toward the
    /// machine's call depth and step limits.
    pub fn call_method(
        &mut self,
        receiver: JRef,
        name: &str,
        descriptor: &str,
        args: &[Value],
    ) -> Result<Value, JavaFault> {
        self.machine
            .call_method_on(receiver, name, descriptor, args)
            .map_err(JavaFault::from)
    }

    /// [`Self::call_method`] with the VM's own error, which tells a trap from a fault.
    pub fn call_method_ex(
        &mut self,
        receiver: JRef,
        name: &str,
        descriptor: &str,
        args: &[Value],
    ) -> Result<Value, crate::VmError> {
        self.machine
            .call_method_on(receiver, name, descriptor, args)
    }

    /// How many native calls are active on this thread. 1 in a native called from Java.
    pub fn native_depth(&self) -> usize {
        self.machine.native_depth()
    }

    /// The virtual filesystem, if the host installed one.
    pub fn get_vfs(&self) -> Option<Arc<dyn crate::vfs::Vfs>> {
        self.machine.get_vfs()
    }

    /// Empty if the host has set none.
    pub fn xlet_home(&self) -> String {
        self.machine.xlet_home()
    }

    /// Resolve a path given by Java code against the xlet home. Also accepts a `file:` URL.
    pub fn resolve_xlet_path(&self, path: &str) -> String {
        crate::vfs::resolve_path(&self.machine.xlet_home(), path)
    }

    /// Print to `System.out` or `System.err`. Without a sink from the host, the text is dropped.
    pub fn emit_output(&self, text: &str) {
        if let Some(sink) = self.machine.get_output_sink() {
            sink(text);
        }
    }
}

impl LayoutSource for NativeCtx<'_> {
    fn layout_load_class(&mut self, scope: ScopeId, name: &str) -> Result<Arc<ClassEntry>, JavaFault> {
        self.machine.load_class_in(scope, name).map_err(JavaFault::from)
    }

    fn layout_of(&mut self, entry: &Arc<ClassEntry>) -> Result<Arc<InstanceLayout>, JavaFault> {
        self.instance_layout(entry)
    }
}

fn monitor_recv(args: &[Value], what: &str) -> Result<JRef, JavaFault> {
    match args.first() {
        Some(Value::Ref(r)) if !r.is_null() => Ok(*r),
        _ => Err(JavaFault::IllegalMonitorState {
            what: what.to_string(),
        }),
    }
}

fn imse(what: &str) -> JavaFault {
    JavaFault::IllegalMonitorState {
        what: what.to_string(),
    }
}

/// `BODYJAR_VM_SLEEP_TRACE` prints a line with the Java stack for each `Object.wait`, at most one
/// per thread every two seconds.
static BLOCK_TRACE: crate::trace::Switch = crate::trace::Switch::new("BODYJAR_VM_SLEEP_TRACE");
static BLOCK_TRACE_LAST: std::sync::Mutex<Option<std::collections::HashMap<u64, std::time::Instant>>> =
    std::sync::Mutex::new(None);

fn wait_trace(timeout_ms: Option<i64>, ctx: &mut NativeCtx<'_>) {
    if !BLOCK_TRACE.is_on() {
        return;
    }
    let (name, key) = match ctx.machine().thread_table().current() {
        Some(r) => (r.name(), r.id().0),
        None => ("<none>".to_string(), 0),
    };
    let now = std::time::Instant::now();
    let mut guard =
        BLOCK_TRACE_LAST.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(std::collections::HashMap::new);
    if let Some(last) = map.get(&key) {
        if now.duration_since(*last).as_secs() < 2 {
            return;
        }
    }
    map.insert(key, now);
    drop(guard);
    println!(
        "[wait-trace] {} timeout={:?}{}",
        name,
        timeout_ms,
        ctx.machine().stack_sample()
    );
}

/// `BODYJAR_VM_LONG_WAIT_TRACE=<ms>` prints a line with the Java stack for every sleep or wait of
/// at least that length. `i64::MIN` means the variable has not been read yet.
static LONG_WAIT_TRACE_MIN_MS: std::sync::atomic::AtomicI64 =
    std::sync::atomic::AtomicI64::new(i64::MIN);

/// The threshold in milliseconds. `i64::MAX` if tracing is off, 10 if the value is not a number.
pub fn long_wait_trace_enabled_min_ms() -> i64 {
    let mut v = LONG_WAIT_TRACE_MIN_MS.load(std::sync::atomic::Ordering::Relaxed);
    if v == i64::MIN {
        v = match std::env::var("BODYJAR_VM_LONG_WAIT_TRACE") {
            Ok(s) => s.parse().unwrap_or(10),
            Err(_) => i64::MAX,
        };
        LONG_WAIT_TRACE_MIN_MS.store(v, std::sync::atomic::Ordering::Relaxed);
    }
    v
}

pub fn long_wait_trace(kind: &str, ms: i64, ctx: &mut NativeCtx<'_>) {
    let min = long_wait_trace_enabled_min_ms();
    if min == i64::MAX || ms < min {
        return;
    }
    let name = match ctx.machine().thread_table().current() {
        Some(r) => r.name(),
        None => "<none>".to_string(),
    };
    println!(
        "[long-wait] {kind} {name} ms={ms}{}",
        ctx.machine().stack_sample()
    );
}

/// Counts calls of `Thread.sleep` and `Object.wait`.
static WAIT_ACTIVITY_CALLS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub fn note_wait_activity() {
    WAIT_ACTIVITY_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub fn wait_activity_calls() -> u64 {
    WAIT_ACTIVITY_CALLS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Takes the waiter out of the monitor's queue, also on a panic.
struct WaiterRegistration {
    mon: Arc<crate::monitor::Monitor>,
    cell: Arc<crate::monitor::WaiterCell>,
    armed: bool,
}

impl WaiterRegistration {
    fn new(mon: &Arc<crate::monitor::Monitor>, cell: &Arc<crate::monitor::WaiterCell>) -> Self {
        WaiterRegistration {
            mon: Arc::clone(mon),
            cell: Arc::clone(cell),
            armed: true,
        }
    }

    fn finish(mut self) -> bool {
        let notified = self.mon.wait_end(&self.cell);
        self.armed = false;
        notified
    }
}

impl Drop for WaiterRegistration {
    fn drop(&mut self) {
        if self.armed && self.mon.wait_end(&self.cell) {
            // In line for the monitor by now: take the turn and pass it on.
            self.mon.reacquire(1);
            self.mon.release();
        }
    }
}

/// `Object.wait`: leave the monitor entirely, block until notified, interrupted or timed out, then
/// take it back with the same count. `None` waits without a limit.
fn object_wait(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    timeout: Option<i64>,
) -> Result<Option<Value>, JavaFault> {
    let recv = monitor_recv(args, "Object.wait")?;
    wait_trace(timeout, ctx);
    note_wait_activity();
    if let Some(ms) = timeout {
        long_wait_trace("wait", ms, ctx);
    }
    let machine = ctx.machine();
    // No monitor means nobody owns it.
    let mon = machine
        .monitor_lookup(recv)
        .ok_or_else(|| imse("Object.wait: monitor not owned by this thread"))?;
    let table = machine.thread_table();
    // `None` on a host thread that is not attached.
    let rec = table.current();
    let (saved, cell) =
        mon.wait_begin(rec.clone()).ok_or_else(|| imse("Object.wait: monitor not owned by this thread"))?;
    let registration = WaiterRegistration::new(&mon, &cell);
    // A collection does not wait for a blocked thread, so its roots must be published first.
    machine.publish_thread_roots();
    let gate = machine.stw_gate();
    let block = gate.begin_block();
    if let Some(r) = &rec {
        r.set_state(if timeout.is_some() {
            crate::thread::ThreadState::TimedWaiting
        } else {
            crate::thread::ThreadState::Waiting
        });
    }
    // No deadline if it lies past the end of the clock.
    let deadline = timeout.and_then(|ms| std::time::Instant::now().checked_add(Duration::from_millis(ms.max(0) as u64)));
    // Whoever wants this thread to look again unparks it: a notifier leaving the monitor, an
    // interrupt, or a collection that unloaded classes this thread has cached.
    let mut parking = || loop {
        machine.sync_epoch();
        if cell.is_woken() {
            break false;
        }
        if rec.as_ref().is_some_and(|r| r.is_interrupted()) {
            break true;
        }
        if !crate::thread::park_until(deadline) {
            break false;
        }
    };
    let interrupted = table.while_waiting(|| match &rec {
        Some(r) => r.interruptible(&mut parking),
        None => parking(),
    });
    // Leave the queue before taking the monitor back. If a notification came together with the
    // timeout or interrupt, it counts, or it would be lost to the other waiters. The interrupt flag
    // then stays set.
    let notified = registration.finish();
    // Still counted as blocked while taking the monitor back, so that a collection need not wait.
    if let Some(r) = &rec {
        if !r.is_terminated() {
            r.set_state(crate::thread::ThreadState::Blocked);
        }
    }
    mon.reacquire(saved);
    if let Some(r) = &rec {
        if !r.is_terminated() {
            r.set_state(crate::thread::ThreadState::Runnable);
        }
    }
    block.end();
    if interrupted && !notified {
        if let Some(r) = &rec {
            r.test_and_clear_interrupted();
        }
        return Err(JavaFault::InterruptedException);
    }
    Ok(None)
}

fn object_wait_0(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    object_wait(args, ctx, None)
}

fn object_wait_1(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let ms = match args.get(1) {
        Some(Value::Long(v)) => *v,
        _ => return Err(imse("Object.wait(J): expected a long timeout")),
    };
    if ms < 0 {
        return Err(JavaFault::IllegalArgumentException {
            what: format!("{ms}"),
        });
    }
    // Zero means no timeout.
    object_wait(args, ctx, if ms == 0 { None } else { Some(ms) })
}

fn object_wait_2(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let ms = match args.get(1) {
        Some(Value::Long(v)) => *v,
        _ => return Err(imse("Object.wait(JI): expected a long millis")),
    };
    let ns = match args.get(2) {
        Some(Value::Int(v)) => *v,
        _ => return Err(imse("Object.wait(JI): expected an int nanos")),
    };
    if ms < 0 || !(0..1_000_000).contains(&ns) {
        return Err(JavaFault::IllegalArgumentException {
            what: format!("{ms}ms + {ns}ns"),
        });
    }
    // Rounded up, so that no wait is shorter than asked for. Zero means no timeout.
    let ms = ms.saturating_add(i64::from(ns > 0));
    object_wait(args, ctx, if ms == 0 { None } else { Some(ms) })
}

fn object_notify(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = monitor_recv(args, "Object.notify")?;
    let mon = ctx
        .machine()
        .monitor_lookup(recv)
        .ok_or_else(|| imse("Object.notify: monitor not owned by this thread"))?;
    if !mon.notify_one() {
        return Err(imse("Object.notify: monitor not owned by this thread"));
    }
    Ok(None)
}

fn object_notify_all(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = monitor_recv(args, "Object.notifyAll")?;
    let mon = ctx
        .machine()
        .monitor_lookup(recv)
        .ok_or_else(|| imse("Object.notifyAll: monitor not owned by this thread"))?;
    if !mon.notify_all() {
        return Err(imse("Object.notifyAll: monitor not owned by this thread"));
    }
    Ok(None)
}

fn object_identity_recv(args: &[Value], what: &str) -> Result<JRef, JavaFault> {
    match args.first() {
        Some(Value::Ref(r)) if !r.is_null() => Ok(*r),
        Some(Value::Ref(_)) => Err(JavaFault::NullPointerException),
        _ => Err(JavaFault::IllegalStateException {
            what: format!("{what}: expected a receiver reference"),
        }),
    }
}

fn object_hash_code(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = object_identity_recv(args, "Object.hashCode")?;
    Ok(Some(Value::Int(ctx.identity_hash(recv))))
}

fn object_equals(args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = object_identity_recv(args, "Object.equals")?;
    let other = match args.get(1) {
        Some(Value::Ref(r)) => *r,
        _ => JRef::NULL,
    };
    Ok(Some(Value::Int(if recv == other { 1 } else { 0 })))
}

fn object_to_string(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = object_identity_recv(args, "Object.toString")?;
    let hash = ctx.identity_hash(recv) as u32;
    // From the object's header, as the host's `Class` may be incomplete.
    let internal = ctx.machine().runtime_type_name(recv)?;
    let class_name = if let Some(rest) = internal.strip_prefix('[') {
        format!("[{}", rest.replace('/', "."))
    } else {
        internal.replace('/', ".")
    };
    let sref = ctx
        .machine()
        .new_string_obj(&format!("{class_name}@{hash:x}"))?;
    Ok(Some(Value::Ref(sref)))
}

/// The natives of `java/lang/Object`. The class must declare a method for its native to be used.
pub fn register_object_monitor_natives(reg: &mut NativeRegistry) {
    reg.register("java/lang/Object", "wait", "()V", object_wait_0);
    reg.register("java/lang/Object", "wait", "(J)V", object_wait_1);
    reg.register("java/lang/Object", "wait", "(JI)V", object_wait_2);
    reg.register("java/lang/Object", "notify", "()V", object_notify);
    reg.register("java/lang/Object", "notifyAll", "()V", object_notify_all);
    reg.register("java/lang/Object", "hashCode", "()I", object_hash_code);
    reg.register(
        "java/lang/Object",
        "equals",
        "(Ljava/lang/Object;)Z",
        object_equals,
    );
    reg.register(
        "java/lang/Object",
        "toString",
        "()Ljava/lang/String;",
        object_to_string,
    );
}

#[cfg(test)]
mod registry_tests {
    use super::*;

    fn noop(_: &[Value], _: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
        Ok(None)
    }

    #[test]
    fn borrowed_lookup_and_replacement_preserve_the_registry_shape() {
        let mut registry = NativeRegistry::new();
        registry.register("example/C", "run", "()V", noop);
        registry.register("example/C", "run", "(I)V", noop);
        registry.register("example/D", "run", "()V", noop);
        assert_eq!(registry.len(), 3);
        assert!(registry.get("example/C", "run", "()V").is_some());
        assert!(registry.get("example/C", "run", "(I)V").is_some());
        assert!(registry.get("example/D", "run", "()V").is_some());
        assert!(registry.get("example/C", "run", "(J)V").is_none());
        assert!(registry.get("example/Missing", "run", "()V").is_none());

        registry.register("example/C", "run", "()V", noop);
        assert_eq!(registry.len(), 3, "replacement must not add an entry");
    }
}
