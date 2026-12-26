//! Tests with several real threads started through `Thread.start`. Every wait is bounded, so a
//! regression fails instead of hanging.

#![allow(dead_code)]
#![allow(unused_imports)]

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, mpsc};
use std::time::{Duration, Instant};

use bdj_vm::{ClassLoader, Machine, MapClassLoader, Value};
mod common;
use common::{Assembler, Field, Method};

const ALOAD_0: u8 = 0x2a;
const ALOAD_1: u8 = 0x2b;
const ALOAD_2: u8 = 0x2c;
const ASTORE_1: u8 = 0x4c;
const ASTORE_2: u8 = 0x4d;
const ICONST_0: u8 = 0x03;
const ICONST_1: u8 = 0x04;
const IRETURN: u8 = 0xac;
const RETURN: u8 = 0xb1;
const ARETURN: u8 = 0xb0;
const DUP: u8 = 0x59;
const POP: u8 = 0x57;
const NEW: u8 = 0xbb;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESTATIC: u8 = 0xb8;
const GETSTATIC: u8 = 0xb2;
const PUTSTATIC: u8 = 0xb3;
const IF_ACMPNE: u8 = 0xa6;
const IF_ICMPLT: u8 = 0xa1;
const GOTO: u8 = 0xa7;
const ATHROW: u8 = 0xbf;
const LDC2_W: u8 = 0x14;
const LDC_W: u8 = 0x13;

const ACC_PUBLIC: u16 = 0x0001;
const ACC_STATIC: u16 = 0x0008;
const ACC_NATIVE: u16 = 0x0100;

const ILOAD_1: u8 = 0x1b;
const ISTORE_1: u8 = 0x3c;
const IADD: u8 = 0x60;
const IFEQ: u8 = 0x99;
const IF_ICMPGE: u8 = 0xa2;

const ICONST_M1: u8 = 0x02;
const ILOAD_0: u8 = 0x1a;
const ILOAD_2: u8 = 0x1c;
const ISTORE_2: u8 = 0x3d;
const IFNE: u8 = 0x9a;
const IF_ICMPGT: u8 = 0xa3;
const IF_ICMPLE: u8 = 0xa4;

/// Bytecode builder with labels and forward branches. Offsets are relative to the branch opcode.
struct Code {
    bytes: Vec<u8>,
    labels: std::collections::HashMap<String, usize>,
    patches: Vec<(usize, String)>,
}

impl Code {
    fn new() -> Self {
        Code {
            bytes: Vec::new(),
            labels: std::collections::HashMap::new(),
            patches: Vec::new(),
        }
        }
    fn pc(&self) -> usize {
        self.bytes.len()
    }
    fn op(&mut self, o: u8) {
        self.bytes.push(o);
    }
    fn op1(&mut self, o: u8, v: u8) {
        self.bytes.push(o);
        self.bytes.push(v);
    }
    fn op2(&mut self, o: u8, v: u16) {
        self.bytes.push(o);
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }
    fn label(&mut self, name: &str) {
        self.labels.insert(name.to_string(), self.pc());
    }
    fn branch(&mut self, o: u8, name: &str) {
        let operand_pc = self.pc() + 1;
        self.bytes.push(o);
        self.bytes.extend_from_slice(&[0, 0]);
        self.patches.push((operand_pc, name.to_string()));
    }
    fn patch(self) -> Vec<u8> {
        let mut bytes = self.bytes;
        for (operand_pc, name) in &self.patches {
            let operand_pc = *operand_pc;
            let target = *self.labels.get(name.as_str()).unwrap_or_else(|| {
                panic!("undefined label {name}")
            });
            let opcode_pc = operand_pc - 1;
            let offset = (target as i64 - opcode_pc as i64) as i16;
            bytes[operand_pc..operand_pc + 2].copy_from_slice(&offset.to_be_bytes());
        }
        bytes
    }
}

fn mref(a: &mut Assembler, cls: &str, name: &str, desc: &str) -> u16 {
    let c = a.class(cls);
    let n = a.name_and_type(name, desc);
    a.methodref(c, n)
}

