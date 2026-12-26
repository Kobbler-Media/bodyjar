//! Monitors through the interpreter and `Thread.start`: enter and exit, reentrancy, synchronized
//! methods, and `wait`, `notify` and interrupts. Every wait has a time limit.

use std::time::{Duration, Instant};

use bdj_vm::{Machine, MapClassLoader, Value, VmError};
mod common;
use common::{Assembler, Field, Method};

/// Only turns a hang into a failure.
const WATCHDOG: Duration = Duration::from_secs(60);

const ICONST_0: u8 = 0x03;
const ICONST_1: u8 = 0x04;
const IADD: u8 = 0x60;
const ISUB: u8 = 0x64;
const ILOAD_0: u8 = 0x1a;
const ILOAD_1: u8 = 0x1b;
const LLOAD_0: u8 = 0x1e;
const ISTORE_1: u8 = 0x3c;
const ALOAD_0: u8 = 0x2a;
const ALOAD_1: u8 = 0x2b;
const ASTORE_1: u8 = 0x4c;
const DUP: u8 = 0x59;
const POP: u8 = 0x57;
const IFEQ: u8 = 0x99;
const IFNE: u8 = 0x9a;
const IF_ICMPGE: u8 = 0xa2;
const GOTO: u8 = 0xa7;
const LDC_W: u8 = 0x13;
const LDC2_W: u8 = 0x14;
const NEW: u8 = 0xbb;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKESTATIC: u8 = 0xb8;
const GETSTATIC: u8 = 0xb2;
const PUTSTATIC: u8 = 0xb3;
const ATHROW: u8 = 0xbf;
const ARETURN: u8 = 0xb0;
const RETURN: u8 = 0xb1;
const MONITORENTER: u8 = 0xc2;
const MONITOREXIT: u8 = 0xc3;

const ACC_PUBLIC: u16 = 0x0001;
const ACC_STATIC: u16 = 0x0008;
const ACC_NATIVE: u16 = 0x0100;
const ACC_SYNCHRONIZED: u16 = 0x0020;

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
            let target = *self
                .labels
                .get(name.as_str())
                .unwrap_or_else(|| panic!("undefined label {name}"));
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

/// A `java/lang/Object` that declares the monitor natives `Machine::new` registers.
fn mon_object_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("java/lang/Object");
    let init = Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 0, 1, vec![RETURN]);
    let nat = ACC_PUBLIC | ACC_NATIVE;
    let wait0 = Method::native(nat, a.utf8("wait"), a.utf8("()V"));
    let wait1 = Method::native(nat, a.utf8("wait"), a.utf8("(J)V"));
    let wait2 = Method::native(nat, a.utf8("wait"), a.utf8("(JI)V"));
    let notify = Method::native(nat, a.utf8("notify"), a.utf8("()V"));
    let notify_all = Method::native(nat, a.utf8("notifyAll"), a.utf8("()V"));
    a.build(
        this,
        None,
        ACC_PUBLIC,
        &[],
        &[init, wait0, wait1, wait2, notify, notify_all],
    )
}

fn mon_machine(extra: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", mon_object_bytes());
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
    c.op(ASTORE_1 + 1); // ASTORE_2 = 0x4d
    c.op(ALOAD_1 + 1); // ALOAD_2 = 0x2c
    c.op2(INVOKEVIRTUAL, start);
    c.op(ALOAD_1 + 1);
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

fn static_int(m: &mut Machine, class: &str, k: usize) -> i32 {
    let entry = m.load_class(class).expect(class);
    let statics = entry.statics.lock().unwrap().clone();
    match statics.get(k) {
        Some(Value::Int(n)) => *n,
        other => panic!("{class} static {k}: expected an int, got {other:?}"),
    }
}

fn as_ref(v: Option<&Value>, what: &str) -> bdj_vm::mem::JRef {
    match v {
        Some(Value::Ref(r)) => *r,
        other => panic!("expected a {what} reference, got {other:?}"),
    }
}

fn await_live(m: &mut Machine, target: usize, watchdog: Duration) -> bool {
    let deadline = Instant::now() + watchdog;
    loop {
        if m.thread_accounting().live == target {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        common::pause(m);
    }
}

fn await_state(
    m: &mut Machine,
    thread: bdj_vm::mem::JRef,
    want: bdj_vm::thread::ThreadState,
    watchdog: Duration,
) -> bool {
    let id = match m.call_method(thread, "getId", "()J", &[]) {
        Ok(Value::Long(n)) => bdj_vm::thread::ThreadId(n as u64),
        _ => return false,
    };
    let deadline = Instant::now() + watchdog;
    loop {
        if let Some(rec) = m.thread_table().get(id) {
            if rec.state() == want {
                return true;
            }
        }
        if Instant::now() >= deadline {
            return false;
        }
        common::pause(m);
    }
}

#[test]
fn imse_shapes() {
    let mut a = Assembler::new();
    let this = a.class("exec/Imse");
    let obj = a.class("java/lang/Object");
    let lock_name = a.utf8("LOCK");
    let lock_desc = a.utf8("Ljava/lang/Object;");
    let field = Field {
        access: ACC_STATIC,
        name_idx: lock_name,
        desc_idx: lock_desc,
    };
    let nt_lock_ref = a.name_and_type("LOCK", "Ljava/lang/Object;");
    let lock_ref = a.fieldref(this, nt_lock_ref);
    let mut cl = Code::new();
    cl.op2(NEW, obj);
    cl.op(DUP);
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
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
    let wait_ref = mref(&mut a, "java/lang/Object", "wait", "()V");
    let notify_ref = mref(&mut a, "java/lang/Object", "notify", "()V");
    let notify_all_ref = mref(&mut a, "java/lang/Object", "notifyAll", "()V");
    let mut wait_no = Code::new();
    wait_no.op2(GETSTATIC, lock_ref);
    wait_no.op2(INVOKEVIRTUAL, wait_ref);
    wait_no.op(RETURN);
    let mut notify_no = Code::new();
    notify_no.op2(GETSTATIC, lock_ref);
    notify_no.op2(INVOKEVIRTUAL, notify_ref);
    notify_no.op(RETURN);
    let mut notify_all_no = Code::new();
    notify_all_no.op2(GETSTATIC, lock_ref);
    notify_all_no.op2(INVOKEVIRTUAL, notify_all_ref);
    notify_all_no.op(RETURN);
    let mut exit_no = Code::new();
    exit_no.op2(GETSTATIC, lock_ref);
    exit_no.op(MONITOREXIT);
    exit_no.op(RETURN);
    let wait_m = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("waitNoOwner"),
        a.utf8("()V"),
        1,
        0,
        wait_no.patch(),
    );
    let notify_m = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("notifyNoOwner"),
        a.utf8("()V"),
        1,
        0,
        notify_no.patch(),
    );
    let notify_all_m = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("notifyAllNoOwner"),
        a.utf8("()V"),
        1,
        0,
        notify_all_no.patch(),
    );
    let exit_m = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("exitNoOwner"),
        a.utf8("()V"),
        1,
        0,
        exit_no.patch(),
    );
    let bytes = a.build(this, Some(obj), ACC_PUBLIC, &[field], &[clinit, wait_m, notify_m, notify_all_m, exit_m]);

    let mut m = mon_machine(vec![("exec/Imse", bytes)]);
    for method in ["waitNoOwner", "notifyNoOwner", "notifyAllNoOwner", "exitNoOwner"] {
        let err = m
            .invoke_static("exec/Imse", method, "()V", &[])
            .expect_err("the ownership violation must fault");
        match err {
            VmError::Java(f) => assert!(
                format!("{f}").starts_with("IllegalMonitorStateException"),
                "{method}: {f:?}"
            ),
            other => panic!("{method}: expected an IMSE fault, got {other:?}"),
        }
    }
}

