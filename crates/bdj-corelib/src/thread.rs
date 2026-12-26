//! `java/lang/Thread` and `java/lang/Runnable`.
//!
//! A thread's name, state and daemon flag live in the VM's `ThreadRecord`, which the object finds
//! through its `tid` field.

use std::sync::Arc;
use std::time::Duration;

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::thread::{JoinOutcome, ThreadRecord, ThreadState};
use bdj_vm::trace::Switch;
use bdj_vm::{JavaFault, Machine, NativeRegistry, Value, VmError};

use crate::collections::{alloc, fget, fget_obj, fset, inst_recv, is_inst, is_str, str_value};
use crate::emitter::{
    ClassBuilder,
    CodeBody,
    ConstVal,
    ACCESS_FINAL,
    ACCESS_ABSTRACT,
    ACCESS_INTERFACE,
    ACCESS_NATIVE,
    ACCESS_PRIVATE,
    ACCESS_PUBLIC,
    ACCESS_STATIC,
};

const ACC_SUPER: u16 = 0x0020;

pub const THREAD: &str = "java/lang/Thread";
/// The Java half of the class.
const THREAD_EXT: &str = "java/lang/ThreadExt";
pub const THREAD_GROUP: &str = "java/lang/ThreadGroup";
pub const RUNNABLE: &str = "java/lang/Runnable";

/// The thread's id in the VM's thread table.
const TID: (&str, &str) = ("tid", "J");
const TARGET: (&str, &str) = ("target", "Ljava/lang/Runnable;");
const GROUP: (&str, &str) = ("group", "Ljava/lang/ThreadGroup;");
const GROUP_NAME: (&str, &str) = ("name", "Ljava/lang/String;");
const GROUP_PARENT: (&str, &str) = ("parent", "Ljava/lang/ThreadGroup;");

/// `(name, descriptor, is_static)`.
const METHODS: &[(&str, &str, bool)] = &[
    ("<init>", "()V", false),
    ("<init>", "(Ljava/lang/Runnable;)V", false),
    ("<init>", "(Ljava/lang/String;)V", false),
    ("<init>", "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;Ljava/lang/String;)V", false),
    ("<init>", "(Ljava/lang/ThreadGroup;Ljava/lang/String;)V", false),
    ("<init>", "(Ljava/lang/Runnable;Ljava/lang/String;)V", false),
    ("<init>", "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;)V", false),
    ("<init>", "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;Ljava/lang/String;J)V", false),
    ("start", "()V", false),
    ("start0", "()V", false),
    ("run", "()V", false),
    ("join", "()V", false),
    ("join", "(J)V", false),
    ("sleep", "(J)V", true),
    ("interrupt", "()V", false),
    ("isInterrupted", "()Z", false),
    ("interrupted", "()Z", true),
    ("setDaemon", "(Z)V", false),
    ("isDaemon", "()Z", false),
    ("setName", "(Ljava/lang/String;)V", false),
    ("getName", "()Ljava/lang/String;", false),
    ("getId", "()J", false),
    ("getState", "()Ljava/lang/String;", false),
    ("currentThread", "()Ljava/lang/Thread;", true),
    ("yield", "()V", true),
    ("holdsLock", "(Ljava/lang/Object;)Z", true),
    ("setDefaultUncaughtExceptionHandler", "(Ljava/lang/Thread;)V", true),
    ("uncaughtException", "(Ljava/lang/Thread;Ljava/lang/Throwable;)V", false),
];

