//! `java.lang.Thread` behaviour that needs at most one spawned thread: `currentThread`, sleep,
//! interrupt, `setDaemon` and uncaught exceptions.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bdj_vm::thread::ThreadState;
use bdj_vm::{Machine, MapClassLoader, Value};
mod common;
use common::{Assembler, Method};

const ALOAD_0: u8 = 0x2A;
const ALOAD_1: u8 = 0x2B;
const ALOAD_2: u8 = 0x2C;
const ASTORE_1: u8 = 0x4C;
const ASTORE_2: u8 = 0x4D;
const ICONST_0: u8 = 0x03;
const ICONST_1: u8 = 0x04;
const IRETURN: u8 = 0xAC;
const RETURN: u8 = 0xB1;
const ARETURN: u8 = 0xB0;
const DUP: u8 = 0x59;
const NEW: u8 = 0xBB;
const INVOKESPECIAL: u8 = 0xB7;
const INVOKEVIRTUAL: u8 = 0xB6;
const INVOKESTATIC: u8 = 0xB8;
const IF_ACMPNE: u8 = 0xA6;
const ATHROW: u8 = 0xBF;
const LDC2_W: u8 = 0x14;
const LDC_W: u8 = 0x13;

const ACC_PUBLIC: u16 = 0x0001;
const ACC_STATIC: u16 = 0x0008;

fn surface_machine(extra: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    for (name, core) in bdj_corelib::classes() {
        loader.insert(name, core);
    }
    for (name, bytes) in extra {
        loader.insert(name, bytes);
    }
    let mut machine = Machine::new(Box::new(loader));

    bdj_corelib::install(&mut machine);
    machine.attach_current_thread("main");
    machine
}

fn spawn_machine(run: Vec<u8>) -> Machine {
    surface_machine(vec![
        ("exec/Tsurface", tsurface_bytes()),
        ("exec/Trunnable", run),
    ])
}

fn as_ref(v: Option<&Value>, what: &str) -> bdj_vm::mem::JRef {
    match v {
        Some(Value::Ref(r)) => *r,
        other => panic!("expected a {what} reference, got {other:?}"),
    }
}