/// The test thread is attached, because `currentThread` fails on an unattached host thread.
fn mt_machine(extra: Vec<(&'static str, Vec<u8>)>) -> Machine {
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

fn as_ref(v: Option<&Value>, what: &str) -> bdj_vm::mem::JRef {
    match v {
        Some(Value::Ref(r)) => *r,
        other => panic!("expected a {what} reference, got {other:?}"),
    }
}

fn as_long(v: Option<&Value>, what: &str) -> i64 {
    match v {
        Some(Value::Long(n)) => *n,
        other => panic!("expected a {what} long, got {other:?}"),
    }
}

fn as_int(v: Option<&Value>, what: &str) -> i32 {
    match v {
        Some(Value::Int(n)) => *n,
        other => panic!("expected a {what} int, got {other:?}"),
    }
}

fn spin_for(d: Duration) {
    let start = Instant::now();
    while start.elapsed() < d {
        std::hint::spin_loop();
    }
}

/// Stalls in `find_class`, which runs outside every lock, to widen the window in which two threads
/// miss the same class.
struct SlowLoader {
    inner: MapClassLoader,
    delay: Duration,
}

impl ClassLoader for SlowLoader {
    fn find_class(&self, name: &str) -> Option<Vec<u8>> {
        std::thread::sleep(self.delay);
        self.inner.find_class(name)
    }
}

fn race_class_bytes(name: &str) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class(name);
    let v_name = a.utf8("v");
    let v_desc = a.utf8("I");
    let field = Field {
        access: ACC_STATIC,
        name_idx: v_name,
        desc_idx: v_desc,
    };
    a.build(this, None, ACC_PUBLIC, &[field], &[])
}

#[test]
fn concurrent_class_load_identity_through_fork_seam() {
    const ROUNDS: usize = 60;
    const WATCHDOG: Duration = Duration::from_secs(10);
    let name = "exec/Race";
    let bytes = race_class_bytes(name);
    let staggers = [
        Duration::ZERO,
        Duration::from_micros(250),
        Duration::from_micros(500),
        Duration::from_millis(1),
        Duration::from_micros(1500),
        Duration::from_millis(2),
        Duration::from_micros(2500),
        Duration::from_millis(3),
    ];
    let sentinel = 0x00C0_FFEEu32 as i32;

    for round in 0..ROUNDS {
        let parent = Machine::new(Box::new(SlowLoader {
            inner: {
                let mut l = MapClassLoader::new();
                l.insert(name.to_string(), bytes.clone());
                l
            },
            delay: Duration::from_millis(3),
        }));
        let parts_a = parent.fork_parts();
        let parts_b = parent.fork_parts();
        drop(parent);

        let stagger = staggers[round % staggers.len()];
        let barrier = Arc::new(Barrier::new(2));
        let (tx, rx) = mpsc::channel();
        type Msg = (usize, usize, String);

        let workers: Vec<_> = [(parts_a, 0usize), (parts_b, 1usize)]
            .into_iter()
            .map(|(parts, side)| {
                let barrier = Arc::clone(&barrier);
                let tx = tx.clone();
                let name = name.to_string();
                std::thread::spawn(move || {
                    let mut m = Machine::from_parts(parts);
                    barrier.wait();
                    if side == 1 {
                        spin_for(stagger);
                    }
                    let entry = match m.load_class(&name) {
                        Ok(e) => e,
                        Err(e) => {
                            let _ = tx.send((side, 0, format!("load fault: {e:?}")));
                            return;
                        }
                    };
                    let ptr = Arc::as_ptr(&entry) as usize;
                    barrier.wait();
                    if side == 0 {
                        entry.statics.lock().unwrap()[0] = Value::Int(sentinel);
                    }
                    barrier.wait();
                    let verdict = if side == 1 {
                        let v = entry.statics.lock().unwrap()[0].clone();
                        if matches!(v, Value::Int(s) if s == sentinel) {
                            "ok".to_string()
                        } else {
                            format!("statics diverged: reader sees {v:?}")
                        }
                    } else {
                        "ok".to_string()
                    };
                    let _ = tx.send((side, ptr, verdict));
                })
            })
            .collect();
        drop(tx);

        let mut reports: [Option<Msg>; 2] = [None, None];
        for _ in 0..2 {
            match rx.recv_timeout(WATCHDOG) {
                Ok((side, ptr, verdict)) => {
                    assert!(reports[side].is_none(), "duplicate report side {side}");
                    reports[side] = Some((side, ptr, verdict));
                }
                Err(_) => panic!(
                    "class-load identity round {round} stalled (watchdog fired, stagger {stagger:?})"
                ),
            }
        }
        for w in workers {
            w.join().expect("worker panics propagate");
        }
        let [r0, r1] = reports;
        let (s0, p0, v0) = r0.expect("side 0 reported");
        let (s1, p1, v1) = r1.expect("side 1 reported");
        assert_eq!((s0, s1), (0, 1));
        assert_eq!(p0, p1, "round {round}: Arc::ptr_eq failed (stagger {stagger:?})");
        assert_eq!(v0, "ok", "round {round} side 0: {v0}");
        assert_eq!(v1, "ok", "round {round} side 1: {v1}");
    }
}

fn object_ctor(a: &mut Assembler) -> Method {
    let obj_init = mref(a, "java/lang/Object", "<init>", "()V");
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op2(INVOKESPECIAL, obj_init);
    c.op(RETURN);
    Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, c.patch())
}

fn spawn_method(a: &mut Assembler, method_name: &str, runnable: &str) -> Method {
    let r = a.class(runnable);
    let r_init = mref(a, runnable, "<init>", "()V");
    let thread = a.class("java/lang/Thread");
    let t_init = mref(a, "java/lang/Thread", "<init>", "(Ljava/lang/Runnable;)V");
    let start = mref(a, "java/lang/Thread", "start", "()V");
    let mut c = Code::new();
    c.op2(NEW, r);
    c.op(DUP);
    c.op2(INVOKESPECIAL, r_init);
    c.op(ASTORE_1);
    c.op2(NEW, thread);
    c.op(DUP);
    c.op(ALOAD_1);
    c.op2(INVOKESPECIAL, t_init);
    c.op(ASTORE_2);
    c.op(ALOAD_2);
    c.op2(INVOKEVIRTUAL, start);
    c.op(ALOAD_2);
    c.op(ARETURN);
    Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8(method_name),
        a.utf8("()Ljava/lang/Thread;"),
        3,
        3,
        c.patch(),
    )
}

fn stw_surface_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/TSurface");
    let obj = a.class("java/lang/Object");
    let methods = vec![
        spawn_method(&mut a, "spawnSpinner", "exec/Spinner"),
        spawn_method(&mut a, "spawnSleeper", "exec/Sleeper"),
        spawn_method(&mut a, "spawnAllocator", "exec/Allocator"),
        spawn_method(&mut a, "spawnChurner", "exec/Churner"),
        spawn_method(&mut a, "spawnChild", "exec/Trivial"),
    ];
    a.build(this, Some(obj), ACC_PUBLIC, &[], &methods)
}