pub fn class_bytes() -> Vec<(&'static str, Vec<u8>)> {
    // `run` is bytecode, not a native: below a native the `Runnable` would never reach a safepoint,
    // and a garbage collection would wait for it.
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PRIVATE, "tid", "J");
    b.field(ACCESS_PRIVATE, TARGET.0, TARGET.1);
    // 0 on a thread no constructor ran for.
    b.field(0, "priority", "I");
    b.field(0, "handler", "Ljava/lang/Thread$UncaughtExceptionHandler;");
    b.field(0, GROUP.0, GROUP.1);
    b.field(0, "locals", "Ljava/util/Map;");
    b.field(0, "inheritableLocals", "Ljava/util/Map;");
    b.field(0, "loader", "Ljava/lang/ClassLoader;");
    for (name, value) in [("MIN_PRIORITY", 1), ("NORM_PRIORITY", 5), ("MAX_PRIORITY", 10)] {
        b.field_const(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL, name, "I", ConstVal::Int(value));
    }
    crate::delegates::declare(&mut b, THREAD);
    for &(name, desc, statics) in METHODS {
        if name == "run" && desc == "()V" {
            continue;
        }
        let access = ACCESS_PUBLIC | ACCESS_NATIVE | if statics { ACCESS_STATIC } else { 0 };
        b.method(access, name, desc);
    }
    // `if (target != null) target.run();`
    let target_ref = b.fieldref(THREAD, TARGET.0, TARGET.1);
    let run_ref = b.interface_methodref(RUNNABLE, "run", "()V");
    let mut run_code: Vec<u8> = Vec::with_capacity(17);
    run_code.push(0x2a); // aload_0
    run_code.push(0xb4); // getfield Thread.target
    run_code.extend_from_slice(&target_ref.to_be_bytes());
    run_code.push(0xc6); // ifnull +12, to the return
    run_code.extend_from_slice(&12i16.to_be_bytes());
    run_code.push(0x2a); // aload_0
    run_code.push(0xb4); // getfield Thread.target
    run_code.extend_from_slice(&target_ref.to_be_bytes());
    run_code.push(0xb9); // invokeinterface Runnable.run()V
    run_code.extend_from_slice(&run_ref.to_be_bytes());
    run_code.push(1); // argument count
    run_code.push(0); // reserved, must be 0
    run_code.push(0xb1); // return
    b.method_with_code(
        ACCESS_PUBLIC,
        "run",
        "()V",
        CodeBody::new(run_code, 2, 1),
    );
    let thread = b.build_with_interfaces(
        THREAD,
        Some("java/lang/Object"),
        ACCESS_PUBLIC | ACC_SUPER,
        &[RUNNABLE],
    );

    let mut r = ClassBuilder::new();
    r.method(ACCESS_PUBLIC | ACCESS_ABSTRACT, "run", "()V");
    let runnable = r.build_with_interfaces(
        RUNNABLE,
        Some("java/lang/Object"),
        ACCESS_PUBLIC | ACCESS_INTERFACE | ACCESS_ABSTRACT | ACC_SUPER,
        &[],
    );

    vec![(THREAD, thread), (RUNNABLE, runnable)]
}

fn str_req(ctx: &mut NativeCtx<'_>, args: &[Value], i: usize, what: &str) -> Result<String, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(o) ) if !o.is_null() && is_str(ctx, *o) => Ok(bdj_vm::objects::str_from_utf16(
            &crate::collections::str_units(ctx, *o),
        )),
        Some(Value::Ref(o)) if o.is_null() => Err(JavaFault::NullPointerException),
        Some(other) => Err(crate::collections::icce(format!(
            "{what}: expected a String, got {other:?}"
        ))),
        None => Err(crate::collections::icce(format!("{what}: missing argument"))),
    }
}

fn rec_of(ctx: &mut NativeCtx<'_>, recv: JRef, what: &str) -> Result<Arc<ThreadRecord>, JavaFault> {
    let tid = match fget(ctx, recv, TID, THREAD)? {
        Value::Long(v) if v >= 0 => v as u64,
        other => {
            return Err(crate::collections::icce(format!(
                "{what}: the receiver's tid field holds {other:?}"
            )))
        }
    };
    let table = ctx.machine().thread_table();
    table
        .get(bdj_vm::thread::ThreadId(tid))
        .ok_or_else(|| {
            crate::collections::icce(format!("{what}: no thread record for id {tid}"))
        })
}

fn current_rec(ctx: &mut NativeCtx<'_>, what: &str) -> Result<Arc<ThreadRecord>, JavaFault> {
    let table = ctx.machine().thread_table();
    table.current().ok_or_else(|| {
        JavaFault::IllegalThreadStateException {
            what: format!("{what}: the calling host thread is not attached to the session"),
        }
    })
}