/// Nested `synchronized` blocks on one object, then a `monitorexit` that must fault because the
/// monitor is free again.
#[test]
fn opcode_enter_exit_and_reentrancy() {
    let mut a = Assembler::new();
    let this = a.class("exec/Opcodes");
    let obj = a.class("java/lang/Object");
    let field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("LOCK"),
        desc_idx: a.utf8("Ljava/lang/Object;"),
    };
    let count_field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("count"),
        desc_idx: a.utf8("I"),
    };
    let nt_lock_ref = a.name_and_type("LOCK", "Ljava/lang/Object;");
    let lock_ref = a.fieldref(this, nt_lock_ref);
    let nt_count_ref = a.name_and_type("count", "I");
    let count_ref = a.fieldref(this, nt_count_ref);
    let mut cl = Code::new();
    cl.op2(NEW, obj);
    cl.op(DUP);
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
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
    let mut c = Code::new();
    c.op2(GETSTATIC, lock_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op2(GETSTATIC, count_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, count_ref);
    c.op2(GETSTATIC, lock_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op2(GETSTATIC, count_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, count_ref);
    c.op2(GETSTATIC, lock_ref);
    c.op(MONITOREXIT);
    c.op2(GETSTATIC, lock_ref);
    c.op(MONITOREXIT);
    c.op(POP);
    c.op(RETURN);
    let block = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("block"),
        a.utf8("()V"),
        3,
        0,
        c.patch(),
    );
    // Faults if the monitor is free, succeeds if it leaked.
    let mut p = Code::new();
    p.op2(GETSTATIC, lock_ref);
    p.op(MONITOREXIT);
    p.op(RETURN);
    let exit_probe = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("exitProbe"),
        a.utf8("()V"),
        1,
        0,
        p.patch(),
    );
    let bytes = a.build(
        this,
        Some(obj),
        ACC_PUBLIC,
        &[field, count_field],
        &[clinit, block, exit_probe],
    );

    let mut m = mon_machine(vec![("exec/Opcodes", bytes)]);
    m.invoke_static("exec/Opcodes", "block", "()V", &[])
        .expect("block");
    assert_eq!(static_int(&mut m, "exec/Opcodes", 1), 2, "both increments ran");
    m.invoke_static("exec/Opcodes", "block", "()V", &[])
        .expect("block again");
    assert_eq!(
        static_int(&mut m, "exec/Opcodes", 1),
        4,
        "the monitor was free between the calls"
    );
    let err = m
        .invoke_static("exec/Opcodes", "exitProbe", "()V", &[])
        .expect_err("a free monitor must not exit");
    assert!(
        format!("{err:?}").contains("IllegalMonitorState"),
        "exitProbe: {err:?}"
    );
}

/// A synchronized method that recurses re-enters its class object's monitor.
#[test]
fn synchronized_method_reentrancy() {
    let mut a = Assembler::new();
    let this = a.class("exec/Reentrant");
    let obj = a.class("java/lang/Object");
    let depth_field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("depth"),
        desc_idx: a.utf8("I"),
    };
    let nt_depth_ref = a.name_and_type("depth", "I");
    let depth_ref = a.fieldref(this, nt_depth_ref);
    let self_ref = mref(&mut a, "exec/Reentrant", "selfCall", "(I)V");
    let mut c = Code::new();
    c.op2(GETSTATIC, depth_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, depth_ref);
    c.op(ILOAD_0);
    c.branch(IFEQ, "base");
    c.op(ILOAD_0);
    c.op(ICONST_1);
    c.op(ISUB);
    c.op2(INVOKESTATIC, self_ref);
    c.label("base");
    c.op2(GETSTATIC, depth_ref);
    c.op(ICONST_1);
    c.op(ISUB);
    c.op2(PUTSTATIC, depth_ref);
    c.op(RETURN);
    let self_call = Method::java(
        ACC_PUBLIC | ACC_STATIC | ACC_SYNCHRONIZED,
        a.utf8("selfCall"),
        a.utf8("(I)V"),
        2,
        1,
        c.patch(),
    );
    let bytes = a.build(this, Some(obj), ACC_PUBLIC, &[depth_field], &[self_call]);

    let mut m = mon_machine(vec![("exec/Reentrant", bytes)]);
    m.invoke_static("exec/Reentrant", "selfCall", "(I)V", &[Value::Int(3)])
        .expect("the reentrant synchronized call must complete");
    assert_eq!(
        static_int(&mut m, "exec/Reentrant", 0),
        0,
        "every level's exit decremented the count"
    );
}