fn spinner_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Spinner");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let interrupted = mref(&mut a, "java/lang/Thread", "interrupted", "()Z");
    let mut c = Code::new();
    c.label("loop");
    c.op2(INVOKESTATIC, interrupted);
    c.branch(IFEQ, "loop");
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 1, 1, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn sleeper_bytes(ms: i64) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Sleeper");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let l = a.long(ms);
    let sleep = mref(&mut a, "java/lang/Thread", "sleep", "(J)V");
    let mut c = Code::new();
    c.op2(LDC2_W, l);
    c.op2(INVOKESTATIC, sleep);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 1, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn allocator_bytes(iters: i32) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Allocator");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
    let n_idx = a.integer(iters);
    let mut c = Code::new();
    c.op(ICONST_0);
    c.op(ISTORE_1);
    c.label("loop");
    c.op(ILOAD_1);
    c.op2(LDC_W, n_idx);
    c.branch(IF_ICMPGE, "end");
    c.op2(NEW, obj);
    c.op(DUP);
    c.op2(INVOKESPECIAL, obj_init);
    c.op(POP);
    c.op(ILOAD_1);
    c.op(ICONST_1);
    c.op(IADD);
    c.op(ISTORE_1);
    c.branch(GOTO, "loop");
    c.label("end");
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 2, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn churner_bytes(spawns: i32, gap_ms: i64) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Churner");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let spawn_child = mref(&mut a, "exec/TSurface", "spawnChild", "()Ljava/lang/Thread;");
    let gap = a.long(gap_ms);
    let sleep = mref(&mut a, "java/lang/Thread", "sleep", "(J)V");
    let n_idx = a.integer(spawns);
    let mut c = Code::new();
    c.op(ICONST_0);
    c.op(ISTORE_1);
    c.label("loop");
    c.op(ILOAD_1);
    c.op2(LDC_W, n_idx);
    c.branch(IF_ICMPGE, "end");
    c.op2(INVOKESTATIC, spawn_child);
    c.op(POP);
    c.op2(LDC2_W, gap);
    c.op2(INVOKESTATIC, sleep);
    c.op(ILOAD_1);
    c.op(ICONST_1);
    c.op(IADD);
    c.op(ISTORE_1);
    c.branch(GOTO, "loop");
    c.label("end");
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 2, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn trivial_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Trivial");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let mut c = Code::new();
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 0, 1, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn thread_id(m: &mut Machine, t: bdj_vm::mem::JRef) -> u64 {
    match m.call_method(t, "getId", "()J", &[]).expect("getId") {
        Value::Long(n) => n as u64,
        other => panic!("expected a long id, got {other:?}"),
    }
}

#[test]
fn stw_host_round_parks_runners_and_releases() {
    const SPINNERS: usize = 3;
    let mut m = mt_machine(vec![
        ("exec/TSurface", stw_surface_bytes()),
        ("exec/Spinner", spinner_bytes()),
    ]);
    // The test runs its own GC rounds.
    m.set_collect_always(false);
    let gate = m.stw_gate();

    let mut threads = Vec::with_capacity(SPINNERS);
    for _ in 0..SPINNERS {
        let v = m
            .invoke_static(
                "exec/TSurface",
                "spawnSpinner",
                "()Ljava/lang/Thread;",
                &[],
            )
            .expect("spawnSpinner");
        threads.push(as_ref(v.as_ref(), "Thread"));
    }

    let join_deadline = Instant::now() + Duration::from_secs(5);
    while gate.present_count() < SPINNERS + 1 && Instant::now() < join_deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        gate.present_count(),
        SPINNERS + 1,
        "the spinners did not join the session"
    );

    assert!(
        gate.request(),
        "the host round did not make the request transition"
    );
    let mut max_parked = 0usize;
    let round_deadline = Instant::now() + Duration::from_secs(10);
    while gate.parked_count() + gate.blocked_count() < gate.present_count() - 1
        && Instant::now() < round_deadline
    {
        max_parked = max_parked.max(gate.parked_count());
        std::thread::sleep(Duration::from_millis(1));
    }
    max_parked = max_parked.max(gate.parked_count());
    gate.release();
    assert!(
        max_parked >= 1,
        "no spinner parked during the round (max_parked={max_parked})"
    );

    for &t in &threads {
        let id = thread_id(&mut m, t);
        m.thread_table()
            .get(bdj_vm::thread::ThreadId(id))
            .expect("the spinner record")
            .interrupt();
    }
    let drain_deadline = Instant::now() + Duration::from_secs(10);
    while m.thread_accounting().live > 1 && Instant::now() < drain_deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        m.thread_accounting().live,
        1,
        "the spinners did not terminate after interrupt"
    );
    assert_eq!(gate.parked_count(), 0, "the gate did not drain");
}