/// The name the platform finds a new thread's application by: that of the
/// outermost group below `main`, or the creating thread's for no group.
fn group_name(ctx: &mut NativeCtx<'_>, group: Option<JRef>) -> Result<String, JavaFault> {
    let Some(group) = group else {
        return Ok(ctx
            .machine()
            .thread_table()
            .current()
            .map_or_else(|| "main".to_string(), |creator| creator.group()));
    };
    let mut line = vec![group];
    while let Some(parent) = fget_obj(ctx, line[line.len() - 1], GROUP_PARENT, THREAD_GROUP)? {
        line.push(parent);
    }
    let below_main = line[line.len().saturating_sub(3)];
    match fget_obj(ctx, below_main, GROUP_NAME, THREAD_GROUP)? {
        Some(name) => Ok(String::from_utf16_lossy(&crate::collections::str_units(ctx, name))),
        None => Ok("main".to_string()),
    }
}

fn construct(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    target: Option<JRef>,
    name: Option<&str>,
    group: Option<JRef>,
) -> Result<(), JavaFault> {
    let gname = group_name(ctx, group)?;
    let table = ctx.machine().thread_table();
    let rec = table.register(false, gname);
    // Test aid for isolating the spawn path: the thread is registered but never wired up, so it
    // does nothing.
    #[cfg(feature = "diagnostic-hooks")]
    if std::env::var("BDJ_NO_CONSTRUCT").is_ok() {
        return Ok(());
    }
    fset(
        ctx,
        recv,
        TID,
        THREAD,
        Value::Long(rec.id().as_u64() as i64),
    )?;
    if let Some(t) = target {
        fset(ctx, recv, TARGET, THREAD, Value::Ref(t))?;
    }
    if let Some(n) = name {
        rec.set_name(n);
    }
    if let Some(g) = group {
        fset(ctx, recv, GROUP, THREAD, Value::Ref(g))?;
    }
    rec.set_object(recv);
    if ctx.machine().thread_table().current().is_some() {
        ctx.machine()
            .invoke_static(THREAD_EXT, "adopt", "(Ljava/lang/Thread;)V", &[Value::Ref(recv)])
            .map_err(crate::JavaFault::from)?;
    }
    Ok(())
}

fn ctor_empty(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.<init>")?;
    construct(ctx, recv, None, None, None)?;
    Ok(None)
}

fn ctor_runnable(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.<init>")?;
    let target = match args.get(1) {
        Some(Value::Ref(o)) if !o.is_null() && is_inst(ctx, *o) => Some(*o),
        Some(Value::Ref(o)) if o.is_null() => None, // Thread((Runnable) null) is legal.
        Some(other) => {
            return Err(crate::collections::icce(format!(
                "Thread.<init>: expected a Runnable, got {other:?}"
            )))
        }
        None => {
            return Err(crate::collections::icce(
                "Thread.<init>: missing argument".to_string(),
            ))
        }
    };
    construct(ctx, recv, target, None, None)?;
    Ok(None)
}

fn ctor_name(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.<init>")?;
    let name = str_req(ctx, args, 1, "Thread.<init>")?;
    construct(ctx, recv, None, Some(&name), None)?;
    Ok(None)
}

fn ctor_group_runnable_name(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.<init>")?;
    let group = match args.get(1) {
        Some(Value::Ref(o)) if !o.is_null() && is_inst(ctx, *o) => Some(*o),
        _ => None,
    };
    let target = match args.get(2) {
        Some(Value::Ref(o)) if !o.is_null() && is_inst(ctx, *o) => Some(*o),
        _ => None,
    };
    let name = str_req(ctx, args, 3, "Thread.<init>")?;
    construct(ctx, recv, target, Some(&name), group)?;
    Ok(None)
}

fn ctor_runnable_name(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.<init>")?;
    let target = opt_inst(ctx, args, 1);
    let name = str_req(ctx, args, 2, "Thread.<init>")?;
    construct(ctx, recv, target, Some(&name), None)?;
    Ok(None)
}

fn ctor_group_runnable(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.<init>")?;
    let group = opt_inst(ctx, args, 1);
    let target = opt_inst(ctx, args, 2);
    construct(ctx, recv, target, None, group)?;
    Ok(None)
}

