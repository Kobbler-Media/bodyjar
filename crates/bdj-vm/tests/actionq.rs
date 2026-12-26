//! A callback queue (a consumer thread on wait/notify), hand-assembled as
//! Java classes so the garbage collector sees the whole queue. Every wait has a time limit.

#![allow(dead_code)]
#![allow(unused_imports)]

use std::time::{Duration, Instant};

use bdj_vm::{ClassLoader, Machine, MapClassLoader, Value};
mod common;
use common::{Assembler, Field, Method};

const ALOAD_0: u8 = 0x2a;
const ASTORE_0: u8 = 0x4b;
const ALOAD_1: u8 = 0x2b;
const ASTORE_1: u8 = 0x4c;
const ICONST_0: u8 = 0x03;
const ICONST_1: u8 = 0x04;
const IADD: u8 = 0x60;
const IRETURN: u8 = 0xac;
const IFNE: u8 = 0x9a;
const IFNULL: u8 = 0xc6;
const GOTO: u8 = 0xa7;
const RETURN: u8 = 0xb1;
const ARETURN: u8 = 0xb0;
const DUP: u8 = 0x59;
const POP: u8 = 0x57;
const ACONST_NULL: u8 = 0x01;
const NEW: u8 = 0xbb;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKEVIRTUAL: u8 = 0xb6;
const GETSTATIC: u8 = 0xb2;
const PUTSTATIC: u8 = 0xb3;
const PUTFIELD: u8 = 0xb5;
const GETFIELD: u8 = 0xb4;
const MONITORENTER: u8 = 0xc2;
const MONITOREXIT: u8 = 0xc3;
const LDC2_W: u8 = 0x14;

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

fn mon_object_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("java/lang/Object");
    let init = Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 0, 1, vec![RETURN]);
    let nat = ACC_PUBLIC | 0x0100; // ACC_NATIVE
    let wait0 = Method::native(nat, a.utf8("wait"), a.utf8("()V"));
    let notify_all = Method::native(nat, a.utf8("notifyAll"), a.utf8("()V"));
    a.build(
        this,
        None,
        ACC_PUBLIC,
        &[],
        &[init, wait0, notify_all],
    )
}