#[test]
fn stw_round_completes_over_a_blocked_sleeper_end_to_end() {
    let mut m = mt_machine(vec![
        ("exec/TSurface", stw_surface_bytes()),
        ("exec/Sleeper", sleeper_bytes(5_000)),
    ]);
    // The test runs its own GC rounds.
    m.set_collect_always(false);
    let gate = m.stw_gate();
    let v = m
        .invoke_static(
            "exec/TSurface",
            "spawnSleeper",
            "()Ljava/lang/Thread;",
            &[],
        )
        .expect("spawnSleeper");
    let sleeper = as_ref(v.as_ref(), "Thread");

    let join_deadline = Instant::now() + Duration::from_secs(5);
    while !(gate.present_count() >= 2 && gate.blocked_count() >= 1)
        && Instant::now() < join_deadline
    {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(gate.present_count() >= 2, "the sleeper did not join");
    assert!(gate.blocked_count() >= 1, "the sleeper did not block");

    assert!(
        gate.request(),
        "the round did not make the request transition"
    );
    let mut satisfied = false;
    let round_deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < round_deadline {
        if gate.parked_count() + gate.blocked_count() >= gate.present_count() - 1 {
            satisfied = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    gate.release();
    assert!(
        satisfied,
        "the round did not complete over the blocked sleeper (watchdog fired)"
    );

    let id = thread_id(&mut m, sleeper);
    m.thread_table()
        .get(bdj_vm::thread::ThreadId(id))
        .expect("the sleeper record")
        .interrupt();
    let drain_deadline = Instant::now() + Duration::from_secs(10);
    while m.thread_accounting().live > 1 && Instant::now() < drain_deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        m.thread_accounting().live,
        1,
        "the sleeper did not terminate after interrupt"
    );
}

#[test]
fn stw_rounds_complete_over_spawn_exit_churn_end_to_end() {
    const ROUNDS: usize = 4;
    let mut m = mt_machine(vec![
        ("exec/TSurface", stw_surface_bytes()),
        ("exec/Churner", churner_bytes(4, 5)),
        ("exec/Trivial", trivial_bytes()),
    ]);
    // The test runs its own GC rounds.
    m.set_collect_always(false);
    let gate = m.stw_gate();
    let v = m
        .invoke_static(
            "exec/TSurface",
            "spawnChurner",
            "()Ljava/lang/Thread;",
            &[],
        )
        .expect("spawnChurner");
    let churner = as_ref(v.as_ref(), "Thread");

    let join_deadline = Instant::now() + Duration::from_secs(5);
    while gate.present_count() < 2 && Instant::now() < join_deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(gate.present_count() >= 2, "the churner did not join");

    for round in 0..ROUNDS {
        assert!(
            gate.request(),
            "round {round}: the request transition did not fire"
        );
        let mut satisfied = false;
        let round_deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < round_deadline {
            if gate.parked_count() + gate.blocked_count() >= gate.present_count() - 1 {
                satisfied = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        gate.release();
        assert!(
            satisfied,
            "round {round} did not complete over the spawn-and-exit churn (watchdog fired)"
        );
    }

    let _ = churner;
    let drain_deadline = Instant::now() + Duration::from_secs(10);
    while m.thread_accounting().live > 1 && Instant::now() < drain_deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        m.thread_accounting().live,
        1,
        "the churn threads did not terminate"
    );
}

#[test]
fn thread_surface_start_join_ordering() {
    let mut m = mt_machine(vec![
        ("exec/TSurface", stw_surface_bytes()),
        ("exec/Sleeper", sleeper_bytes(100)),
    ]);
    let v = m
        .invoke_static(
            "exec/TSurface",
            "spawnSleeper",
            "()Ljava/lang/Thread;",
            &[],
        )
        .expect("spawnSleeper");
    let t = as_ref(v.as_ref(), "Thread");

    let start = Instant::now();
    m.call_method(t, "join", "()V", &[]).expect("join");
    let elapsed = start.elapsed();
    assert!(
        elapsed >= Duration::from_millis(40),
        "join returned before the target ran to completion: {elapsed:?}"
    );

    let start2 = Instant::now();
    m.call_method(t, "join", "()V", &[]).expect("join again");
    assert!(
        start2.elapsed() < Duration::from_millis(40),
        "join on a terminated thread was not immediate: {:?}",
        start2.elapsed()
    );

    let drain_deadline = Instant::now() + Duration::from_secs(10);
    while m.thread_accounting().live > 1 && Instant::now() < drain_deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        m.thread_accounting().live,
        1,
        "the sleeper did not terminate after join"
    );
}

fn statics_of(m: &mut Machine, class: &str) -> Vec<Value> {
    m.load_class(class)
        .expect(class)
        .statics
        .lock()
        .unwrap()
        .clone()
}

fn static_int(m: &mut Machine, class: &str, k: usize) -> i32 {
    match statics_of(m, class).get(k) {
        Some(Value::Int(n)) => *n,
        other => panic!("{class} static {k}: expected an int, got {other:?}"),
    }
}

fn spawn_daemon_method(a: &mut Assembler, method_name: &str, runnable: &str) -> Method {
    let r = a.class(runnable);
    let r_init = mref(a, runnable, "<init>", "()V");
    let thread = a.class("java/lang/Thread");
    let t_init = mref(a, "java/lang/Thread", "<init>", "(Ljava/lang/Runnable;)V");
    let set_daemon = mref(a, "java/lang/Thread", "setDaemon", "(Z)V");
    let start = mref(a, "java/lang/Thread", "start", "()V");
    let mut c = Code::new();
    c.op2(NEW, r);
    c.op(DUP);
    c.op2(INVOKESPECIAL, r_init);
    c.op(ASTORE_1);
    c.op2(NEW, thread);
    c.op(DUP);
    c.op(ALOAD_1);
    c.op2(INVOKESPECIAL, t_init);
    c.op(ASTORE_2);
    c.op(ALOAD_2);
    c.op(ICONST_1);
    c.op2(INVOKEVIRTUAL, set_daemon);
    c.op(ALOAD_2);
    c.op2(INVOKEVIRTUAL, start);
    c.op(ALOAD_2);
    c.op(ARETURN);
    Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8(method_name),
        a.utf8("()Ljava/lang/Thread;"),
        3,
        3,
        c.patch(),
    )
}

fn count_active_method(a: &mut Assembler) -> Method {
    let active = mref(a, "java/lang/Thread", "activeCount", "()I");
    let mut c = Code::new();
    c.op2(INVOKESTATIC, active);
    c.op(IRETURN);
    Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("countActive"),
        a.utf8("()I"),
        1,
        0,
        c.patch(),
    )
}