fn opt_inst(ctx: &mut NativeCtx<'_>, args: &[Value], i: usize) -> Option<JRef> {
    match args.get(i) {
        Some(Value::Ref(o)) if !o.is_null() && is_inst(ctx, *o) => Some(*o),
        _ => None,
    }
}

fn ctor_group_name(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.<init>")?;
    let group = match args.get(1) {
        Some(Value::Ref(o)) if !o.is_null() && is_inst(ctx, *o) => Some(*o),
        _ => None,
    };
    let name = str_req(ctx, args, 2, "Thread.<init>")?;
    construct(ctx, recv, None, Some(&name), group)?;
    Ok(None)
}

/// `try_start` succeeds once, so a second start throws.
fn thread_start(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.start")?;
    let rec = rec_of(ctx, recv, "Thread.start")?;
    if !rec.try_start() {
        return Err(JavaFault::IllegalThreadStateException {
            what: String::new(),
        });
    }
    let parts = ctx.machine().fork_parts();
    std::thread::spawn(move || bdj_vm::interp::thread_run_wrapper(parts, rec));
    Ok(None)
}

/// The thread publishes its roots before it blocks, so that a garbage collection need not wait for
/// it.
fn thread_join(args: &[Value], ctx: &mut NativeCtx<'_>, timeout_ms: Option<i64>) -> Result<Option<Value>, JavaFault> {
    if let Some(ms) = timeout_ms {
        if ms < 0 {
            return Err(JavaFault::IllegalArgumentException {
                what: format!("timeout value is negative: {ms}"),
            });
        }
    }
    // `join(0)` waits forever.
    let timeout_ms = if timeout_ms == Some(0) {
        None
    } else {
        timeout_ms
    };
    let recv = inst_recv(ctx, args, "Thread.join")?;
    let rec = rec_of(ctx, recv, "Thread.join")?;
    let table = ctx.machine().thread_table();
    // The JDK would wait forever here.
    if let Some(cur) = table.current() {
        if cur.id() == rec.id() {
            return Err(JavaFault::IllegalThreadStateException {
                what: "cannot join the current thread".to_string(),
            });
        }
    }
    if rec.state() == ThreadState::New {
        return Ok(None);
    }
    if rec.is_terminated() {
        return Ok(None);
    }

    if SLEEP_TRACE.is_on() {
        if let Ok(j) = current_rec(ctx, "Thread.join") {
            let now = std::time::Instant::now();
            let mut guard = JOIN_TRACE_LAST.lock().unwrap_or_else(|e| e.into_inner());
            let map = guard.get_or_insert_with(std::collections::HashMap::new);
            let show = match map.get(&j.id().0) {
                Some(last) => now.duration_since(*last).as_secs() >= 2,
                None => true,
            };
            if show {
                map.insert(j.id().0, now);
                drop(guard);
                let stack = ctx.machine().stack_sample();
                println!(
                    "[join-trace] {} -> {} timeout={:?}{}",
                    j.name(),
                    rec.name(),
                    timeout_ms,
                    stack
                );
            }
        }
    }

    let joiner = table.current();
    let gate = ctx.machine().stw_gate();
    ctx.machine().publish_thread_roots();
    let block = gate.begin_block();
    // The joiner is the one waiting, not the target. An untimed join leaves the state alone, where
    // the JDK reports `WAITING`.
    if timeout_ms.is_some() {
        if let Some(j) = &joiner {
            j.set_state(ThreadState::TimedWaiting);
        }
    }
    let timeout = timeout_ms.map(|ms| Duration::from_millis(ms as u64));
    let outcome = table.join_as(joiner.as_deref(), rec.id(), timeout);
    if timeout_ms.is_some() {
        if let Some(j) = &joiner {
            j.set_state(ThreadState::Runnable);
        }
    }
    block.end();
    if outcome == JoinOutcome::Interrupted {
        return Err(JavaFault::InterruptedException);
    }
    Ok(None)
}

fn thread_join_t(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let ms = wrapper_i64(args, 1, "Thread.join")?;
    thread_join(args, ctx, Some(ms))
}

fn thread_join_untimed(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    thread_join(args, ctx, None)
}