/// A synchronized method that exits by throwing must release its monitor.
#[test]
fn synchronized_method_exception_release() {
    let mut a = Assembler::new();
    let this = a.class("exec/ThrowSync");
    let obj = a.class("java/lang/Object");
    let rt = a.class("java/lang/RuntimeException");
    let self_field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("SELF"),
        desc_idx: a.utf8("Lexec/ThrowSync;"),
    };
    let caught_field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("caught"),
        desc_idx: a.utf8("I"),
    };
    let nt_self_ref = a.name_and_type("SELF", "Lexec/ThrowSync;");
    let self_ref = a.fieldref(this, nt_self_ref);
    let nt_caught_ref = a.name_and_type("caught", "I");
    let caught_ref = a.fieldref(this, nt_caught_ref);
    let mut cl = Code::new();
    let ctor_ref = mref(&mut a, "exec/ThrowSync", "<init>", "()V");
    cl.op2(NEW, this);
    cl.op(DUP);
    cl.op2(INVOKESPECIAL, ctor_ref);
    cl.op2(PUTSTATIC, self_ref);
    cl.op(RETURN);
    let clinit = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("<clinit>"),
        a.utf8("()V"),
        2,
        0,
        cl.patch(),
    );
    let ctor = object_ctor(&mut a);
    let boom_utf = a.utf8("boom");
    let msg = a.add_string(boom_utf);
    let rt_init = mref(&mut a, "java/lang/RuntimeException", "<init>", "(Ljava/lang/String;)V");
    let mut t = Code::new();
    t.op2(NEW, rt);
    t.op(DUP);
    t.op2(LDC_W, msg);
    t.op2(INVOKESPECIAL, rt_init);
    t.op(ATHROW);
    let throwing = Method::java(
        ACC_PUBLIC | ACC_SYNCHRONIZED,
        a.utf8("throwing"),
        a.utf8("()V"),
        3,
        1,
        t.patch(),
    );
    // catcher()V, a handler around the throwing call:
    //   pc0: getstatic SELF; pc3: invokevirtual throwing; pc6: goto end
    //   handler 9: pop; caught = 1; return;  end 15: return.
    let throw_ref = mref(&mut a, "exec/ThrowSync", "throwing", "()V");
    let mut c = Code::new();
    c.op2(GETSTATIC, self_ref);
    c.op2(INVOKEVIRTUAL, throw_ref);
    c.branch(GOTO, "end");
    c.label("handler");
    c.op(POP);
    c.op(ICONST_1);
    c.op2(PUTSTATIC, caught_ref);
    c.op(RETURN);
    c.label("end");
    c.op(RETURN);
    let catcher = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("catcher"),
        a.utf8("()V"),
        2,
        0,
        c.patch(),
    )
    .with_exceptions(&[(0, 6, 9, rt)]);
    let mut p = Code::new();
    p.op2(GETSTATIC, self_ref);
    p.op(MONITOREXIT);
    p.op(RETURN);
    let probe = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("probeExit"),
        a.utf8("()V"),
        1,
        0,
        p.patch(),
    );
    let bytes = a.build(
        this,
        Some(obj),
        ACC_PUBLIC,
        &[self_field, caught_field],
        &[clinit, ctor, throwing, catcher, probe],
    );

    let mut m = mon_machine(vec![("exec/ThrowSync", bytes)]);
    m.invoke_static("exec/ThrowSync", "catcher", "()V", &[])
        .expect("the handler catches the escape");
    assert_eq!(
        static_int(&mut m, "exec/ThrowSync", 1),
        1,
        "the handler ran"
    );
    let err = m
        .invoke_static("exec/ThrowSync", "probeExit", "()V", &[])
        .expect_err("the unwind must have released the monitor");
    assert!(
        format!("{err:?}").contains("IllegalMonitorState"),
        "probeExit: {err:?}"
    );
}

#[test]
fn timed_wait_returns_after_timeout() {
    let mut a = Assembler::new();
    let this = a.class("exec/Timed");
    let obj = a.class("java/lang/Object");
    let field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("LOCK"),
        desc_idx: a.utf8("Ljava/lang/Object;"),
    };
    let nt_lock_ref = a.name_and_type("LOCK", "Ljava/lang/Object;");
    let lock_ref = a.fieldref(this, nt_lock_ref);
    let mut cl = Code::new();
    cl.op2(NEW, obj);
    cl.op(DUP);
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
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
    let wait1 = mref(&mut a, "java/lang/Object", "wait", "(J)V");
    let mut c = Code::new();
    c.op2(GETSTATIC, lock_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op2(GETSTATIC, lock_ref);
    c.op(LLOAD_0);
    c.op2(INVOKEVIRTUAL, wait1);
    c.op2(GETSTATIC, lock_ref);
    c.op(MONITOREXIT);
    c.op(POP);
    c.op(RETURN);
    let timed = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("timedWait"),
        a.utf8("(J)V"),
        3,
        2,
        c.patch(),
    );
    let bytes = a.build(this, Some(obj), ACC_PUBLIC, &[field], &[clinit, timed]);

    let mut m = mon_machine(vec![("exec/Timed", bytes)]);
    let t0 = Instant::now();
    m.invoke_static("exec/Timed", "timedWait", "(J)V", &[Value::Long(30)])
        .expect("the timed wait");
    let elapsed = t0.elapsed();
    assert!(
        elapsed >= Duration::from_millis(25),
        "the wait returned early: {elapsed:?}"
    );
    assert!(
        elapsed < WATCHDOG,
        "the wait overran the timeout: {elapsed:?}"
    );
}