fn wait_for_shutdown_method(a: &mut Assembler, poll_limit: i32, poll_gap_ms: i64) -> Method {
    let active = mref(a, "java/lang/Thread", "activeCount", "()I");
    let sleep = mref(a, "java/lang/Thread", "sleep", "(J)V");
    let limit = a.integer(poll_limit);
    let gap = a.long(poll_gap_ms);
    let mut c = Code::new();
    c.op(ICONST_0);
    c.op(ISTORE_1);
    c.label("loop");
    c.op2(INVOKESTATIC, active);
    c.op(ISTORE_2);
    c.op(ILOAD_2);
    c.op(ICONST_1);
    c.branch(IF_ICMPGT, "poll");
    c.op(ICONST_0);
    c.op(IRETURN);
    c.label("poll");
    c.op(ILOAD_1);
    c.op(ICONST_1);
    c.op(IADD);
    c.op(ISTORE_1);
    c.op2(LDC2_W, gap);
    c.op2(INVOKESTATIC, sleep);
    c.op(ILOAD_1);
    c.op2(LDC_W, limit);
    c.branch(IF_ICMPLE, "loop");
    c.op(ICONST_1);
    c.op(IRETURN);
    Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("waitForShutdown"),
        a.utf8("()I"),
        3,
        3,
        c.patch(),
    )
}

fn workload_surface_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Workload");
    let obj = a.class("java/lang/Object");
    let methods = vec![
        spawn_method(&mut a, "spawnSleeper", "exec/Sleeper"),
        spawn_daemon_method(&mut a, "spawnDaemonSleeper", "exec/Sleeper"),
        spawn_method(&mut a, "spawnQueueProducer", "exec/Producer"),
        spawn_daemon_method(&mut a, "spawnQueueConsumer", "exec/Consumer"),
        spawn_daemon_method(&mut a, "spawnPoisonConsumer", "exec/PoisonConsumer"),
        spawn_method(&mut a, "spawnObserver", "exec/IntObserver"),
        count_active_method(&mut a),
        wait_for_shutdown_method(&mut a, 2_000, 2),
    ];
    a.build(this, Some(obj), ACC_PUBLIC, &[], &methods)
}

/// Records the interrupt flag into statics r1 to r5 after interrupting itself, then into c1 and c2
/// after the host interrupts it.
fn int_observer_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/IntObserver");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let names = ["r1", "r2", "r3", "r4", "r5", "c1", "c2"];
    let fields: Vec<Field> = names
        .iter()
        .map(|n| Field {
            access: ACC_STATIC,
            name_idx: a.utf8(n),
            desc_idx: a.utf8("I"),
        })
        .collect();
    let current = mref(&mut a, "java/lang/Thread", "currentThread", "()Ljava/lang/Thread;");
    let interrupt = mref(&mut a, "java/lang/Thread", "interrupt", "()V");
    let is_interrupted = mref(&mut a, "java/lang/Thread", "isInterrupted", "()Z");
    let interrupted = mref(&mut a, "java/lang/Thread", "interrupted", "()Z");
    let refs: Vec<u16> = names
        .iter()
        .map(|n| {
            let nt = a.name_and_type(n, "I");
            a.fieldref(this, nt)
        })
        .collect();
    let mut c = Code::new();
    c.op2(INVOKESTATIC, current);
    c.op(ASTORE_1);
    c.op(ALOAD_1);
    c.op2(INVOKEVIRTUAL, interrupt);
    c.op(ALOAD_1);
    c.op2(INVOKEVIRTUAL, is_interrupted);
    c.op2(PUTSTATIC, refs[0]);
    c.op(ALOAD_1);
    c.op2(INVOKEVIRTUAL, is_interrupted);
    c.op2(PUTSTATIC, refs[1]);
    c.op2(INVOKESTATIC, interrupted);
    c.op2(PUTSTATIC, refs[2]);
    c.op(ALOAD_1);
    c.op2(INVOKEVIRTUAL, is_interrupted);
    c.op2(PUTSTATIC, refs[3]);
    c.op2(INVOKESTATIC, interrupted);
    c.op2(PUTSTATIC, refs[4]);
    c.op(ICONST_M1);
    c.op2(PUTSTATIC, refs[5]);
    c.label("poll");
    c.op(ALOAD_1);
    c.op2(INVOKEVIRTUAL, is_interrupted);
    c.branch(IFEQ, "poll");
    c.op2(INVOKESTATIC, interrupted);
    c.op2(PUTSTATIC, refs[5]);
    c.op(ALOAD_1);
    c.op2(INVOKEVIRTUAL, is_interrupted);
    c.op2(PUTSTATIC, refs[6]);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 2, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &fields, &[ctor, run], &[runnable], 52)
}

#[test]
fn fixture3_remainder_interrupt_flag_sticky_vs_clearing() {
    let mut m = mt_machine(vec![
        ("exec/Workload", workload_surface_bytes()),
        ("exec/IntObserver", int_observer_bytes()),
    ]);
    let v = m
        .invoke_static(
            "exec/Workload",
            "spawnObserver",
            "()Ljava/lang/Thread;",
            &[],
        )
        .expect("spawnObserver");
    let t = as_ref(v.as_ref(), "Thread");

    // Interrupt only after phase 1 has cleared the thread's own interrupt (c1 = -1 marks that).
    let marker_deadline = Instant::now() + Duration::from_secs(5);
    while static_int(&mut m, "exec/IntObserver", 5) != -1 && Instant::now() < marker_deadline {
        common::pause(&mut m);
    }
    assert_eq!(
        static_int(&mut m, "exec/IntObserver", 5),
        -1,
        "the observer never reached phase 2"
    );

    let id = thread_id(&mut m, t);
    m.thread_table()
        .get(bdj_vm::thread::ThreadId(id))
        .expect("the observer record")
        .interrupt();

    m.call_method(t, "join", "(J)V", &[Value::Long(5_000)]).expect("join");

    assert_eq!(static_int(&mut m, "exec/IntObserver", 0), 1, "r1: isInterrupted after the self-interrupt");
    assert_eq!(static_int(&mut m, "exec/IntObserver", 1), 1, "r2: isInterrupted must be sticky");
    assert_eq!(static_int(&mut m, "exec/IntObserver", 2), 1, "r3: interrupted() must observe and clear");
    assert_eq!(static_int(&mut m, "exec/IntObserver", 3), 0, "r4: the flag must be cleared");
    assert_eq!(static_int(&mut m, "exec/IntObserver", 4), 0, "r5: interrupted() on a clear flag");
    assert_eq!(static_int(&mut m, "exec/IntObserver", 5), 1, "c1: interrupted() must observe the host's interrupt");
    assert_eq!(static_int(&mut m, "exec/IntObserver", 6), 0, "c2: isInterrupted after the clear");

    let drain_deadline = Instant::now() + Duration::from_secs(5);
    while m.thread_accounting().live > 1 && Instant::now() < drain_deadline {
        common::pause(&mut m);
    }
    assert_eq!(m.thread_accounting().live, 1, "the observer leaked");
}