/// `BODYJAR_VM_SLEEP_TRACE` prints sleeps and joins with their Java stacks, at most one line per
/// thread every 2 seconds.
static SLEEP_TRACE: Switch = Switch::new("BODYJAR_VM_SLEEP_TRACE");
static SLEEP_TRACE_LAST: std::sync::Mutex<Option<std::collections::HashMap<u64, std::time::Instant>>> =
    std::sync::Mutex::new(None);
static JOIN_TRACE_LAST: std::sync::Mutex<Option<std::collections::HashMap<u64, std::time::Instant>>> =
    std::sync::Mutex::new(None);

fn sleep_trace(ms: i64, ctx: &mut NativeCtx<'_>, rec: &std::sync::Arc<ThreadRecord>) {
    if !SLEEP_TRACE.is_on() {
        return;
    }
    let now = std::time::Instant::now();
    let mut guard = SLEEP_TRACE_LAST.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(std::collections::HashMap::new);
    if let Some(last) = map.get(&rec.id().0) {
        if now.duration_since(*last).as_secs() < 2 {
            return;
        }
    }
    map.insert(rec.id().0, now);
    drop(guard);
    println!(
        "[sleep-trace] {} ms={}{}",
        rec.name(),
        ms,
        ctx.machine().stack_sample()
    );
}

fn thread_sleep(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let ms = wrapper_i64(args, 0, "Thread.sleep")?;
    if ms < 0 {
        return Err(JavaFault::IllegalArgumentException {
            what: format!("{ms}"),
        });
    }
    let rec = current_rec(ctx, "Thread.sleep")?;
    sleep_trace(ms, ctx, &rec);
    bdj_vm::native::long_wait_trace("sleep", ms, ctx);
    bdj_vm::native::note_wait_activity();
    let gate = ctx.machine().stw_gate();
    ctx.machine().publish_thread_roots();
    let block = gate.begin_block();
    rec.set_state(ThreadState::TimedWaiting);
    let interrupted = rec.sleep(Duration::from_millis(ms as u64));
    if !rec.is_terminated() {
        rec.set_state(ThreadState::Runnable);
    }
    block.end();
    if interrupted {
        return Err(JavaFault::InterruptedException);
    }
    Ok(None)
}

fn thread_interrupt(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.interrupt")?;
    let rec = rec_of(ctx, recv, "Thread.interrupt")?;
    ctx.machine().interrupt(&rec);
    Ok(None)
}

fn thread_is_interrupted(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.isInterrupted")?;
    let rec = rec_of(ctx, recv, "Thread.isInterrupted")?;
    Ok(Some(Value::Int(i32::from(rec.is_interrupted()))))
}

fn thread_interrupted_static(_args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let rec = current_rec(ctx, "Thread.interrupted")?;
    Ok(Some(Value::Int(i32::from(rec.test_and_clear_interrupted()))))
}

fn thread_set_daemon(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.setDaemon")?;
    let rec = rec_of(ctx, recv, "Thread.setDaemon")?;
    if rec.state() != ThreadState::New {
        return Err(JavaFault::IllegalThreadStateException {
            what: String::new(),
        });
    }
    let daemon = match args.get(1) {
        Some(Value::Int(v)) => *v != 0,
        Some(other) => {
            return Err(crate::collections::icce(format!(
                "Thread.setDaemon: expected a boolean, got {other:?}"
            )))
        }
        None => {
            return Err(crate::collections::icce(
                "Thread.setDaemon: missing argument".to_string(),
            ))
        }
    };
    rec.set_daemon(daemon);
    Ok(None)
}

fn thread_is_daemon(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.isDaemon")?;
    let rec = rec_of(ctx, recv, "Thread.isDaemon")?;
    Ok(Some(Value::Int(i32::from(rec.is_daemon()))))
}

fn thread_set_name(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.setName")?;
    let rec = rec_of(ctx, recv, "Thread.setName")?;
    let name = str_req(ctx, args, 1, "Thread.setName")?;
    rec.set_name(&name);
    Ok(None)
}

fn thread_get_name(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.getName")?;
    let rec = rec_of(ctx, recv, "Thread.getName")?;
    Ok(Some(str_value(ctx, &rec.name())?))
}

fn thread_get_id(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.getId")?;
    let rec = rec_of(ctx, recv, "Thread.getId")?;
    Ok(Some(Value::Long(rec.id().as_u64() as i64)))
}