fn tsurface_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Tsurface");
    let obj = a.class("java/lang/Object");
    let thread = a.class("java/lang/Thread");
    let handler = a.class("exec/Handler");
    let ise = a.class("java/lang/IllegalThreadStateException");

    let mref = |a: &mut Assembler, cls: &str, name: &str, desc: &str| -> u16 {
        let c = a.class(cls);
        let n = a.name_and_type(name, desc);
        a.methodref(c, n)
    };

    // currentIdentity()I: two `currentThread()` calls give the same object.
    let current_identity = {
        let cur = mref(&mut a, "java/lang/Thread", "currentThread", "()Ljava/lang/Thread;");
        let mut b = Vec::new();
        b.push(INVOKESTATIC);
        b.extend_from_slice(&cur.to_be_bytes());
        b.push(ASTORE_1);
        b.push(INVOKESTATIC);
        b.extend_from_slice(&cur.to_be_bytes());
        b.push(ALOAD_1);
        b.push(IF_ACMPNE);
        // if_acmpne at pc 8 jumps to the failure arm at pc 13.
        b.extend_from_slice(&5i16.to_be_bytes());
        b.push(ICONST_1);
        b.push(IRETURN);
        b.push(ICONST_0);
        b.push(IRETURN);
        Method::java(ACC_PUBLIC | ACC_STATIC, a.utf8("currentIdentity"), a.utf8("()I"), 2, 2, b)
    };

    // daemonRejected()I: `setDaemon` after `start` must throw. Returns 1 if it did.
    let daemon_rejected = {
        let tinit = mref(&mut a, "java/lang/Thread", "<init>", "()V");
        let start = mref(&mut a, "java/lang/Thread", "start", "()V");
        let set_daemon = mref(&mut a, "java/lang/Thread", "setDaemon", "(Z)V");
        let mut b = Vec::new();
        b.push(NEW);
        b.extend_from_slice(&thread.to_be_bytes());
        b.push(DUP);
        b.push(INVOKESPECIAL);
        b.extend_from_slice(&tinit.to_be_bytes());
        b.push(ASTORE_1); // pc 7
        b.push(ALOAD_1); // pc 8
        b.push(INVOKEVIRTUAL); // pc 9-11  (start)
        b.extend_from_slice(&start.to_be_bytes());
        b.push(ALOAD_1); // pc 12
        b.push(ICONST_1); // pc 13
        b.push(INVOKEVIRTUAL); // pc 14-16 (setDaemon)
        b.extend_from_slice(&set_daemon.to_be_bytes());
        b.push(ICONST_0); // pc 17
        b.push(IRETURN); // pc 18
        b.push(ICONST_1); // pc 19, handler
        b.push(IRETURN); // pc 20
        Method::java(ACC_PUBLIC | ACC_STATIC, a.utf8("daemonRejected"), a.utf8("()I"), 2, 2, b)
            .with_exceptions(&[(0, 18, 19, ise)])
    };

    // spawnThrow(): starts a thread over `exec/Trunnable` and returns it.
    let spawn_throw = {
        let trun = a.class("exec/Trunnable");
        let trun_init = mref(&mut a, "exec/Trunnable", "<init>", "()V");
        let tinit = mref(&mut a, "java/lang/Thread", "<init>", "(Ljava/lang/Runnable;)V");
        let start = mref(&mut a, "java/lang/Thread", "start", "()V");
        let mut b = Vec::new();
        b.push(NEW);
        b.extend_from_slice(&trun.to_be_bytes());
        b.push(DUP);
        b.push(INVOKESPECIAL);
        b.extend_from_slice(&trun_init.to_be_bytes());
        b.push(ASTORE_1);
        b.push(NEW);
        b.extend_from_slice(&thread.to_be_bytes());
        b.push(DUP);
        b.push(ALOAD_1);
        b.push(INVOKESPECIAL);
        b.extend_from_slice(&tinit.to_be_bytes());
        b.push(ASTORE_2);
        b.push(ALOAD_2);
        b.push(INVOKEVIRTUAL);
        b.extend_from_slice(&start.to_be_bytes());
        b.push(ALOAD_2);
        b.push(ARETURN);
        Method::java(
            ACC_PUBLIC | ACC_STATIC,
            a.utf8("spawnThrow"),
            a.utf8("()Ljava/lang/Thread;"),
            3,
            3,
            b,
        )
    };

    let make_handler = {
        let tinit = mref(&mut a, "java/lang/Thread", "<init>", "()V");
        let mut b = Vec::new();
        b.push(NEW);
        b.extend_from_slice(&handler.to_be_bytes());
        b.push(DUP);
        b.push(INVOKESPECIAL);
        b.extend_from_slice(&tinit.to_be_bytes());
        b.push(ARETURN);
        Method::java(
            ACC_PUBLIC | ACC_STATIC,
            a.utf8("makeHandler"),
            a.utf8("()Ljava/lang/Thread;"),
            2,
            0,
            b,
        )
    };

    let install_handler = {
        let set = mref(
            &mut a,
            "java/lang/Thread",
            "setDefaultUncaughtExceptionHandler",
            "(Ljava/lang/Thread;)V",
        );
        let mut b = Vec::new();
        b.push(ALOAD_0);
        b.push(INVOKESTATIC);
        b.extend_from_slice(&set.to_be_bytes());
        b.push(RETURN);
        Method::java(
            ACC_PUBLIC | ACC_STATIC,
            a.utf8("installHandler"),
            a.utf8("(Ljava/lang/Thread;)V"),
            1,
            1,
            b,
        )
    };

    a.build(
        this,
        Some(obj),
        ACC_PUBLIC,
        &[],
        &[
            current_identity,
            daemon_rejected,
            spawn_throw,
            make_handler,
            install_handler,
        ],
    )
}