fn aq_machine(extra: Vec<(&'static str, Vec<u8>)>) -> Machine {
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

/// A clean `void` return from `call_method` shows up as an error that counts as success here.
fn host_void(m: &mut Machine, recv: bdj_vm::mem::JRef, name: &str, desc: &str, args: &[Value], what: &str) {
    let r = m.call_method(recv, name, desc, args);
    let ok = match &r {
        Err(bdj_vm::VmError::Java(bdj_vm::JavaFault::IncompatibleClassChangeError { what })) => {
            what.ends_with("returned void")
        }
        _ => r.is_ok(),
    };
    if !ok {
        panic!("{what}: {r:?}");
    }
}

fn as_ref(v: &Value, what: &str) -> bdj_vm::mem::JRef {
    match v {
        Value::Ref(r) => *r,
        other => panic!("expected a {what} reference, got {other:?}"),
    }
}

fn as_int(v: &Value, what: &str) -> i32 {
    match v {
        Value::Int(n) => *n,
        other => panic!("expected a {what} int, got {other:?}"),
    }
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

fn queue_fieldrefs(a: &mut Assembler) -> (u16, u16, u16) {
    let q = a.class("exec/ActionQ");
    let nt_term = a.name_and_type("terminated", "Z");
    let nt_actions = a.name_and_type("actions", "Ljava/util/LinkedList;");
    let nt_thread = a.name_and_type("thread", "Ljava/lang/Thread;");
    let term = a.fieldref(q, nt_term);
    let actions = a.fieldref(q, nt_actions);
    let thread = a.fieldref(q, nt_thread);
    (term, actions, thread)
}

/// `exec/ActionQ implements Runnable`:
///
/// ```text
/// private boolean terminated = false;
/// private Thread thread;
/// private LinkedList actions = new LinkedList();
///
/// run() {
///   while (true) {
///     Object action;
///     synchronized (actions) {
///       while (actions.isEmpty()) actions.wait();
///       action = actions.removeFirst();
///     }
///     if (action == null) return;
///     processed++;
///   }
/// }
/// put(o)     { synchronized (actions) { if (!terminated) {
///                  actions.addLast(o); actions.notifyAll(); } } }
/// shutdown() { synchronized (actions) { terminated = true;
///                  actions.addLast(null); actions.notifyAll(); }
///              thread.join(5000); }  // timed, so a stuck consumer fails the test
/// ```
fn actionq_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/ActionQ");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let (term_ref, actions_ref, thread_ref) = queue_fieldrefs(&mut a);

    // The field references above assume this declaration order.
    let fields = vec![
        Field {
            access: 0x0002,
            name_idx: a.utf8("terminated"),
            desc_idx: a.utf8("Z"),
        },
        Field {
            access: 0x0002,
            name_idx: a.utf8("actions"),
            desc_idx: a.utf8("Ljava/util/LinkedList;"),
        },
        Field {
            access: 0x0002,
            name_idx: a.utf8("thread"),
            desc_idx: a.utf8("Ljava/lang/Thread;"),
        },
        Field {
            access: ACC_STATIC,
            name_idx: a.utf8("processed"),
            desc_idx: a.utf8("I"),
        },
    ];
    let nt_processed = a.name_and_type("processed", "I");
    let processed_ref = a.fieldref(this, nt_processed);

    let ll_init = mref(&mut a, "java/util/LinkedList", "<init>", "()V");
    let ll_cls = a.class("java/util/LinkedList");
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op2(NEW, ll_cls);
    c.op(DUP);
    c.op2(INVOKESPECIAL, ll_init);
    c.op2(PUTFIELD, actions_ref);
    c.op(RETURN);
    let ctor = Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 2, 1, c.patch());

    let is_empty = mref(&mut a, "java/util/LinkedList", "isEmpty", "()Z");
    let wait0 = mref(&mut a, "java/lang/Object", "wait", "()V");
    let remove_first = mref(
        &mut a,
        "java/util/LinkedList",
        "removeFirst",
        "()Ljava/lang/Object;",
    );
    let mut c = Code::new();
    c.label("top");
    c.op(ALOAD_0);
    c.op2(GETFIELD, actions_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.label("wait_loop");
    c.op(ALOAD_0);
    c.op2(GETFIELD, actions_ref);
    c.op2(INVOKEVIRTUAL, is_empty);
    c.branch(IFNE, "wait");
    c.branch(GOTO, "body");
    c.label("wait");
    c.op(ALOAD_0);
    c.op2(GETFIELD, actions_ref);
    c.op2(INVOKEVIRTUAL, wait0);
    c.branch(GOTO, "wait_loop");
    c.label("body");
    c.op(ALOAD_0);
    c.op2(GETFIELD, actions_ref);
    c.op2(INVOKEVIRTUAL, remove_first);
    c.op(ASTORE_1);
    c.op(MONITOREXIT);
    c.op(ALOAD_1);
    c.branch(IFNULL, "done");
    c.branch(GOTO, "process");
    c.label("done");
    c.op(RETURN);
    c.label("process");
    c.op2(GETSTATIC, processed_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, processed_ref);
    c.branch(GOTO, "top");
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 3, 2, c.patch());

    let add_last = mref(
        &mut a,
        "java/util/LinkedList",
        "addLast",
        "(Ljava/lang/Object;)V",
    );
    let notify_all = mref(&mut a, "java/lang/Object", "notifyAll", "()V");
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op2(GETFIELD, actions_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op(ALOAD_0);
    c.op2(GETFIELD, term_ref);
    c.branch(IFNE, "put_skip");
    c.op(ALOAD_0);
    c.op2(GETFIELD, actions_ref);
    c.op(ALOAD_1);
    c.op2(INVOKEVIRTUAL, add_last);
    c.op(ALOAD_0);
    c.op2(GETFIELD, actions_ref);
    c.op2(INVOKEVIRTUAL, notify_all);
    c.label("put_skip");
    c.op(MONITOREXIT);
    c.op(RETURN);
    let put = Method::java(
        ACC_PUBLIC,
        a.utf8("put"),
        a.utf8("(Ljava/lang/Object;)V"),
        2,
        2,
        c.patch(),
    );

    let join = mref(&mut a, "java/lang/Thread", "join", "(J)V");
    let join_ms = a.long(5_000);
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op2(GETFIELD, actions_ref);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op(ALOAD_0);
    c.op(ICONST_1);
    c.op2(PUTFIELD, term_ref);
    c.op(ALOAD_0);
    c.op2(GETFIELD, actions_ref);
    c.op(ACONST_NULL);
    c.op2(INVOKEVIRTUAL, add_last);
    c.op(ALOAD_0);
    c.op2(GETFIELD, actions_ref);
    c.op2(INVOKEVIRTUAL, notify_all);
    c.op(MONITOREXIT);
    c.op(ALOAD_0);
    c.op2(GETFIELD, thread_ref);
    c.op(LDC2_W);
    c.bytes.extend_from_slice(&join_ms.to_be_bytes());
    c.op2(INVOKEVIRTUAL, join);
    c.op(RETURN);
    let shutdown = Method::java(
        ACC_PUBLIC,
        a.utf8("shutdown"),
        a.utf8("()V"),
        3,
        1,
        c.patch(),
    );

    let t_cls = a.class("java/lang/Thread");
    let t_init = mref(&mut a, "java/lang/Thread", "<init>", "(Ljava/lang/Runnable;)V");
    let set_daemon = mref(&mut a, "java/lang/Thread", "setDaemon", "(Z)V");
    let start = mref(&mut a, "java/lang/Thread", "start", "()V");
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op2(NEW, t_cls);
    c.op(DUP);
    c.op(ALOAD_0);
    c.op2(INVOKESPECIAL, t_init);
    c.op2(PUTFIELD, thread_ref);
    c.op(ALOAD_0);
    c.op2(GETFIELD, thread_ref);
    c.op(ICONST_1);
    c.op2(INVOKEVIRTUAL, set_daemon);
    c.op(ALOAD_0);
    c.op2(GETFIELD, thread_ref);
    c.op2(INVOKEVIRTUAL, start);
    c.op(RETURN);
    let start_thread = Method::java(
        ACC_PUBLIC,
        a.utf8("startThread"),
        a.utf8("()V"),
        3,
        1,
        c.patch(),
    );

    let nt_init = a.name_and_type("<init>", "()V");
    let self_init = a.methodref(this, nt_init);
    let start_thread_ref = mref(&mut a, "exec/ActionQ", "startThread", "()V");
    let mut c = Code::new();
    c.op2(NEW, this);
    c.op(DUP);
    c.op2(INVOKESPECIAL, self_init);
    c.op(ASTORE_0);
    c.op(ALOAD_0);
    c.op2(INVOKEVIRTUAL, start_thread_ref);
    c.op(ALOAD_0);
    c.op(ARETURN);
    let create = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("create"),
        a.utf8("()Lexec/ActionQ;"),
        2,
        1,
        c.patch(),
    );

    let methods = vec![ctor, run, put, shutdown, start_thread, create];
    a.build_opts(
        this,
        Some(obj),
        ACC_PUBLIC,
        &fields,
        &methods,
        &[runnable],
        52,
    )
}

#[test]
fn bdj_action_queue_acceptance() {
    const ITEMS: i32 = 8;
    const WATCHDOG: Duration = Duration::from_secs(5);
    let mut m = aq_machine(vec![("exec/ActionQ", actionq_bytes())]);

    let queue = {
        let v = m
            .invoke_static("exec/ActionQ", "create", "()Lexec/ActionQ;", &[])
            .expect("create");
        as_ref(&v.unwrap(), "ActionQ")
    };

    assert!(
        common::wait_until(&mut m, |m| m.thread_accounting().live == 2, WATCHDOG),
        "the consumer thread never started"
    );

    for i in 0..ITEMS {
        let s = m.new_string_obj(&format!("action-{i}")).expect("string");
        host_void(&mut m, queue, "put", "(Ljava/lang/Object;)V", &[Value::Ref(s)], "put");
    }

    assert!(
        common::wait_until(
            &mut m,
            |m| static_int(m, "exec/ActionQ", "processed") == ITEMS,
            WATCHDOG
        ),
        "the consumer did not drain the queue"
    );
    println!(
        "DEBUG live={} processed={}",
        m.thread_accounting().live,
        static_int(&mut m, "exec/ActionQ", "processed")
    );

    host_void(&mut m, queue, "shutdown", "()V", &[], "shutdown");
    assert_eq!(
        m.thread_accounting().live,
        1,
        "the consumer thread leaked past shutdown"
    );

    // The queue is terminated, so this put must be skipped.
    let s = m.new_string_obj("late").expect("string");
    host_void(
        &mut m,
        queue,
        "put",
        "(Ljava/lang/Object;)V",
        &[Value::Ref(s)],
        "put after shutdown must skip, not block",
    );
    assert_eq!(
        static_int(&mut m, "exec/ActionQ", "processed"),
        ITEMS,
        "a late put was processed"
    );
}

#[test]
fn bdj_action_queue_churn_rounds() {
    const ROUNDS: i32 = 4;
    const ITEMS: i32 = 6;
    const WATCHDOG: Duration = Duration::from_secs(10);
    let mut m = aq_machine(vec![("exec/ActionQ", actionq_bytes())]);
    let queue = {
        let v = m
            .invoke_static("exec/ActionQ", "create", "()Lexec/ActionQ;", &[])
            .expect("create");
        as_ref(&v.unwrap(), "ActionQ")
    };
    assert!(
        common::wait_until(&mut m, |m| m.thread_accounting().live == 2, WATCHDOG),
        "the consumer thread never started"
    );
    for r in 0..ROUNDS {
        for i in 0..ITEMS {
            let s = m
                .new_string_obj(&format!("r{r}-a{i}"))
                .expect("string");
            host_void(&mut m, queue, "put", "(Ljava/lang/Object;)V", &[Value::Ref(s)], "put");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(
            common::wait_until(
                &mut m,
                |m| static_int(m, "exec/ActionQ", "processed") == (r + 1) * ITEMS,
                WATCHDOG
            ),
            "round {r} did not drain"
        );
    }
    host_void(&mut m, queue, "shutdown", "()V", &[], "shutdown");
    assert_eq!(
        m.thread_accounting().live,
        1,
        "the consumer thread leaked past shutdown"
    );
}