fn thread_get_state(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.getState")?;
    let rec = rec_of(ctx, recv, "Thread.getState")?;
    Ok(Some(str_value(ctx, rec.state().name())?))
}

fn thread_holds_lock(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.first() {
        Some(Value::Ref(obj)) if !obj.is_null() => Ok(Some(Value::Int(i32::from(ctx.machine().holds_lock(*obj))))),
        _ => Err(JavaFault::NullPointerException),
    }
}

/// `currentThread`: the calling thread's Java object. A thread the host
/// attached, and a timer's, gets one the first time it asks.
fn thread_current(_args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let rec = current_rec(ctx, "Thread.currentThread")?;
    if let Some(object) = rec.object() {
        return Ok(Some(Value::Ref(object)));
    }
    let object = alloc(ctx, THREAD)?;
    fset(ctx, object, TID, THREAD, Value::Long(rec.id().as_u64() as i64))?;
    rec.set_object(object);
    Ok(Some(Value::Ref(object)))
}

fn started(_args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let threads: Vec<JRef> = ctx
        .machine()
        .thread_table()
        .live_records()
        .iter()
        .filter(|r| r.state() != ThreadState::New)
        .filter_map(|r| r.object())
        .collect();
    crate::class_ops::array_of(ctx, THREAD, &threads).map(Some)
}

fn thread_yield(_args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    ctx.machine().memory().yield_hold();
    Ok(None)
}

/// The `Thread` whose exception a handler gets. It is the calling one, and one started by the VM, such
/// as a timer's, has no object until it is asked for.
fn ending_thread(rec: &ThreadRecord, m: &mut Machine) -> Value {
    if let Some(object) = rec.object() {
        return Value::Ref(object);
    }
    match m.invoke_static(THREAD, "currentThread", "()Ljava/lang/Thread;", &[]) {
        Ok(Some(thread)) => thread,
        _ => Value::Ref(JRef::NULL),
    }
}

/// The handler becomes a permanent garbage collection root.
fn set_default_uncaught(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let handler = match args.first() {
        Some(Value::Ref(o)) if !o.is_null() && is_inst(ctx, *o) => *o,
        Some(Value::Ref(o)) if o.is_null() => return Err(JavaFault::NullPointerException),
        Some(other) => {
            return Err(crate::collections::icce(format!(
                "Thread.setDefaultUncaughtExceptionHandler: expected a Thread, got {other:?}"
            )))
        }
        None => {
            return Err(crate::collections::icce(
                "Thread.setDefaultUncaughtExceptionHandler: missing argument".to_string(),
            ))
        }
    };
    let rooted = ctx.machine().globalize(handler)?;
    let table = ctx.machine().thread_table();
    table.set_default_uncaught_handler(Arc::new(move |rec: &ThreadRecord, m: &mut Machine| {
        let thread_arg = ending_thread(rec, m);
        let throwable = match rec.uncaught() {
            Some((_, class, msg)) => m.materialize_throwable(
                &class,
                if msg.is_empty() { None } else { Some(msg.as_str()) },
            ),
            None => Value::Ref(JRef::NULL),
        };
        // `call_method` reports a void return as this fault.
        let res = m.call_method(
            rooted,
            "uncaughtException",
            "(Ljava/lang/Thread;Ljava/lang/Throwable;)V",
            &[thread_arg, throwable],
        );
        let is_void_success = matches!(
            &res,
            Err(VmError::Java(JavaFault::IncompatibleClassChangeError { what }))
                if what.ends_with("returned void")
        );
        if !is_void_success {
            if let Err(e) = res {
                let text = format!(
                    "uncaught-exception handler for {} failed: {e}\n",
                    rec.name()
                );
                if let Some(sink) = m.get_output_sink() {
                    sink(&text);
                }
            }
        }
    }));
    Ok(None)
}