/// An interrupted `wait` takes the monitor again, then throws `InterruptedException` with the
/// interrupt flag cleared.
#[test]
fn interrupt_aware_wait() {
    const ROUNDS: usize = 5;
    for _round in 0..ROUNDS {
        let mut a = Assembler::new();
        let work = a.class("exec/IntrWork");
        let waiter = a.class("exec/Intr$Waiter");
        let obj = a.class("java/lang/Object");
        let ie = a.class("java/lang/InterruptedException");
        let nt_lock_ref = a.name_and_type("LOCK", "Ljava/lang/Object;");
    let lock_ref = a.fieldref(work, nt_lock_ref);
        let nt_caught_ref = a.name_and_type("caught", "I");
    let caught_ref = a.fieldref(work, nt_caught_ref);
        let nt_flag_ref = a.name_and_type("flagAfter", "I");
    let flag_ref = a.fieldref(work, nt_flag_ref);
        let lock_field = Field {
            access: ACC_STATIC,
            name_idx: a.utf8("LOCK"),
            desc_idx: a.utf8("Ljava/lang/Object;"),
        };
        let caught_field = Field {
            access: ACC_STATIC,
            name_idx: a.utf8("caught"),
            desc_idx: a.utf8("I"),
        };
        let flag_field = Field {
            access: ACC_STATIC,
            name_idx: a.utf8("flagAfter"),
            desc_idx: a.utf8("I"),
        };
        let mut cl = Code::new();
        let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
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
        let spawn = spawn_method(&mut a, "spawnWaiter", "exec/Intr$Waiter");
        let work_bytes = a.build(
            work,
            Some(obj),
            ACC_PUBLIC,
            &[lock_field, caught_field, flag_field],
            &[clinit, spawn],
        );

        // exec/Intr$Waiter.run():
        //   synchronized(LOCK) {
        //     try { LOCK.wait() } catch (IE) { caught = 1; flagAfter = Thread.interrupted() }
        //   }
        // Layout: pc0-4 enter; pc5-10 the wait call; pc11 goto end; handler 14; end 25.
        // Handler row (5, 11, 14, IE).
        let runnable = a.class("java/lang/Runnable");
        let wait0 = mref(&mut a, "java/lang/Object", "wait", "()V");
        let interrupted = mref(&mut a, "java/lang/Thread", "interrupted", "()Z");
        let mut c = Code::new();
        c.op2(GETSTATIC, lock_ref);
        c.op(DUP);
        c.op(MONITORENTER);
        c.op2(GETSTATIC, lock_ref);
        c.op2(INVOKEVIRTUAL, wait0);
        c.branch(GOTO, "end");
        c.label("handler");
        c.op(POP);
        c.op(ICONST_1);
        c.op2(PUTSTATIC, caught_ref);
        c.op2(INVOKESTATIC, interrupted);
        c.op2(PUTSTATIC, flag_ref);
        c.label("end");
        c.op2(GETSTATIC, lock_ref);
        c.op(MONITOREXIT);
        c.op(POP);
        c.op(RETURN);
        let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 3, 1, c.patch())
            .with_exceptions(&[(5, 11, 14, ie)]);
        let ctor = object_ctor(&mut a);
        let waiter_bytes = a.build_opts(
            waiter,
            Some(obj),
            ACC_PUBLIC,
            &[],
            &[ctor, run],
            &[runnable],
            52,
        );

        let mut m = mon_machine(vec![
            ("exec/IntrWork", work_bytes),
            ("exec/Intr$Waiter", waiter_bytes),
        ]);
        let v = m
            .invoke_static("exec/IntrWork", "spawnWaiter", "()Ljava/lang/Thread;", &[])
            .expect("spawnWaiter");
        let thread = as_ref(v.as_ref(), "Thread");
        assert!(
            await_state(
                &mut m,
                thread,
                bdj_vm::thread::ThreadState::Waiting,
                WATCHDOG
            ),
            "the waiter never reached WAITING"
        );
        m.call_method(thread, "interrupt", "()V", &[])
            .expect("interrupt");
        assert!(
            await_live(&mut m, 1, WATCHDOG),
            "the waiter did not exit"
        );
        assert_eq!(
            static_int(&mut m, "exec/IntrWork", 1),
            1,
            "the handler caught the InterruptedException"
        );
        assert_eq!(
            static_int(&mut m, "exec/IntrWork", 2),
            0,
            "the wait cleared the interrupt flag as it raised"
        );
        assert_eq!(m.thread_accounting().live, 1, "the waiter leaked");
    }
}

