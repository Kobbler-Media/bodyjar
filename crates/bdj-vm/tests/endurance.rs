//! No-leak endurance: thread churn, allocation, monitors, timers and finalizers at once.
//! `endurance_release_gate` runs for 10 minutes and is ignored by default.

#![allow(dead_code)]
#![allow(unused_imports)]

use std::time::{Duration, Instant};

use bdj_vm::{ClassLoader, Machine, MapClassLoader, Value};
mod common;
use common::{Assembler, Field, Method};

const ALOAD_0: u8 = 0x2a;
const ALOAD_1: u8 = 0x2b;
const ALOAD_2: u8 = 0x2c;
const ILOAD_2: u8 = 0x1c;
const ASTORE_1: u8 = 0x4c;
const ASTORE_2: u8 = 0x4d;
const ACONST_NULL: u8 = 0x01;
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
const GOTO: u8 = 0xa7;
const LDC2_W: u8 = 0x14;
const LDC_W: u8 = 0x13;
const ILOAD_0: u8 = 0x1a;
const ILOAD_1: u8 = 0x1b;
const ISTORE_1: u8 = 0x3c;
const ISTORE_2: u8 = 0x3d;
const IADD: u8 = 0x60;
const LADD: u8 = 0x61;
const IF_ICMPGE: u8 = 0xa2;
const MONITORENTER: u8 = 0xc2;
const MONITOREXIT: u8 = 0xc3;

const ACC_PUBLIC: u16 = 0x0001;
const ACC_STATIC: u16 = 0x0008;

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

fn endurance_machine(waves: i32, allocs: i32, hold_ms: i64) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    for (name, core) in bdj_corelib::classes() {
        loader.insert(name, core);
    }
    for (name, bytes) in [
        ("exec/Endure", endure_surface_bytes()),
        ("exec/Soak", soak_bytes(waves, allocs)),
        ("exec/Finalizer", finalizer_bytes()),
        ("exec/Doomed", doomed_bytes(150)),
        ("exec/Reap", reap_bytes()),
        ("exec/Holder", holder_bytes(hold_ms)),
        ("exec/TimerWork", timer_work_bytes()),
        ("exec/Counter", counter_task_bytes()),
    ] {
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

fn thread_id(m: &mut Machine, t: bdj_vm::mem::JRef) -> u64 {
    match m.call_method(t, "getId", "()J", &[]).expect("getId") {
        Value::Long(n) => n as u64,
        other => panic!("expected a long id, got {other:?}"),
    }
}

fn static_long(m: &mut Machine, class: &str, name: &str) -> i64 {
    let entry = m.load_class(class).expect(class);
    let statics = entry.statics.lock().unwrap().clone();
    for f in &entry.static_fields {
        if f.name == name {
            return match statics.get(f.slot as usize) {
                Some(Value::Long(n)) => *n,
                other => panic!("{class}.{name}: expected a long, got {other:?}"),
            };
        }
    }
    panic!("{class}.{name}: no such static field");
}

fn static_int(m: &mut Machine, class: &str, name: &str) -> i32 {
    let entry = m.load_class(class).expect(class);
    let statics = entry.statics.lock().unwrap().clone();
    for f in &entry.static_fields {
        if f.name == name {
            return match statics.get(f.slot as usize) {
                Some(Value::Int(n)) => *n,
                other => panic!("{class}.{name}: expected an int, got {other:?}"),
            };
        }
    }
    panic!("{class}.{name}: no such static field");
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
        2,
        3,
        c.patch(),
    )
}

fn endure_surface_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Endure");
    let obj = a.class("java/lang/Object");
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");

    let mut c = Code::new();
    c.op(ICONST_0);
    c.op(ISTORE_1);
    c.label("ploop");
    c.op(ILOAD_1);
    c.op(ILOAD_0);
    c.branch(IF_ICMPGE, "pend");
    c.op2(NEW, obj);
    c.op(DUP);
    c.op2(INVOKESPECIAL, obj_init);
    c.op(POP);
    c.op(ILOAD_1);
    c.op(ICONST_1);
    c.op(IADD);
    c.op(ISTORE_1);
    c.branch(GOTO, "ploop");
    c.label("pend");
    c.op(RETURN);
    let press = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("press"),
        a.utf8("(I)V"),
        2,
        2,
        c.patch(),
    );

    let methods = vec![
        spawn_method(&mut a, "spawnSoak", "exec/Soak"),
        spawn_method(&mut a, "spawnDoomed", "exec/Doomed"),
        press,
    ];
    a.build(this, Some(obj), ACC_PUBLIC, &[], &methods)
}