#[test]
fn fixture3_remainder_active_count_and_daemon_split() {
    let mut m = mt_machine(vec![
        ("exec/Workload", workload_surface_bytes()),
        ("exec/Sleeper", sleeper_bytes(30_000)),
    ]);
    let v = m
        .invoke_static(
            "exec/Workload",
            "spawnDaemonSleeper",
            "()Ljava/lang/Thread;",
            &[],
        )
        .expect("spawnDaemonSleeper");
    let daemon = as_ref(v.as_ref(), "Thread");
    let v = m
        .invoke_static("exec/Workload", "spawnSleeper", "()Ljava/lang/Thread;", &[])
        .expect("spawnSleeper");
    let normal = as_ref(v.as_ref(), "Thread");

    let deadline = Instant::now() + Duration::from_secs(5);
    while m.thread_accounting().live < 3 && Instant::now() < deadline {
        common::pause(&mut m);
    }
    let acct = m.thread_accounting();
    assert_eq!(acct.live, 3, "expected main + the daemon + the normal sleeper");
    assert_eq!(acct.daemons, 1, "the daemon split: one daemon");
    assert_eq!(acct.non_daemons, 2, "the daemon split: main + the normal sleeper");

    assert_eq!(
        as_int(m.call_method(daemon, "isDaemon", "()Z", &[]).ok().as_ref(), "isDaemon"),
        1,
        "the daemon sleeper must report isDaemon"
    );
    assert_eq!(
        as_int(m.call_method(normal, "isDaemon", "()Z", &[]).ok().as_ref(), "isDaemon"),
        0,
        "the plain sleeper must not report isDaemon"
    );

    let active = m
        .invoke_static("exec/Workload", "countActive", "()I", &[])
        .expect("countActive");
    assert_eq!(as_int(active.as_ref(), "activeCount"), 3, "activeCount must see all three live");

    for &t in &[daemon, normal] {
        let id = thread_id(&mut m, t);
        m.thread_table()
            .get(bdj_vm::thread::ThreadId(id))
            .expect("the sleeper record")
            .interrupt();
    }
    let drain_deadline = Instant::now() + Duration::from_secs(10);
    while m.thread_accounting().live > 1 && Instant::now() < drain_deadline {
        common::pause(&mut m);
    }
    assert_eq!(m.thread_accounting().live, 1, "the sleepers leaked");
    let active = m
        .invoke_static("exec/Workload", "countActive", "()I", &[])
        .expect("countActive");
    assert_eq!(
        as_int(active.as_ref(), "activeCount"),
        1,
        "activeCount must return to the baseline"
    );
}

// The queue has no wait/notify: the consumer polls with `Thread.yield`.

fn queue_field_refs(a: &mut Assembler) -> (u16, u16, u16) {
    let q = a.class("exec/Queue");
    let nt_head = a.name_and_type("head", "I");
    let head = a.fieldref(q, nt_head);
    let nt_consumed = a.name_and_type("consumed", "I");
    let consumed = a.fieldref(q, nt_consumed);
    let nt_stop = a.name_and_type("stop", "I");
    let stop = a.fieldref(q, nt_stop);
    (head, consumed, stop)
}

fn queue_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Queue");
    let obj = a.class("java/lang/Object");
    let i_desc = a.utf8("I");
    let fields = vec![
        Field {
            access: ACC_STATIC,
            name_idx: a.utf8("head"),
            desc_idx: i_desc,
        },
        Field {
            access: ACC_STATIC,
            name_idx: a.utf8("consumed"),
            desc_idx: i_desc,
        },
        Field {
            access: ACC_STATIC,
            name_idx: a.utf8("stop"),
            desc_idx: i_desc,
        },
    ];
    let (head_ref, _, stop_ref) = queue_field_refs(&mut a);
    let mut c = Code::new();
    c.op(ILOAD_0);
    c.op2(PUTSTATIC, head_ref);
    c.op(ICONST_1);
    c.op2(PUTSTATIC, stop_ref);
    c.op(RETURN);
    let prime = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("prime"),
        a.utf8("(I)V"),
        1,
        1,
        c.patch(),
    );
    a.build(this, Some(obj), ACC_PUBLIC, &fields, &[prime])
}