/// `uncaughtException` calls the test native `handlerCalled`.
fn handler_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Handler");
    let thread = a.class("java/lang/Thread");
    let called_nat = a.name_and_type("handlerCalled", "()V");
    let called_cls = this; // exec/Handler itself, where the native is declared
    let called = a.methodref(called_cls, called_nat);
    let mut b = Vec::new();
    b.push(INVOKESTATIC);
    b.extend_from_slice(&called.to_be_bytes());
    b.push(RETURN);
    let method = Method::java(
        ACC_PUBLIC,
        a.utf8("uncaughtException"),
        a.utf8("(Ljava/lang/Thread;Ljava/lang/Throwable;)V"),
        1,
        3,
        b,
    );
    let handler_called = Method::native(
        ACC_PUBLIC | ACC_STATIC | 0x0100,
        a.utf8("handlerCalled"),
        a.utf8("()V"),
    );
    let t_init_nat = a.name_and_type("<init>", "()V");
    let t_init = a.methodref(thread, t_init_nat);
    let mut ci = Vec::new();
    ci.push(ALOAD_0);
    ci.push(INVOKESPECIAL);
    ci.extend_from_slice(&t_init.to_be_bytes());
    ci.push(RETURN);
    let ctor = Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, ci);
    a.build_opts(this, Some(thread), ACC_PUBLIC, &[], &[ctor, method, handler_called], &[], 52)
}

fn trunnable_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Trunnable");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let rtexc = a.class("java/lang/RuntimeException");
    let rtexc_init_nat = a.name_and_type("<init>", "(Ljava/lang/String;)V");
    let rtexc_init = a.methodref(rtexc, rtexc_init_nat);
    let boom_u = a.utf8("boom");
    let boom = a.add_string(boom_u);
    let mut b = Vec::new();
    b.push(NEW);
    b.extend_from_slice(&rtexc.to_be_bytes());
    b.push(DUP);
    b.push(LDC_W);
    b.extend_from_slice(&boom.to_be_bytes());
    b.push(INVOKESPECIAL);
    b.extend_from_slice(&rtexc_init.to_be_bytes());
    b.push(ATHROW);
    b.push(RETURN); // unreachable tail
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 3, 1, b);
    let obj_init_cls = a.class("java/lang/Object");
    let obj_init_nat = a.name_and_type("<init>", "()V");
    let obj_init = a.methodref(obj_init_cls, obj_init_nat);
    let mut ci = Vec::new();
    ci.push(ALOAD_0);
    ci.push(INVOKESPECIAL);
    ci.extend_from_slice(&obj_init.to_be_bytes());
    ci.push(RETURN);
    let ctor = Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, ci);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn sleeper_bytes(millis: i64) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Trunnable");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let l = a.long(millis);
    let sleep_nat = a.name_and_type("sleep", "(J)V");
    let sleep_cls = a.class("java/lang/Thread");
    let sleep = a.methodref(sleep_cls, sleep_nat);
    let mut b = Vec::new();
    b.push(LDC2_W);
    b.extend_from_slice(&l.to_be_bytes());
    b.push(INVOKESTATIC);
    b.extend_from_slice(&sleep.to_be_bytes());
    b.push(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 1, b);
    let obj_init_cls = a.class("java/lang/Object");
    let obj_init_nat = a.name_and_type("<init>", "()V");
    let obj_init = a.methodref(obj_init_cls, obj_init_nat);
    let mut ci = Vec::new();
    ci.push(ALOAD_0);
    ci.push(INVOKESPECIAL);
    ci.extend_from_slice(&obj_init.to_be_bytes());
    ci.push(RETURN);
    let ctor = Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, ci);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