fn soak_bytes(waves: i32, allocs: i32) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Soak");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
    let fields: Vec<Field> = vec![
        Field {
            access: ACC_STATIC,
            name_idx: a.utf8("done"),
            desc_idx: a.utf8("I"),
        },
        Field {
            access: ACC_STATIC,
            name_idx: a.utf8("lock"),
            desc_idx: a.utf8("Ljava/lang/Object;"),
        },
        Field {
            access: ACC_STATIC,
            name_idx: a.utf8("count"),
            desc_idx: a.utf8("J"),
        },
    ];
    let done_ref = {
        let nt = a.name_and_type("done", "I");
        a.fieldref(this, nt)
    };
    let lock_ref = {
        let nt = a.name_and_type("lock", "Ljava/lang/Object;");
        a.fieldref(this, nt)
    };
    let count_ref = {
        let nt = a.name_and_type("count", "J");
        a.fieldref(this, nt)
    };
    let waves_idx = a.integer(waves);
    let allocs_idx = a.integer(allocs);
    let one = a.long(1);
    let mut c = Code::new();
    c.op(ICONST_0);
    c.op(ISTORE_1);
    c.label("outer");
    c.op(ILOAD_1);
    c.op2(LDC_W, waves_idx);
    c.branch(IF_ICMPGE, "outer_end");
    c.op(ICONST_0);
    c.op(ISTORE_2);
    c.label("inner");
    c.op(ILOAD_2);
    c.op2(LDC_W, allocs_idx);
    c.branch(IF_ICMPGE, "inner_end");
    c.op2(NEW, obj);
    c.op(DUP);
    c.op2(INVOKESPECIAL, obj_init);
    c.op(POP);
    c.op(ILOAD_2);
    c.op(ICONST_1);
    c.op(IADD);
    c.op(ISTORE_2);
    c.branch(GOTO, "inner");
    c.label("inner_end");
    c.op2(GETSTATIC, lock_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op2(GETSTATIC, count_ref);
    c.op2(LDC2_W, one);
    c.op(LADD);
    c.op2(PUTSTATIC, count_ref);
    c.op(MONITOREXIT);
    c.op(ILOAD_1);
    c.op(ICONST_1);
    c.op(IADD);
    c.op(ISTORE_1);
    c.branch(GOTO, "outer");
    c.label("outer_end");
    c.op2(GETSTATIC, lock_ref);
    c.op(MONITORENTER);
    c.op2(GETSTATIC, done_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, done_ref);
    c.op2(GETSTATIC, lock_ref);
    c.op(MONITOREXIT);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 8, 3, c.patch());
    let ctor = object_ctor(&mut a);
    // monitorenter needs a non-null lock.
    let mut cl = Code::new();
    cl.op2(NEW, obj);
    cl.op(DUP);
    cl.op2(INVOKESPECIAL, obj_init);
    cl.op2(PUTSTATIC, lock_ref);
    cl.op(RETURN);
    let clinit = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("<clinit>"),
        a.utf8("()V"),
        2,
        0,
        cl.patch(),
    );
    a.build_opts(
        this,
        Some(obj),
        ACC_PUBLIC,
        &fields,
        &[clinit, ctor, run],
        &[runnable],
        52,
    )
}

fn finalizer_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Finalizer");
    let obj = a.class("java/lang/Object");
    let fields: Vec<Field> = vec![Field {
        access: ACC_STATIC,
        name_idx: a.utf8("fin"),
        desc_idx: a.utf8("I"),
    }];
    let fin_ref = {
        let nt = a.name_and_type("fin", "I");
        a.fieldref(this, nt)
    };
    let mut c = Code::new();
    c.op2(GETSTATIC, fin_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, fin_ref);
    c.op(RETURN);
    let finalize = Method::java(ACC_PUBLIC, a.utf8("finalize"), a.utf8("()V"), 2, 1, c.patch());
    let ctor = object_ctor(&mut a);
    a.build(this, Some(obj), ACC_PUBLIC, &fields, &[ctor, finalize])
}