fn wake_fixtures(a: &mut Assembler, caught: bool) -> (Vec<u8>, Vec<u8>) {
    let work = a.class("exec/WakeWork");
    let waiter = a.class("exec/Wake$Waiter");
    let obj = a.class("java/lang/Object");
    let ie = a.class("java/lang/InterruptedException");
    let nt_lock_ref = a.name_and_type("LOCK", "Ljava/lang/Object;");
    let lock_ref = a.fieldref(work, nt_lock_ref);
    let nt_caught_ref = a.name_and_type("caught", "I");
    let caught_ref = a.fieldref(work, nt_caught_ref);
    let lock_field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("LOCK"),
        desc_idx: a.utf8("Ljava/lang/Object;"),
    };
    let caught_field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("caught"),
        desc_idx: a.utf8("I"),
    };
    let mut cl = Code::new();
    let obj_init = mref(a, "java/lang/Object", "<init>", "()V");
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
    let notify_mref = mref(a, "java/lang/Object", "notify", "()V");
    let mut ni = Code::new();
    ni.op2(GETSTATIC, lock_ref);
    ni.op(DUP);
    ni.op(MONITORENTER);
    ni.op2(GETSTATIC, lock_ref);
    ni.op2(INVOKEVIRTUAL, notify_mref);
    ni.op2(GETSTATIC, lock_ref);
    ni.op(MONITOREXIT);
    ni.op(RETURN);
    let notify_it = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("notifyIt"),
        a.utf8("()V"),
        2,
        0,
        ni.patch(),
    );
    let spawn = spawn_method(a, "spawnWaiter", "exec/Wake$Waiter");
    let work_bytes = a.build(
        work,
        Some(obj),
        ACC_PUBLIC,
        &[lock_field, caught_field],
        &[clinit, notify_it, spawn],
    );

    let runnable = a.class("java/lang/Runnable");
    let wait0 = mref(a, "java/lang/Object", "wait", "()V");
    let interrupted = mref(a, "java/lang/Thread", "interrupted", "()Z");
    let mut c = Code::new();
    c.op2(GETSTATIC, lock_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op2(GETSTATIC, lock_ref);
    c.op2(INVOKEVIRTUAL, wait0);
    c.branch(GOTO, "end");
    c.label("handler");
    c.op(POP);
    c.op(ICONST_1);
    c.op2(PUTSTATIC, caught_ref);
    c.op2(INVOKESTATIC, interrupted);
    c.op(POP);
    c.label("end");
    c.op2(GETSTATIC, lock_ref);
    c.op(MONITOREXIT);
    c.op(POP);
    c.op(RETURN);
    let run = if caught {
        Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 3, 1, c.patch())
            .with_exceptions(&[(5, 11, 14, ie)])
    } else {
        Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 3, 1, c.patch())
    };
    let ctor = object_ctor(a);
    let waiter_bytes = a.build_opts(
        waiter,
        Some(obj),
        ACC_PUBLIC,
        &[],
        &[ctor, run],
        &[runnable],
        52,
    );
    (work_bytes, waiter_bytes)
}

#[derive(Clone, Copy)]
enum FirstWait {
    Timeout,
    Interrupt,
    Live,
}

/// `Timeout` does `wait(1)`, `Interrupt` catches an interrupted `wait()`, and `Live` does `wait()`
/// then `done = 1`, each inside `synchronized(LOCK)`.
fn stale_waiter_bytes(
    a: &mut Assembler,
    class: u16,
    work: u16,
    shape: FirstWait,
) -> Vec<u8> {
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let ie = a.class("java/lang/InterruptedException");
    let lock_nt = a.name_and_type("LOCK", "Ljava/lang/Object;");
    let lock_ref = a.fieldref(work, lock_nt);
    let caught_nt = a.name_and_type("caught", "I");
    let caught_ref = a.fieldref(work, caught_nt);
    let done_nt = a.name_and_type("done", "I");
    let done_ref = a.fieldref(work, done_nt);
    let wait_ref = match shape {
        FirstWait::Timeout => mref(a, "java/lang/Object", "wait", "(J)V"),
        FirstWait::Interrupt | FirstWait::Live => {
            mref(a, "java/lang/Object", "wait", "()V")
        }
    };
    let timeout = if matches!(shape, FirstWait::Timeout) {
        Some(a.long(1))
    } else {
        None
    };

    let mut c = Code::new();
    c.op2(GETSTATIC, lock_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op2(GETSTATIC, lock_ref);
    let wait_pc = c.pc();
    if let Some(timeout) = timeout {
        c.op2(LDC2_W, timeout);
    }
    c.op2(INVOKEVIRTUAL, wait_ref);
    let wait_end = c.pc();
    let mut handler_pc = None;
    if matches!(shape, FirstWait::Interrupt) {
        c.branch(GOTO, "end");
        handler_pc = Some(c.pc());
        c.label("handler");
        c.op(POP);
        c.op(ICONST_1);
        c.op2(PUTSTATIC, caught_ref);
        c.label("end");
    } else if matches!(shape, FirstWait::Live) {
        c.op(ICONST_1);
        c.op2(PUTSTATIC, done_ref);
        c.label("end");
    } else {
        c.label("end");
    }
    c.op2(GETSTATIC, lock_ref);
    c.op(MONITOREXIT);
    c.op(POP);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 4, 1, c.patch());
    let run = if matches!(shape, FirstWait::Interrupt) {
        let exception = (
            u16::try_from(wait_pc).expect("wait pc fits u16"),
            u16::try_from(wait_end).expect("wait end fits u16"),
            u16::try_from(handler_pc.expect("interrupt handler pc"))
                .expect("handler pc fits u16"),
            ie,
        );
        run.with_exceptions(&[exception])
    } else {
        run
    };
    let ctor = object_ctor(a);
    a.build_opts(
        class,
        Some(obj),
        ACC_PUBLIC,
        &[],
        &[ctor, run],
        &[runnable],
        52,
    )
}