/// `run()` catches the `InterruptedException` from a very long sleep.
fn catcher_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Trunnable");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let ie = a.class("java/lang/InterruptedException");
    let l = a.long(600_000);
    let sleep_nat = a.name_and_type("sleep", "(J)V");
    let sleep_cls = a.class("java/lang/Thread");
    let sleep = a.methodref(sleep_cls, sleep_nat);
    let mut b = Vec::new();
    b.push(LDC2_W); // pc 0-2
    b.extend_from_slice(&l.to_be_bytes());
    b.push(INVOKESTATIC); // pc 3-5
    b.extend_from_slice(&sleep.to_be_bytes());
    b.push(RETURN); // pc 6
    b.push(ASTORE_1); // pc 7, handler: stash the exception
    b.push(RETURN); // pc 8
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 2, b)
        .with_exceptions(&[(3, 6, 7, ie)]);
    let obj_init_cls = a.class("java/lang/Object");
    let obj_init_nat = a.name_and_type("<init>", "()V");
    let obj_init = a.methodref(obj_init_cls, obj_init_nat);
    let mut ci = Vec::new();
    ci.push(ALOAD_0);
    ci.push(INVOKESPECIAL);
    ci.extend_from_slice(&obj_init.to_be_bytes());
    ci.push(RETURN);
    let ctor = Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, ci);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

/// `ForkParts` must be `Send` and share the thread table and collection gate. A new machine has
/// no members until a thread attaches.
#[test]
fn fork_parts_share_the_session() {
    fn assert_send<T: Send>() {}
    assert_send::<bdj_vm::interp::ForkParts>();

    let mut m = Machine::new(Box::new(MapClassLoader::new()));
    assert_eq!(
        m.stw_gate().present_count(),
        0,
        "construction is not session start"
    );
    let id = m.attach_current_thread("main");
    assert_eq!(m.stw_gate().present_count(), 1);
    // Attaching again reuses the thread and does not count it twice.
    let id2 = m.attach_current_thread("main");
    assert_eq!(id, id2);
    assert_eq!(m.stw_gate().present_count(), 1);

    let parts = m.fork_parts();
    let m2 = Machine::from_parts(parts);
    assert!(
        Arc::ptr_eq(&m.thread_table(), &m2.thread_table()),
        "the table is one"
    );

    m.detach_current_thread();
    assert_eq!(m.stw_gate().present_count(), 0);
    drop(m2);
}

#[test]
fn current_thread_identity() {
    let mut m = surface_machine(vec![("exec/Tsurface", tsurface_bytes())]);
    let v = m
        .invoke_static("exec/Tsurface", "currentIdentity", "()I", &[])
        .expect("currentIdentity");
    assert_eq!(v, Some(Value::Int(1)));
}

#[test]
fn set_daemon_after_start_rejected() {
    let mut m = surface_machine(vec![("exec/Tsurface", tsurface_bytes())]);
    let v = m
        .invoke_static("exec/Tsurface", "daemonRejected", "()I", &[])
        .expect("daemonRejected");
    assert_eq!(v, Some(Value::Int(1)));
}

#[test]
fn spawn_run_uncaught_and_join() {
    let mut m = spawn_machine(trunnable_bytes());
    let t = m
        .invoke_static("exec/Tsurface", "spawnThrow", "()Ljava/lang/Thread;", &[])
        .expect("spawnThrow");
    let t = as_ref(t.as_ref(), "Thread");

    m.call_method(t, "join", "()V", &[]).expect("join");

    let idv = m.call_method(t, "getId", "()J", &[]).expect("getId");
    let id = match idv {
        Value::Long(v) => v as u64,
        other => panic!("expected a long id, got {other:?}"),
    };
    let table = m.thread_table();
    let rec = table.get(bdj_vm::thread::ThreadId(id)).expect("the record");
    assert!(rec.is_terminated());
    assert_eq!(rec.state(), ThreadState::Terminated);
    let (name, class, _msg) = rec.uncaught().expect("the uncaught triple");
    assert_eq!(class, "java/lang/RuntimeException");
    assert!(!name.is_empty());
}

#[test]
fn sleep_timing() {
    let mut m = spawn_machine(sleeper_bytes(80));
    let v = m
        .invoke_static("exec/Tsurface", "spawnThrow", "()Ljava/lang/Thread;", &[])
        .expect("spawnThrow");
    let t = as_ref(v.as_ref(), "Thread");
    let start = Instant::now();
    m.call_method(t, "join", "()V", &[]).expect("join");
    assert!(
        start.elapsed() >= Duration::from_millis(50),
        "sleep(80) returned early: {:?}",
        start.elapsed()
    );
}