fn doomed_bytes(k: i32) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Doomed");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let doomed = a.class("exec/Finalizer");
    let d_init = mref(&mut a, "exec/Finalizer", "<init>", "()V");
    let n_idx = a.integer(k);
    let mut c = Code::new();
    c.op(ICONST_0);
    c.op(ISTORE_1);
    c.label("dloop");
    c.op(ILOAD_1);
    c.op2(LDC_W, n_idx);
    c.branch(IF_ICMPGE, "dend");
    c.op2(NEW, doomed);
    c.op(DUP);
    c.op2(INVOKESPECIAL, d_init);
    c.op(POP);
    c.op(ILOAD_1);
    c.op(ICONST_1);
    c.op(IADD);
    c.op(ISTORE_1);
    c.branch(GOTO, "dloop");
    c.label("dend");
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 2, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn holder_bytes(hold_ms: i64) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Holder");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let current = mref(&mut a, "java/lang/Thread", "currentThread", "()Ljava/lang/Thread;");
    let sleep = mref(&mut a, "java/lang/Thread", "sleep", "(J)V");
    let held_ref = {
        let reap = a.class("exec/Reap");
        let nt = a.name_and_type("held", "Ljava/lang/Thread;");
        a.fieldref(reap, nt)
    };
    let hold = a.long(hold_ms);
    let mut c = Code::new();
    c.op2(INVOKESTATIC, current);
    c.op(ASTORE_1);
    c.op(ALOAD_1);
    c.op2(PUTSTATIC, held_ref);
    c.op2(LDC2_W, hold);
    c.op2(INVOKESTATIC, sleep);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 4, 2, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn reap_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Reap");
    let obj = a.class("java/lang/Object");
    let fields: Vec<Field> = vec![Field {
        access: ACC_STATIC,
        name_idx: a.utf8("held"),
        desc_idx: a.utf8("Ljava/lang/Thread;"),
    }];
    let held_ref = {
        let nt = a.name_and_type("held", "Ljava/lang/Thread;");
        a.fieldref(this, nt)
    };

    let holder = a.class("exec/Holder");
    let h_init = mref(&mut a, "exec/Holder", "<init>", "()V");
    let thread = a.class("java/lang/Thread");
    let t_init = mref(&mut a, "java/lang/Thread", "<init>", "(Ljava/lang/Runnable;)V");
    let start = mref(&mut a, "java/lang/Thread", "start", "()V");
    let mut c = Code::new();
    c.op2(NEW, holder);
    c.op(DUP);
    c.op2(INVOKESPECIAL, h_init);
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
    let spawn_and_hold = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("spawnAndHold"),
        a.utf8("()Ljava/lang/Thread;"),
        2,
        3,
        c.patch(),
    );

    let mut c = Code::new();
    c.op(ACONST_NULL);
    c.op2(PUTSTATIC, held_ref);
    c.op(RETURN);
    let release = Method::java(ACC_PUBLIC | ACC_STATIC, a.utf8("release"), a.utf8("()V"), 1, 1, c.patch());

    a.build(this, Some(obj), ACC_PUBLIC, &fields, &[spawn_and_hold, release])
}

fn timer_work_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/TimerWork");
    let obj = a.class("java/lang/Object");

    let timer_cls = a.class("java/util/Timer");
    let t_init = mref(&mut a, "java/util/Timer", "<init>", "()V");
    let mut c = Code::new();
    c.op2(NEW, timer_cls);
    c.op(DUP);
    c.op2(INVOKESPECIAL, t_init);
    c.op(ARETURN);
    let new_timer = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("newTimer"),
        a.utf8("()Ljava/util/Timer;"),
        1,
        1,
        c.patch(),
    );

    let cancel = mref(&mut a, "java/util/Timer", "cancel", "()V");
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op2(INVOKEVIRTUAL, cancel);
    c.op(RETURN);
    let cancel_m = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("cancel"),
        a.utf8("(Ljava/util/Timer;)V"),
        1,
        1,
        c.patch(),
    );

    let methods = vec![new_timer, cancel_m];
    a.build(this, Some(obj), ACC_PUBLIC, &[], &methods)
}