fn producer_bytes(items: i32, gap_ms: i64) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Producer");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let (head_ref, _, stop_ref) = queue_field_refs(&mut a);
    let sleep = mref(&mut a, "java/lang/Thread", "sleep", "(J)V");
    let n = a.integer(items);
    let gap = a.long(gap_ms);
    let mut c = Code::new();
    c.op(ICONST_0);
    c.op(ISTORE_1);
    c.label("loop");
    c.op(ILOAD_1);
    c.op2(LDC_W, n);
    c.branch(IF_ICMPGE, "end");
    c.op2(GETSTATIC, head_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, head_ref);
    c.op2(LDC2_W, gap);
    c.op2(INVOKESTATIC, sleep);
    c.op(ILOAD_1);
    c.op(ICONST_1);
    c.op(IADD);
    c.op(ISTORE_1);
    c.branch(GOTO, "loop");
    c.label("end");
    c.op(ICONST_1);
    c.op2(PUTSTATIC, stop_ref);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 2, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn consumer_loop_code(a: &mut Assembler, head_ref: u16, consumed_ref: u16, stop_ref: u16, poison: bool) -> Code {
    let yield_m = mref(a, "java/lang/Thread", "yield", "()V");
    let mut c = Code::new();
    c.label("top");
    c.op2(GETSTATIC, stop_ref);
    c.branch(IFNE, "check");
    c.branch(GOTO, "body");
    c.label("check");
    c.op2(GETSTATIC, consumed_ref);
    c.op2(GETSTATIC, head_ref);
    c.branch(IF_ICMPGE, "done");
    c.label("body");
    c.op2(GETSTATIC, consumed_ref);
    c.op2(GETSTATIC, head_ref);
    c.branch(IF_ICMPGE, "idle");
    c.op2(GETSTATIC, consumed_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, consumed_ref);
    c.branch(GOTO, "top");
    c.label("idle");
    c.op2(INVOKESTATIC, yield_m);
    c.branch(GOTO, "top");
    c.label("done");
    if poison {
        let rt = a.class("java/lang/RuntimeException");
        let rt_init = mref(a, "java/lang/RuntimeException", "<init>", "(Ljava/lang/String;)V");
        let pm = a.utf8("poison");
        let msg = a.add_string(pm);
        c.op2(NEW, rt);
        c.op(DUP);
        c.op2(LDC_W, msg);
        c.op2(INVOKESPECIAL, rt_init);
        c.op(ATHROW);
    }
    c.op(RETURN);
    c
}

fn consumer_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Consumer");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let (head_ref, consumed_ref, stop_ref) = queue_field_refs(&mut a);
    let c = consumer_loop_code(&mut a, head_ref, consumed_ref, stop_ref, false);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 1, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn poison_consumer_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/PoisonConsumer");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let (head_ref, consumed_ref, stop_ref) = queue_field_refs(&mut a);
    let c = consumer_loop_code(&mut a, head_ref, consumed_ref, stop_ref, true);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 3, 1, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

#[test]
fn fixture4_bdj_queue_shape_daemon_consumer_shutdown() {
    const ITEMS: i32 = 20;
    let mut m = mt_machine(vec![
        ("exec/Workload", workload_surface_bytes()),
        ("exec/Queue", queue_bytes()),
        ("exec/Producer", producer_bytes(ITEMS, 2)),
        ("exec/Consumer", consumer_bytes()),
    ]);
    let v = m
        .invoke_static(
            "exec/Workload",
            "spawnQueueConsumer",
            "()Ljava/lang/Thread;",
            &[],
        )
        .expect("spawnQueueConsumer");
    let consumer = as_ref(v.as_ref(), "Thread");
    let v = m
        .invoke_static(
            "exec/Workload",
            "spawnQueueProducer",
            "()Ljava/lang/Thread;",
            &[],
        )
        .expect("spawnQueueProducer");
    let producer = as_ref(v.as_ref(), "Thread");

    let deadline = Instant::now() + Duration::from_secs(5);
    while m.thread_accounting().live < 3 && Instant::now() < deadline {
        common::pause(&mut m);
    }
    assert_eq!(m.thread_accounting().live, 3, "the queue threads did not join");

    let v = m
        .invoke_static("exec/Workload", "waitForShutdown", "()I", &[])
        .expect("waitForShutdown");
    assert_eq!(
        as_int(v.as_ref(), "waitForShutdown"),
        0,
        "the shutdown was not observed within the poll budget"
    );

    // Checked before the joins, which would hide a wait that returns early.
    assert_eq!(m.thread_accounting().live, 1, "the wait returned with queue threads alive");
    assert_eq!(static_int(&mut m, "exec/Queue", 0), ITEMS, "head");
    assert_eq!(
        static_int(&mut m, "exec/Queue", 1),
        ITEMS,
        "consumed must equal head: a clean drain"
    );
    assert_eq!(static_int(&mut m, "exec/Queue", 2), 1, "the termination sentinel");

    m.call_method(consumer, "join", "(J)V", &[Value::Long(5_000)])
        .expect("join consumer");
    m.call_method(producer, "join", "(J)V", &[Value::Long(5_000)])
        .expect("join producer");
}

#[test]
fn fixture4_bdj_queue_shape_poisoned_consumer_uncaught() {
    const ITEMS: i32 = 5;
    let mut m = mt_machine(vec![
        ("exec/Workload", workload_surface_bytes()),
        ("exec/Queue", queue_bytes()),
        ("exec/PoisonConsumer", poison_consumer_bytes()),
    ]);
    m.invoke_static("exec/Queue", "prime", "(I)V", &[Value::Int(ITEMS)])
        .expect("prime");
    let v = m
        .invoke_static(
            "exec/Workload",
            "spawnPoisonConsumer",
            "()Ljava/lang/Thread;",
            &[],
        )
        .expect("spawnPoisonConsumer");
    let t = as_ref(v.as_ref(), "Thread");
    let id = thread_id(&mut m, t);
    let rec = m
        .thread_table()
        .get(bdj_vm::thread::ThreadId(id))
        .expect("the record");

    m.call_method(t, "join", "(J)V", &[Value::Long(5_000)]).expect("join");

    let triple = rec
        .uncaught()
        .expect("the poisoned consumer's escape must be recorded");
    assert_eq!(
        triple.1, "java/lang/RuntimeException",
        "the recorded class: {triple:?}"
    );

    assert_eq!(static_int(&mut m, "exec/Queue", 1), ITEMS, "consumed");

    let drain_deadline = Instant::now() + Duration::from_secs(10);
    while m.thread_accounting().live > 1 && Instant::now() < drain_deadline {
        common::pause(&mut m);
    }
    assert_eq!(m.thread_accounting().live, 1, "the poisoned consumer leaked");
}