/// Route every escaped exception through `ThreadExt.dispatch`, which
/// finds the thread's own, group or default handler.
pub(crate) fn dispatch_uncaught(machine: &mut Machine) {
    let table = machine.thread_table();
    table.set_default_uncaught_handler(Arc::new(|rec: &ThreadRecord, m: &mut Machine| {
        let thread = ending_thread(rec, m);
        let throwable = match rec.uncaught() {
            Some((_, class, msg)) => {
                m.materialize_throwable(&class, (!msg.is_empty()).then_some(msg.as_str()))
            }
            None => Value::Ref(JRef::NULL),
        };
        let result = m.invoke_static(
            THREAD_EXT,
            "dispatch",
            "(Ljava/lang/Thread;Ljava/lang/Throwable;)V",
            &[thread, throwable],
        );
        if let (Err(e), Some(sink)) = (result, m.get_output_sink()) {
            sink(&format!("uncaught-exception handler for {} failed: {e}\n", rec.name()));
        }
    }));
}

fn group_name_of(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv(ctx, args, "Thread.getThreadGroup")?;
    let rec = rec_of(ctx, recv, "Thread.getThreadGroup")?;
    Ok(Some(str_value(ctx, &rec.group())?))
}

fn uncaught_exception_hook(_args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(None)
}

fn wrapper_i64(args: &[Value], i: usize, what: &str) -> Result<i64, JavaFault> {
    match args.get(i) {
        Some(Value::Long(v)) => Ok(*v),
        Some(other) => Err(crate::collections::icce(format!(
            "{what}: expected a long, got {other:?}"
        ))),
        None => Err(crate::collections::icce(format!("{what}: missing argument"))),
    }
}

pub fn register(reg: &mut NativeRegistry) {
    let t = THREAD;
    reg.register(t, "<init>", "()V", ctor_empty);
    reg.register(t, "<init>", "(Ljava/lang/Runnable;)V", ctor_runnable);
    reg.register(t, "<init>", "(Ljava/lang/String;)V", ctor_name);
    reg.register(
        t,
        "<init>",
        "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;Ljava/lang/String;)V",
        ctor_group_runnable_name,
    );
    reg.register(t, "<init>", "(Ljava/lang/ThreadGroup;Ljava/lang/String;)V", ctor_group_name);
    reg.register(t, "<init>", "(Ljava/lang/Runnable;Ljava/lang/String;)V", ctor_runnable_name);
    reg.register(t, "<init>", "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;)V", ctor_group_runnable);
    reg.register(
        t,
        "<init>",
        "(Ljava/lang/ThreadGroup;Ljava/lang/Runnable;Ljava/lang/String;J)V",
        ctor_group_runnable_name,
    );
    reg.register(THREAD_EXT, "groupName", "(Ljava/lang/Thread;)Ljava/lang/String;", group_name_of);
    reg.register(THREAD_EXT, "started", "()[Ljava/lang/Thread;", started);
    reg.register(t, "start", "()V", thread_start);
    reg.register(t, "start0", "()V", thread_start);
    // `run` is bytecode; see `class_bytes`.
    reg.register(t, "join", "()V", thread_join_untimed);
    reg.register(t, "join", "(J)V", thread_join_t);
    reg.register(t, "sleep", "(J)V", thread_sleep);
    reg.register(t, "interrupt", "()V", thread_interrupt);
    reg.register(t, "isInterrupted", "()Z", thread_is_interrupted);
    reg.register(t, "interrupted", "()Z", thread_interrupted_static);
    reg.register(t, "setDaemon", "(Z)V", thread_set_daemon);
    reg.register(t, "isDaemon", "()Z", thread_is_daemon);
    reg.register(t, "setName", "(Ljava/lang/String;)V", thread_set_name);
    reg.register(t, "getName", "()Ljava/lang/String;", thread_get_name);
    reg.register(t, "getId", "()J", thread_get_id);
    reg.register(t, "getState", "()Ljava/lang/String;", thread_get_state);
    reg.register(t, "currentThread", "()Ljava/lang/Thread;", thread_current);
    reg.register(t, "yield", "()V", thread_yield);
    reg.register(t, "holdsLock", "(Ljava/lang/Object;)Z", thread_holds_lock);
    reg.register(
        t,
        "setDefaultUncaughtExceptionHandler",
        "(Ljava/lang/Thread;)V",
        set_default_uncaught,
    );
    reg.register(
        t,
        "uncaughtException",
        "(Ljava/lang/Thread;Ljava/lang/Throwable;)V",
        uncaught_exception_hook,
    );
}