fn stale_waiter_fixtures(
    a: &mut Assembler,
    first_shape: FirstWait,
) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let work = a.class("exec/StaleWork");
    let first = a.class("exec/Stale$First");
    let second = a.class("exec/Stale$Second");
    let obj = a.class("java/lang/Object");
    let lock_field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("LOCK"),
        desc_idx: a.utf8("Ljava/lang/Object;"),
    };
    let caught_field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("caught"),
        desc_idx: a.utf8("I"),
    };
    let done_field = Field {
        access: ACC_STATIC,
        name_idx: a.utf8("done"),
        desc_idx: a.utf8("I"),
    };
    let nt_lock_ref = a.name_and_type("LOCK", "Ljava/lang/Object;");
    let lock_ref = a.fieldref(work, nt_lock_ref);

    let mut cl = Code::new();
    let obj_init = mref(a, "java/lang/Object", "<init>", "()V");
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
    let spawn_first = spawn_method(a, "spawnFirst", "exec/Stale$First");
    let spawn_second = spawn_method(a, "spawnSecond", "exec/Stale$Second");
    let notify_ref = mref(a, "java/lang/Object", "notify", "()V");
    let mut ni = Code::new();
    ni.op2(GETSTATIC, lock_ref);
    ni.op(DUP);
    ni.op(MONITORENTER);
    ni.op2(GETSTATIC, lock_ref);
    ni.op2(INVOKEVIRTUAL, notify_ref);
    ni.op2(GETSTATIC, lock_ref);
    ni.op(MONITOREXIT);
    ni.op(POP);
    ni.op(RETURN);
    let notify_it = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("notifyIt"),
        a.utf8("()V"),
        3,
        0,
        ni.patch(),
    );
    let work_bytes = a.build(
        work,
        Some(obj),
        ACC_PUBLIC,
        &[lock_field, caught_field, done_field],
        &[clinit, spawn_first, spawn_second, notify_it],
    );
    let first_bytes = stale_waiter_bytes(a, first, work, first_shape);
    let second_bytes = stale_waiter_bytes(a, second, work, FirstWait::Live);
    (work_bytes, first_bytes, second_bytes)
}

fn a_broadcast_wakes_a_no_timeout_wait(
    caught: i32,
    wake: impl Fn(&mut Machine, bdj_vm::mem::JRef) -> Result<(), VmError>,
) {
    for _ in 0..5 {
        let mut a = Assembler::new();
        let (work_bytes, waiter_bytes) = wake_fixtures(&mut a, caught == 1);
        let mut m = mon_machine(vec![
            ("exec/WakeWork", work_bytes),
            ("exec/Wake$Waiter", waiter_bytes),
        ]);
        let v = m
            .invoke_static("exec/WakeWork", "spawnWaiter", "()Ljava/lang/Thread;", &[])
            .expect("spawnWaiter");
        let thread = as_ref(v.as_ref(), "Thread");
        assert!(
            await_state(&mut m, thread, bdj_vm::thread::ThreadState::Waiting, WATCHDOG),
            "the waiter never reached WAITING"
        );
        wake(&mut m, thread).expect("wake");
        assert!(await_live(&mut m, 1, WATCHDOG), "nothing woke the waiter");
        assert_eq!(static_int(&mut m, "exec/WakeWork", 1), caught, "InterruptedException caught");
    }
}

#[test]
fn notify_wakes_a_no_timeout_wait() {
    a_broadcast_wakes_a_no_timeout_wait(0, |m, _| {
        m.invoke_static("exec/WakeWork", "notifyIt", "()V", &[]).map(drop)
    });
}

#[test]
fn interrupt_wakes_a_no_timeout_wait() {
    a_broadcast_wakes_a_no_timeout_wait(1, |m, thread| {
        m.call_method(thread, "interrupt", "()V", &[]).map(drop)
    });
}

/// A timed out waiter must leave the wait set, or a later `notify` goes to it and is lost.
#[test]
fn timeout_removes_waiter_before_later_notify() {
    const ROUNDS: usize = 5;
    for _round in 0..ROUNDS {
        let mut a = Assembler::new();
        let (work, first, second) = stale_waiter_fixtures(&mut a, FirstWait::Timeout);
        let mut m = mon_machine(vec![
            ("exec/StaleWork", work),
            ("exec/Stale$First", first),
            ("exec/Stale$Second", second),
        ]);

        m.invoke_static(
            "exec/StaleWork",
            "spawnFirst",
            "()Ljava/lang/Thread;",
            &[],
        )
        .expect("spawnFirst");
        assert!(
            await_live(&mut m, 1, WATCHDOG),
            "the timed waiter did not exit"
        );

        let v = m
            .invoke_static(
                "exec/StaleWork",
                "spawnSecond",
                "()Ljava/lang/Thread;",
                &[],
            )
            .expect("spawnSecond");
        let thread = as_ref(v.as_ref(), "Thread");
        assert!(
            await_state(
                &mut m,
                thread,
                bdj_vm::thread::ThreadState::Waiting,
                WATCHDOG
            ),
            "the live waiter never reached WAITING"
        );

        m.invoke_static("exec/StaleWork", "notifyIt", "()V", &[])
            .expect("notifyIt");
        assert!(
            await_live(&mut m, 1, WATCHDOG),
            "notify selected the timed-out waiter instead of the live waiter"
        );
        assert_eq!(
            static_int(&mut m, "exec/StaleWork", 2),
            1,
            "the live waiter did not return from wait()"
        );
    }
}

/// An interrupted waiter must leave the wait set too.
#[test]
fn interruption_removes_waiter_before_later_notify() {
    const ROUNDS: usize = 5;
    for _round in 0..ROUNDS {
        let mut a = Assembler::new();
        let (work, first, second) = stale_waiter_fixtures(&mut a, FirstWait::Interrupt);
        let mut m = mon_machine(vec![
            ("exec/StaleWork", work),
            ("exec/Stale$First", first),
            ("exec/Stale$Second", second),
        ]);

        let v = m
            .invoke_static(
                "exec/StaleWork",
                "spawnFirst",
                "()Ljava/lang/Thread;",
                &[],
            )
            .expect("spawnFirst");
        let first_thread = as_ref(v.as_ref(), "Thread");
        assert!(
            await_state(
                &mut m,
                first_thread,
                bdj_vm::thread::ThreadState::Waiting,
                WATCHDOG
            ),
            "the interrupted waiter never reached WAITING"
        );
        m.call_method(first_thread, "interrupt", "()V", &[])
            .expect("interrupt");
        assert!(
            await_live(&mut m, 1, WATCHDOG),
            "the interrupted waiter did not exit"
        );
        assert_eq!(
            static_int(&mut m, "exec/StaleWork", 1),
            1,
            "the first waiter did not catch InterruptedException"
        );

        let v = m
            .invoke_static(
                "exec/StaleWork",
                "spawnSecond",
                "()Ljava/lang/Thread;",
                &[],
            )
            .expect("spawnSecond");
        let second_thread = as_ref(v.as_ref(), "Thread");
        assert!(
            await_state(
                &mut m,
                second_thread,
                bdj_vm::thread::ThreadState::Waiting,
                WATCHDOG
            ),
            "the live waiter never reached WAITING"
        );
        m.invoke_static("exec/StaleWork", "notifyIt", "()V", &[])
            .expect("notifyIt");
        assert!(
            await_live(&mut m, 1, WATCHDOG),
            "notify selected the interrupted waiter instead of the live waiter"
        );
        assert_eq!(
            static_int(&mut m, "exec/StaleWork", 2),
            1,
            "the live waiter did not return from wait()"
        );
    }
}