#[test]
fn fixture5_gc_during_threads_soak() {
    const ALLOCATORS: usize = 3;
    const WATCHDOG: Duration = Duration::from_secs(60);
    let mut m = mt_machine(vec![
        ("exec/TSurface", stw_surface_bytes()),
        ("exec/Allocator", allocator_bytes(300_000)),
        ("exec/Churner", churner_bytes(6, 3)),
        ("exec/Trivial", trivial_bytes()),
    ]);
    let gate = m.stw_gate();
    for _ in 0..ALLOCATORS {
        m.invoke_static("exec/TSurface", "spawnAllocator", "()Ljava/lang/Thread;", &[])
            .expect("spawnAllocator");
    }
    m.invoke_static("exec/TSurface", "spawnChurner", "()Ljava/lang/Thread;", &[])
        .expect("spawnChurner");

    // The test thread is a session member, so it registers as blocked while it sleeps. Otherwise a
    // round started by a worker would wait for it.
    let deadline = Instant::now() + WATCHDOG;
    while m.thread_accounting().live > 1 && Instant::now() < deadline {
        let block = gate.begin_block();
        common::pause(&mut m);
        drop(block);
    }
    assert_eq!(
        m.thread_accounting().live,
        1,
        "the soak did not complete under the watchdog"
    );

    let snap = m.memory().snapshot();
    assert!(
        snap.gc_count > 0,
        "no pressure-driven GC round fired during the soak"
    );
    assert!(
        snap.bytes_in_use <= snap.peak_bytes_in_use,
        "bytes_in_use ({}) above its own peak ({})",
        snap.bytes_in_use,
        snap.peak_bytes_in_use
    );
    assert!(
        snap.bytes_in_use < 32 * 1024 * 1024,
        "heap sanity: {} bytes still in use after the soak's drain",
        snap.bytes_in_use
    );

    assert_eq!(gate.present_count(), 1, "the session did not drain");
    assert_eq!(gate.parked_count(), 0, "parked members leaked");
    assert!(!gate.requested(), "the gate is still requested");
}

const FAIR_TICKS: i32 = 40;

fn fair_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Fair");
    let obj = a.class("java/lang/Object");
    let desc_idx = a.utf8("I");
    let fields: Vec<Field> = ["stop", "a", "b"]
        .map(|n| Field { access: ACC_PUBLIC | ACC_STATIC, name_idx: a.utf8(n), desc_idx })
        .into();
    let methods = vec![
        spawn_method(&mut a, "yielder", "exec/FairYield"),
        spawn_method(&mut a, "looper", "exec/FairLoop"),
        spawn_method(&mut a, "sleeperA", "exec/FairSleepA"),
        spawn_method(&mut a, "sleeperB", "exec/FairSleepB"),
    ];
    a.build(this, Some(obj), ACC_PUBLIC, &fields, &methods)
}

fn fair_field(a: &mut Assembler, name: &str) -> u16 {
    let c = a.class("exec/Fair");
    let n = a.name_and_type(name, "I");
    a.fieldref(c, n)
}

fn fair_runnable(name: &str, body: impl FnOnce(&mut Assembler, &mut Code)) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class(name);
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let mut c = Code::new();
    body(&mut a, &mut c);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 1, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn fair_busy(name: &str, yields: bool) -> Vec<u8> {
    fair_runnable(name, |a, c| {
        let stop = fair_field(a, "stop");
        let yield_now = mref(a, "java/lang/Thread", "yield", "()V");
        c.label("loop");
        if yields {
            c.op2(INVOKESTATIC, yield_now);
        }
        c.op2(GETSTATIC, stop);
        c.branch(IFEQ, "loop");
    })
}

fn fair_sleeper(name: &str, counter: &str) -> Vec<u8> {
    fair_runnable(name, |a, c| {
        let ticks = fair_field(a, counter);
        let sleep = mref(a, "java/lang/Thread", "sleep", "(J)V");
        let one = a.long(1);
        let limit = a.integer(FAIR_TICKS);
        c.label("loop");
        c.op2(LDC2_W, one);
        c.op2(INVOKESTATIC, sleep);
        c.op2(GETSTATIC, ticks);
        c.op(ICONST_1);
        c.op(IADD);
        c.op2(PUTSTATIC, ticks);
        c.op2(GETSTATIC, ticks);
        c.op2(LDC_W, limit);
        c.branch(IF_ICMPLT, "loop");
    })
}

/// A thread that yields forever and one in a loop without calls must not keep two sleeping threads
/// from waking up on time.
#[test]
fn busy_threads_do_not_starve_sleepers() {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut m = mt_machine(vec![
            ("exec/Fair", fair_bytes()),
            ("exec/FairYield", fair_busy("exec/FairYield", true)),
            ("exec/FairLoop", fair_busy("exec/FairLoop", false)),
            ("exec/FairSleepA", fair_sleeper("exec/FairSleepA", "a")),
            ("exec/FairSleepB", fair_sleeper("exec/FairSleepB", "b")),
        ]);
        for spawn in ["yielder", "looper", "sleeperA", "sleeperB"] {
            m.invoke_static("exec/Fair", spawn, "()Ljava/lang/Thread;", &[]).expect(spawn);
        }
        while static_int(&mut m, "exec/Fair", 1) < FAIR_TICKS || static_int(&mut m, "exec/Fair", 2) < FAIR_TICKS {
            common::pause(&mut m);
        }
        m.load_class("exec/Fair").expect("exec/Fair").statics.lock().unwrap()[0] = Value::Int(1);
        while m.thread_accounting().live > 1 {
            common::pause(&mut m);
        }
        tx.send(()).unwrap();
    });
    assert_eq!(rx.recv_timeout(Duration::from_secs(20)), Ok(()), "a thread starved");
}