fn counter_task_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Counter");
    let task = a.class("java/util/TimerTask");
    let k_init = mref(&mut a, "java/util/TimerTask", "<init>", "()V");
    let fields: Vec<Field> = vec![Field {
        access: ACC_STATIC,
        name_idx: a.utf8("count"),
        desc_idx: a.utf8("I"),
    }];
    let count_ref = {
        let nt = a.name_and_type("count", "I");
        a.fieldref(this, nt)
    };
    let mut c = Code::new();
    c.op2(GETSTATIC, count_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, count_ref);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 2, 1, c.patch());
    let ctor = {
        let mut c = Code::new();
        c.op(ALOAD_0);
        c.op2(INVOKESPECIAL, k_init);
        c.op(RETURN);
        Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, c.patch())
    };
    a.build(this, Some(task), ACC_PUBLIC, &fields, &[ctor, run])
}

fn new_task(m: &mut Machine, cls: &str) -> bdj_vm::mem::JRef {
    let entry = m.load_class(cls).expect(cls);
    let layout = m.instance_layout(&entry).expect("layout");
    let obj = m.alloc_instance_obj(&entry, &layout).expect("alloc");
    // `call_method` reports a `void` return as a "returned void" IncompatibleClassChangeError,
    // which is success here.
    let r = m.call_method(obj, "<init>", "()V", &[]);
    let ok = matches!(
        &r,
        Err(bdj_vm::VmError::Java(
            bdj_vm::JavaFault::IncompatibleClassChangeError { .. }
        ))
    ) && r
        .as_ref()
        .err()
        .and_then(|e| match e {
            bdj_vm::VmError::Java(bdj_vm::JavaFault::IncompatibleClassChangeError { what }) => {
                Some(what.ends_with("returned void"))
            }
            _ => None,
        })
        .unwrap_or(false);
    if !ok {
        r.expect("task <init>");
    }
    obj
}

fn press(m: &mut Machine, n: i32) {
    m.invoke_static("exec/Endure", "press", "(I)V", &[Value::Int(n)])
        .expect("press");
}

fn drive_rounds(m: &mut Machine, from: u64, watchdog: Duration) -> bool {
    let deadline = Instant::now() + watchdog;
    while m.memory().snapshot().gc_count == from && Instant::now() < deadline {
        press(m, 300_000);
        std::thread::sleep(Duration::from_millis(1));
    }
    m.memory().snapshot().gc_count > from
}

/// A record is never reaped while its thread is alive or its Thread object is reachable. Once
/// reaped, a join by id still returns at once.
#[test]
fn reaping_respects_join_and_getstate_semantics() {
    const WATCHDOG: Duration = Duration::from_secs(15);
    const HOLD_MS: i64 = 400;
    let mut m = endurance_machine(2, 50, HOLD_MS);
    let gate = m.stw_gate();

    let tid = common::unkept(&mut m, |m| {
        let v = m
            .invoke_static("exec/Reap", "spawnAndHold", "()Ljava/lang/Thread;", &[])
            .expect("spawnAndHold");
        let t = as_ref(v.as_ref(), "Thread");
        let id = thread_id(m, t);
        let tid = bdj_vm::thread::ThreadId(id);

        let gc0 = m.memory().snapshot().gc_count;
        assert!(
            drive_rounds(m, gc0, WATCHDOG),
            "no GC round fired while the holder slept"
        );
        assert!(
            m.thread_table().get(tid).is_some(),
            "a LIVE record was reaped: the sweep must never touch a running thread"
        );

        let deadline = Instant::now() + WATCHDOG;
        while m
            .thread_table()
            .get(tid)
            .is_some_and(|r| !r.is_terminated())
            && Instant::now() < deadline
        {
            let block = gate.begin_block();
            std::thread::sleep(Duration::from_millis(1));
            drop(block);
        }
        let rec = m
            .thread_table()
            .get(tid)
            .expect("the record vanished before termination");
        assert!(rec.is_terminated(), "the holder never terminated");

        m.call_method(t, "join", "()V", &[]).expect("late join");
        let st = m
            .call_method(t, "getState", "()Ljava/lang/String;", &[])
            .expect("getState on a terminated thread");
        assert!(
            matches!(st, Value::Ref(r) if !r.is_null()),
            "getState returned no String object: {st:?}"
        );
        let gc1 = m.memory().snapshot().gc_count;
        assert!(
            drive_rounds(m, gc1, WATCHDOG),
            "no GC round fired while the object was reachable"
        );
        assert!(
            m.thread_table().get(tid).is_some(),
            "reaped a record whose Java object is still reachable: a late getState would fault"
        );
        assert_eq!(
            m.thread_table().get(tid).unwrap().state(),
            bdj_vm::thread::ThreadState::Terminated,
            "the record's state drifted"
        );
        tid
    });

    m.invoke_static("exec/Reap", "release", "()V", &[])
        .expect("release");
    let deadline = Instant::now() + WATCHDOG;
    while m.thread_table().get(tid).is_some() && Instant::now() < deadline {
        press(&mut m, 300_000);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        m.thread_table().get(tid).is_none(),
        "the record was not reaped after its Java object died"
    );
    assert_eq!(
        m.thread_table().join(tid),
        bdj_vm::thread::JoinOutcome::Terminated,
        "a reaped record's id must still resolve terminated"
    );
    assert_eq!(
        m.thread_table().registered(),
        1,
        "the table did not return to baseline after the reap"
    );
}