/// A thread blocked in `Object.wait` must count as stopped, or a collection would wait for it
/// forever.
#[test]
fn stw_round_predicate_satisfied_over_waiter() {
    const ROUNDS: usize = 5;
    for _round in 0..ROUNDS {
        let mut a = Assembler::new();
        let work = a.class("exec/FourWork");
        let waiter = a.class("exec/Four$Waiter");
        let obj = a.class("java/lang/Object");
        let nt_lock_ref = a.name_and_type("LOCK", "Ljava/lang/Object;");
    let lock_ref = a.fieldref(work, nt_lock_ref);
        let nt_done_ref = a.name_and_type("done", "I");
    let done_ref = a.fieldref(work, nt_done_ref);
        let lock_field = Field {
            access: ACC_STATIC,
            name_idx: a.utf8("LOCK"),
            desc_idx: a.utf8("Ljava/lang/Object;"),
        };
        let done_field = Field {
            access: ACC_STATIC,
            name_idx: a.utf8("done"),
            desc_idx: a.utf8("I"),
        };
        let mut cl = Code::new();
        let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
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
        let spawn = spawn_method(&mut a, "spawnWaiter", "exec/Four$Waiter");
        let notify_ref = mref(&mut a, "java/lang/Object", "notify", "()V");
        let mut nd = Code::new();
        nd.op2(GETSTATIC, lock_ref);
        nd.op(DUP);
        nd.op(MONITORENTER);
        nd.op2(GETSTATIC, lock_ref);
        nd.op2(INVOKEVIRTUAL, notify_ref);
        nd.op2(GETSTATIC, lock_ref);
        nd.op(MONITOREXIT);
        nd.op(POP);
        nd.op(RETURN);
        let notify_done = Method::java(
            ACC_PUBLIC | ACC_STATIC,
            a.utf8("notifyDone"),
            a.utf8("()V"),
            3,
            0,
            nd.patch(),
        );
        let work_bytes = a.build(
            work,
            Some(obj),
            ACC_PUBLIC,
            &[lock_field, done_field],
            &[clinit, spawn, notify_done],
        );

        let runnable = a.class("java/lang/Runnable");
        let wait0 = mref(&mut a, "java/lang/Object", "wait", "()V");
        let mut c = Code::new();
        c.op2(GETSTATIC, lock_ref);
        c.op(DUP);
        c.op(MONITORENTER);
        c.op2(GETSTATIC, lock_ref);
        c.op2(INVOKEVIRTUAL, wait0);
        c.op(ICONST_1);
        c.op2(PUTSTATIC, done_ref);
        c.op2(GETSTATIC, lock_ref);
        c.op(MONITOREXIT);
        c.op(POP);
        c.op(RETURN);
        let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 3, 1, c.patch());
        let ctor = object_ctor(&mut a);
        let waiter_bytes = a.build_opts(
            waiter,
            Some(obj),
            ACC_PUBLIC,
            &[],
            &[ctor, run],
            &[runnable],
            52,
        );

        let mut m = mon_machine(vec![
            ("exec/FourWork", work_bytes),
            ("exec/Four$Waiter", waiter_bytes),
        ]);
        // The test runs its own safepoint requests.
        m.set_collect_always(false);
        let v = m
            .invoke_static("exec/FourWork", "spawnWaiter", "()Ljava/lang/Thread;", &[])
            .expect("spawnWaiter");
        let _thread = as_ref(v.as_ref(), "Thread");
        assert!(
            await_state(
                &mut m,
                _thread,
                bdj_vm::thread::ThreadState::Waiting,
                WATCHDOG
            ),
            "the waiter never reached WAITING"
        );
        let deadline = Instant::now() + WATCHDOG;
        while m.stw_gate().blocked_count() < 1 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            m.stw_gate().blocked_count() >= 1,
            "the waiter never registered as blocked"
        );
        let gate = m.stw_gate();
        assert!(gate.request(), "the host initiates the round");
        let deadline = Instant::now() + WATCHDOG;
        while gate.parked_count() + gate.blocked_count() < gate.present_count() - 1
            && Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            gate.parked_count() + gate.blocked_count() >= gate.present_count() - 1,
            "the round was stranded over the waiter (F4)"
        );
        gate.release();
        m.invoke_static("exec/FourWork", "notifyDone", "()V", &[])
            .expect("notifyDone");
        assert!(
            await_live(&mut m, 1, WATCHDOG),
            "the waiter did not exit after the notify"
        );
        assert_eq!(static_int(&mut m, "exec/FourWork", 1), 1, "the waiter finished");
        assert_eq!(m.thread_accounting().live, 1, "the waiter leaked");
    }
}