#[test]
fn interrupt_raises_and_terminates() {
    let mut m = spawn_machine(sleeper_bytes(10_000));
    let v = m
        .invoke_static("exec/Tsurface", "spawnThrow", "()Ljava/lang/Thread;", &[])
        .expect("spawnThrow");
    let t = as_ref(v.as_ref(), "Thread");
    let idv = m.call_method(t, "getId", "()J", &[]).expect("getId");
    let id = match idv {
        Value::Long(v) => v as u64,
        other => panic!("expected a long id, got {other:?}"),
    };
    let rec = m.thread_table().get(bdj_vm::thread::ThreadId(id)).expect("the record");

    std::thread::sleep(Duration::from_millis(30));
    rec.interrupt();
    // A timed join, so a lost interrupt fails the test instead of hanging it.
    let start = Instant::now();
    m.call_method(t, "join", "(J)V", &[Value::Long(3_000)]).expect("join");
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "the interrupt did not wake the sleeper within the join timeout: {elapsed:?}"
    );
    let (name, class, _msg) = rec.uncaught().expect("the uncaught triple");
    assert_eq!(class, "java/lang/InterruptedException");
    assert!(!name.is_empty());
    assert!(!rec.is_interrupted());
}

#[test]
fn interrupt_caught_leaves_nothing_uncaught() {
    let mut m = spawn_machine(catcher_bytes());
    let v = m
        .invoke_static("exec/Tsurface", "spawnThrow", "()Ljava/lang/Thread;", &[])
        .expect("spawnThrow");
    let t = as_ref(v.as_ref(), "Thread");
    let idv = m.call_method(t, "getId", "()J", &[]).expect("getId");
    let id = match idv {
        Value::Long(v) => v as u64,
        other => panic!("expected a long id, got {other:?}"),
    };
    let rec = m.thread_table().get(bdj_vm::thread::ThreadId(id)).expect("the record");

    std::thread::sleep(Duration::from_millis(30));
    rec.interrupt();
    // A timed join, so a lost interrupt fails the test instead of hanging it.
    let start = Instant::now();
    m.call_method(t, "join", "(J)V", &[Value::Long(3_000)]).expect("join");
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "the interrupt did not wake the catcher within the join timeout: {elapsed:?}"
    );
    assert!(rec.is_terminated());
    assert!(
        rec.uncaught().is_none(),
        "the caught interrupt must not be recorded: {:?}",
        rec.uncaught()
    );
    assert!(!rec.is_interrupted(), "the flag clears as the IE raises");
}

/// The default handler runs on the dying thread, before it leaves.
#[test]
fn uncaught_handler_marshal() {
    let mut m = surface_machine(vec![
        ("exec/Tsurface", tsurface_bytes()),
        ("exec/Trunnable", trunnable_bytes()),
        ("exec/Handler", handler_bytes()),
    ]);
    let called = Arc::new(AtomicBool::new(false));
    let c = Arc::clone(&called);
    m.register_native("exec/Handler", "handlerCalled", "()V", move |_a, _ctx| {
        c.store(true, Ordering::SeqCst);
        Ok(None)
    });
    let handler = m
        .invoke_static("exec/Tsurface", "makeHandler", "()Ljava/lang/Thread;", &[])
        .expect("makeHandler");
    let handler = as_ref(handler.as_ref(), "handler Thread");
    m.invoke_static(
        "exec/Tsurface",
        "installHandler",
        "(Ljava/lang/Thread;)V",
        &[Value::Ref(handler)],
    )
    .expect("installHandler");

    let v = m
        .invoke_static("exec/Tsurface", "spawnThrow", "()Ljava/lang/Thread;", &[])
        .expect("spawnThrow");
    let t = as_ref(v.as_ref(), "Thread");
    m.call_method(t, "join", "()V", &[]).expect("join");
    assert!(
        called.load(Ordering::SeqCst),
        "the handler's uncaughtException never ran"
    );
}