struct Profile {
    allocs_per_wave: i32,
    waves: i32,
    workers: usize,
    max_batches: usize,
    run_for: Duration,
    batch_watchdog: Duration,
    min_gc_rounds: u64,
}

fn scaled_profile() -> Profile {
    Profile {
        allocs_per_wave: 8_000,
        waves: 4,
        workers: 3,
        max_batches: 25,
        run_for: Duration::from_secs(6),
        batch_watchdog: Duration::from_secs(60),
        min_gc_rounds: 5,
    }
}

fn release_profile() -> Profile {
    Profile {
        allocs_per_wave: 30_000,
        waves: 8,
        workers: 6,
        max_batches: usize::MAX,
        run_for: Duration::from_secs(600),
        batch_watchdog: Duration::from_secs(60),
        min_gc_rounds: 100,
    }
}

fn run_endurance(p: &Profile) {
    let mut m = endurance_machine(p.waves, p.allocs_per_wave, 100);
    let gate = m.stw_gate();

    // A Timer that is not cancelled leaks its consumer thread.
    let v = m
        .invoke_static("exec/TimerWork", "newTimer", "()Ljava/util/Timer;", &[])
        .expect("newTimer");
    let timer = as_ref(v.as_ref(), "Timer");
    let task = new_task(&mut m, "exec/Counter");
    m.call_method(
        timer,
        "scheduleAtFixedRate",
        "(Ljava/util/TimerTask;JJ)V",
        &[Value::Ref(task), Value::Long(0), Value::Long(5)],
    )
    .expect("scheduleAtFixedRate");
    assert!(
        common::wait_until(
            &mut m,
            |m| static_int(m, "exec/Counter", "count") >= 20,
            Duration::from_secs(10)
        ),
        "the timer task never fired (count = {})",
        static_int(&mut m, "exec/Counter", "count")
    );
    m.call_method(timer, "cancel", "()V", &[]).expect("cancel");
    assert!(
        common::wait_until(&mut m, |m| m.thread_accounting().live == 1, Duration::from_secs(10)),
        "the timer consumer outlived its cancel"
    );

    let start = Instant::now();
    let mut batches = 0usize;
    let mut live_samples: Vec<u64> = Vec::new();
    while start.elapsed() < p.run_for && batches < p.max_batches {
        // The Thread references are dropped, so a terminated worker's record can be reaped.
        for _ in 0..p.workers {
            common::unkept(&mut m, |m| m.invoke_static("exec/Endure", "spawnSoak", "()Ljava/lang/Thread;", &[]))
                .expect("spawnSoak");
        }
        // Every fifth batch starting at batch 0: a loaded machine may only fit one batch into
        // `run_for`.
        if batches.is_multiple_of(5) {
            common::unkept(&mut m, |m| m.invoke_static("exec/Endure", "spawnDoomed", "()Ljava/lang/Thread;", &[]))
                .expect("spawnDoomed");
        }
        // The test thread is a session member, so it registers as blocked while it sleeps.
        // Otherwise a round started by a worker would wait for it.
        let target = ((batches + 1) * p.workers) as i32;
        let deadline = Instant::now() + p.batch_watchdog;
        while static_int(&mut m, "exec/Soak", "done") < target && Instant::now() < deadline {
            let block = gate.begin_block();
            std::thread::sleep(Duration::from_millis(1));
            drop(block);
        }
        assert!(
            static_int(&mut m, "exec/Soak", "done") >= target,
            "batch {batches} did not drain under the {}s watchdog (done = {})",
            p.batch_watchdog.as_secs(),
            static_int(&mut m, "exec/Soak", "done")
        );
        press(&mut m, 2_000);
        live_samples.push(m.memory().snapshot().live_bytes);
        batches += 1;
    }
    assert!(batches >= 1, "the endurance loop never ran a batch");

    assert!(
        common::wait_until(
            &mut m,
            |m| m.finalization_queue_len() == 0 && static_int(m, "exec/Finalizer", "fin") > 0,
            p.batch_watchdog
        ),
        "the finalization queue did not drain (fin = {})",
        static_int(&mut m, "exec/Finalizer", "fin")
    );
    m.stop_finalizer();

    let deadline = Instant::now() + p.batch_watchdog;
    while gate.present_count() > 1 && Instant::now() < deadline {
        let block = gate.begin_block();
        std::thread::sleep(Duration::from_millis(1));
        drop(block);
    }
    assert_eq!(gate.present_count(), 1, "the session did not drain (stranded members)");
    assert_eq!(gate.parked_count(), 0, "parked members leaked");
    assert!(!gate.requested(), "the gate is still requested");

    for _ in 0..3 {
        press(&mut m, 300_000);
        std::thread::sleep(Duration::from_millis(2));
    }
    let reg_bound = 1 + p.workers + 4;
    let reg_ok = common::wait_until(
        &mut m,
        |m| m.thread_table().registered() <= reg_bound,
        Duration::from_secs(5),
    );
    assert!(
        reg_ok,
        "thread records accumulate: registered = {} > {reg_bound} after {batches} batches",
        m.thread_table().registered()
    );
    let att_ok = common::wait_until(
        &mut m,
        |m| m.thread_table().attached_count() <= 2,
        Duration::from_secs(5),
    );
    assert!(
        att_ok,
        "host mappings accumulate: attached = {} after {batches} batches",
        m.thread_table().attached_count()
    );
    assert_eq!(
        m.thread_accounting().live,
        1,
        "a terminated thread still counts as live"
    );

    // A loaded machine may run too few batches to reach `min_gc_rounds`, so top up here. The leak
    // checks below are what matters.
    let rounds_deadline = Instant::now() + p.batch_watchdog;
    while m.memory().snapshot().gc_count < p.min_gc_rounds
        && Instant::now() < rounds_deadline
    {
        press(&mut m, 300_000);
        std::thread::sleep(Duration::from_millis(2));
    }
    let snap = m.memory().snapshot();
    assert!(
        snap.gc_count >= p.min_gc_rounds,
        "only {} GC rounds fired (the workload must trigger >= {})",
        snap.gc_count,
        p.min_gc_rounds
    );
    assert!(
        snap.bytes_in_use <= snap.peak_bytes_in_use,
        "bytes_in_use ({}) above its own peak ({})",
        snap.bytes_in_use,
        snap.peak_bytes_in_use
    );
    assert!(
        snap.bytes_in_use < 32 * 1024 * 1024,
        "heap sanity: {} bytes still in use after the drain",
        snap.bytes_in_use
    );
    // The headroom covers growth that is not a leak: interned strings, class objects, blocks the
    // finalizer queue holds.
    const HEADROOM: u64 = 8 * 1024 * 1024;
    let baseline = live_samples[0];
    assert!(
        snap.live_bytes <= baseline + HEADROOM,
        "the live set grew monotonically: {baseline} B -> {} B across {batches} batches \
         (> {HEADROOM} B headroom): a leak",
        snap.live_bytes
    );

    println!(
        "[endurance] batches={batches} gc_rounds={} alloc_rate={:.0} B/s ({:.0} obj/s) \
         pause p50={} p95={} p99={} max={} ns \
         live: {} B -> {} B (headroom {HEADROOM} B) peak_in_use={} in_use={}",
        snap.gc_count,
        snap.alloc_bytes_per_sec,
        snap.alloc_objects_per_sec,
        snap.pause_p50_ns,
        snap.pause_p95_ns,
        snap.pause_p99_ns,
        snap.pause_max_ns,
        baseline,
        snap.live_bytes,
        snap.peak_bytes_in_use,
        snap.bytes_in_use,
    );
}

#[test]
fn endurance_scaled() {
    let p = scaled_profile();
    run_endurance(&p);
}

#[test]
#[ignore]
fn endurance_release_gate() {
    let p = release_profile();
    run_endurance(&p);
}