fn queue2_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Queue2");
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
        Field {
            access: ACC_STATIC,
            name_idx: a.utf8("LOCK"),
            desc_idx: a.utf8("Ljava/lang/Object;"),
        },
    ];
    let nt_lock_ref = a.name_and_type("LOCK", "Ljava/lang/Object;");
    let lock_ref = a.fieldref(this, nt_lock_ref);
    let mut cl = Code::new();
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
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
    a.build(this, Some(obj), ACC_PUBLIC, &fields, &[clinit])
}

fn queue2_refs(a: &mut Assembler) -> (u16, u16, u16, u16) {
    let q = a.class("exec/Queue2");
    let nt_head = a.name_and_type("head", "I");
    let head = a.fieldref(q, nt_head);
    let nt_consumed = a.name_and_type("consumed", "I");
    let consumed = a.fieldref(q, nt_consumed);
    let nt_stop = a.name_and_type("stop", "I");
    let stop = a.fieldref(q, nt_stop);
    let nt_lock = a.name_and_type("LOCK", "Ljava/lang/Object;");
    let lock = a.fieldref(q, nt_lock);
    (head, consumed, stop, lock)
}

/// Per item `synchronized(LOCK) { head++; LOCK.notifyAll() }`, then the same with `stop = 1`.
fn producer2_bytes(items: i32) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Producer2");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let (head_ref, _, stop_ref, lock_ref) = queue2_refs(&mut a);
    let notify_all = mref(&mut a, "java/lang/Object", "notifyAll", "()V");
    let n = a.integer(items);
    let mut c = Code::new();
    c.op(ICONST_0);
    c.op(ISTORE_1); // i = 0
    c.label("loop");
    c.op(ILOAD_1);
    c.op2(LDC_W, n);
    c.branch(IF_ICMPGE, "end");
    c.op2(GETSTATIC, lock_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op2(GETSTATIC, head_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, head_ref);
    c.op2(GETSTATIC, lock_ref);
    c.op2(INVOKEVIRTUAL, notify_all);
    c.op2(GETSTATIC, lock_ref);
    c.op(MONITOREXIT);
    c.op(POP);
    c.op(ILOAD_1);
    c.op(ICONST_1);
    c.op(IADD);
    c.op(ISTORE_1);
    c.branch(GOTO, "loop");
    c.label("end");
    c.op2(GETSTATIC, lock_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op(ICONST_1);
    c.op2(PUTSTATIC, stop_ref);
    c.op2(GETSTATIC, lock_ref);
    c.op2(INVOKEVIRTUAL, notify_all);
    c.op2(GETSTATIC, lock_ref);
    c.op(MONITOREXIT);
    c.op(POP);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 4, 2, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

/// `synchronized(LOCK) { while (consumed >= head && !stop) LOCK.wait(); consumed++ }`
fn consumer2_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Consumer2");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let (head_ref, consumed_ref, stop_ref, lock_ref) = queue2_refs(&mut a);
    let wait0 = mref(&mut a, "java/lang/Object", "wait", "()V");
    let mut c = Code::new();
    c.op2(GETSTATIC, lock_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.label("top");
    c.op2(GETSTATIC, consumed_ref);
    c.op2(GETSTATIC, head_ref);
    c.branch(IF_ICMPGE, "check");
    c.label("body");
    c.op2(GETSTATIC, consumed_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, consumed_ref);
    c.branch(GOTO, "top");
    c.label("check");
    c.op2(GETSTATIC, stop_ref);
    c.branch(IFNE, "done");
    c.op2(GETSTATIC, lock_ref);
    c.op2(INVOKEVIRTUAL, wait0);
    c.branch(GOTO, "top");
    c.label("done");
    c.op2(GETSTATIC, lock_ref);
    c.op(MONITOREXIT);
    c.op(POP);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 3, 1, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(this, Some(obj), ACC_PUBLIC, &[], &[ctor, run], &[runnable], 52)
}

fn queue_work_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let work = a.class("exec/QueueWork");
    let obj = a.class("java/lang/Object");
    let spawn_p = spawn_method(&mut a, "spawnProducer", "exec/Producer2");
    let spawn_c = spawn_method(&mut a, "spawnConsumer", "exec/Consumer2");
    a.build(
        work,
        Some(obj),
        ACC_PUBLIC,
        &[],
        &[spawn_p, spawn_c],
    )
}

#[test]
fn bdj_queue_wait_notify() {
    const ITEMS: i32 = 20;
    const ROUNDS: usize = 5;
    for _round in 0..ROUNDS {
        let mut m = mon_machine(vec![
            ("exec/Queue2", queue2_bytes()),
            ("exec/Producer2", producer2_bytes(ITEMS)),
            ("exec/Consumer2", consumer2_bytes()),
            ("exec/QueueWork", queue_work_bytes()),
        ]);
        let v = m
            .invoke_static(
                "exec/QueueWork",
                "spawnConsumer",
                "()Ljava/lang/Thread;",
                &[],
            )
            .expect("spawnConsumer");
        let consumer = as_ref(v.as_ref(), "Thread");
        let v = m
            .invoke_static(
                "exec/QueueWork",
                "spawnProducer",
                "()Ljava/lang/Thread;",
                &[],
            )
            .expect("spawnProducer");
        let producer = as_ref(v.as_ref(), "Thread");

        m.call_method(consumer, "join", "(J)V", &[Value::Long(10_000)])
            .expect("join consumer");
        m.call_method(producer, "join", "(J)V", &[Value::Long(10_000)])
            .expect("join producer");
        assert!(
            await_live(&mut m, 1, WATCHDOG),
            "a queue thread did not exit"
        );

        assert_eq!(static_int(&mut m, "exec/Queue2", 0), ITEMS, "head");
        assert_eq!(
            static_int(&mut m, "exec/Queue2", 1),
            ITEMS,
            "consumed must equal head: a clean drain"
        );
        assert_eq!(static_int(&mut m, "exec/Queue2", 2), 1, "the sentinel");
        assert_eq!(m.thread_accounting().live, 1, "a queue thread leaked");
    }
}
