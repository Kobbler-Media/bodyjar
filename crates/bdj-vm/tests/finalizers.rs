//! Finalizers and resurrection, through the interpreter and directly on `MemoryCore`. Every wait
//! has a time limit.

use std::time::{Duration, Instant};

use bdj_vm::{Machine, MapClassLoader, Value};
mod common;
use common::{Assembler, Field, Method};

const WATCHDOG: Duration = Duration::from_secs(10);

const ACONST_NULL: u8 = 0x01;
const ICONST_0: u8 = 0x03;
const ICONST_1: u8 = 0x04;
const ILOAD_0: u8 = 0x1a;
const ISTORE_0: u8 = 0x3b;
const SIPUSH: u8 = 0x11;
const NEWARRAY: u8 = 0xbc;
const IADD: u8 = 0x60;
const IINC: u8 = 0x84;
const IF_ICMPGE: u8 = 0xa3;
const GOTO: u8 = 0xa7;
const ALOAD_0: u8 = 0x2a;
const POP: u8 = 0x57;
const DUP: u8 = 0x59;
const NEW: u8 = 0xbb;
const INVOKESPECIAL: u8 = 0xb7;
const GETSTATIC: u8 = 0xb2;
const PUTSTATIC: u8 = 0xb3;
const RETURN: u8 = 0xb1;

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

/// A `java/lang/Object` with a no-op `finalize`, as in a JDK. That one alone does not make a
/// class finalizable.
fn fin_object_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("java/lang/Object");
    let init = Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 0, 1, vec![RETURN]);
    let fin = Method::java(
        ACC_PUBLIC,
        a.utf8("finalize"),
        a.utf8("()V"),
        0,
        1,
        vec![RETURN],
    );
    a.build(this, None, ACC_PUBLIC, &[], &[init, fin])
}

/// `Fin`'s statics are `count` (Holder finalizations), `res` (Res finalizations) and `keep` (the
/// resurrected object). `dropOne` and `makeRes` create an object and drop it at once. `churn`
/// allocates about 2 MiB of garbage, past `min_gc_bytes`, so a collection runs inside its loop.
fn fin_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("Fin");
    let holder = a.class("Fin/Holder");
    let holder_init = mref(&mut a, "Fin/Holder", "<init>", "()V");
    let res = a.class("Fin/Res");
    let res_init = mref(&mut a, "Fin/Res", "<init>", "()V");
    let obj = a.class("java/lang/Object");

    let keep_ref = {
        let c = a.class("Fin");
        let n = a.name_and_type("keep", "Ljava/lang/Object;");
        a.fieldref(c, n)
    };

    let fields = &[
        Field {
            access: ACC_PUBLIC | ACC_STATIC,
            name_idx: a.utf8("count"),
            desc_idx: a.utf8("I"),
        },
        Field {
            access: ACC_PUBLIC | ACC_STATIC,
            name_idx: a.utf8("keep"),
            desc_idx: a.utf8("Ljava/lang/Object;"),
        },
        Field {
            access: ACC_PUBLIC | ACC_STATIC,
            name_idx: a.utf8("res"),
            desc_idx: a.utf8("I"),
        },
    ];

    let mut c = Code::new();
    c.op2(NEW, holder);
    c.op(DUP);
    c.op2(INVOKESPECIAL, holder_init);
    c.op(POP);
    c.op(RETURN);
    let drop_one = Method::java(ACC_PUBLIC | ACC_STATIC, a.utf8("dropOne"), a.utf8("()V"), 1, 0, c.patch());

    let mut c = Code::new();
    c.op2(NEW, res);
    c.op(DUP);
    c.op2(INVOKESPECIAL, res_init);
    c.op(POP);
    c.op(RETURN);
    let make_res = Method::java(ACC_PUBLIC | ACC_STATIC, a.utf8("makeRes"), a.utf8("()V"), 1, 0, c.patch());

    let mut c = Code::new();
    c.op(ACONST_NULL);
    c.op2(PUTSTATIC, keep_ref);
    c.op(RETURN);
    let clear_keep = Method::java(ACC_PUBLIC | ACC_STATIC, a.utf8("clearKeep"), a.utf8("()V"), 1, 0, c.patch());

    let mut c = Code::new();
    c.op(ICONST_0);
    c.op(ISTORE_0);
    c.label("loop");
    c.op(ILOAD_0);
    c.op2(SIPUSH, 512);
    c.branch(IF_ICMPGE, "end");
    c.op2(SIPUSH, 1024);
    c.op1(NEWARRAY, 10); // T_INT
    c.op(POP);
    c.op1(IINC, 0);
    c.bytes.push(1); // increment
    c.branch(GOTO, "loop");
    c.label("end");
    c.op(RETURN);
    let churn = Method::java(ACC_PUBLIC | ACC_STATIC, a.utf8("churn"), a.utf8("()V"), 2, 1, c.patch());

    a.build(this, Some(obj), ACC_PUBLIC, fields, &[drop_one, make_res, clear_keep, churn])
}

fn holder_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("Fin/Holder");
    let obj = a.class("java/lang/Object");
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
    let count_ref = { let c = a.class("Fin"); let n = a.name_and_type("count", "I"); a.fieldref(c, n) };

    let init = {
        let mut c = Code::new();
        c.op(ALOAD_0);
        c.op2(INVOKESPECIAL, obj_init);
        c.op(RETURN);
        Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, c.patch())
    };
    let fin_m = {
        let mut c = Code::new();
        c.op2(GETSTATIC, count_ref);
        c.op(ICONST_1);
        c.op(IADD);
        c.op2(PUTSTATIC, count_ref);
        c.op(RETURN);
        Method::java(ACC_PUBLIC, a.utf8("finalize"), a.utf8("()V"), 2, 1, c.patch())
    };
    let ping = Method::java(ACC_PUBLIC, a.utf8("ping"), a.utf8("()V"), 0, 1, vec![RETURN]);
    a.build(this, Some(obj), ACC_PUBLIC, &[], &[init, fin_m, ping])
}

fn res_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("Fin/Res");
    let obj = a.class("java/lang/Object");
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
    let keep_ref = { let c = a.class("Fin"); let n = a.name_and_type("keep", "Ljava/lang/Object;"); a.fieldref(c, n) };
    let res_ref = { let c = a.class("Fin"); let n = a.name_and_type("res", "I"); a.fieldref(c, n) };

    let init = {
        let mut c = Code::new();
        c.op(ALOAD_0);
        c.op2(INVOKESPECIAL, obj_init);
        c.op(RETURN);
        Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, c.patch())
    };
    let fin_m = {
        let mut c = Code::new();
        c.op(ALOAD_0);
        c.op2(PUTSTATIC, keep_ref);
        c.op2(GETSTATIC, res_ref);
        c.op(ICONST_1);
        c.op(IADD);
        c.op2(PUTSTATIC, res_ref);
        c.op(RETURN);
        Method::java(ACC_PUBLIC, a.utf8("finalize"), a.utf8("()V"), 2, 1, c.patch())
    };
    let ping = Method::java(ACC_PUBLIC, a.utf8("ping"), a.utf8("()V"), 0, 1, vec![RETURN]);
    a.build(this, Some(obj), ACC_PUBLIC, &[], &[init, fin_m, ping])
}

fn plain_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("Fin/Plain");
    let obj = a.class("java/lang/Object");
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
    let init = {
        let mut c = Code::new();
        c.op(ALOAD_0);
        c.op2(INVOKESPECIAL, obj_init);
        c.op(RETURN);
        Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, c.patch())
    };
    let drop = {
        let plain = a.class("Fin/Plain");
        let plain_init = mref(&mut a, "Fin/Plain", "<init>", "()V");
        let mut c = Code::new();
        c.op2(NEW, plain);
        c.op(DUP);
        c.op2(INVOKESPECIAL, plain_init);
        c.op(POP);
        c.op(RETURN);
        Method::java(ACC_PUBLIC | ACC_STATIC, a.utf8("dropOne"), a.utf8("()V"), 1, 0, c.patch())
    };
    a.build(this, Some(obj), ACC_PUBLIC, &[], &[init, drop])
}

fn fin_machine(extra: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", fin_object_bytes());
    for (name, bytes) in extra {
        loader.insert(name, bytes);
    }
    let mut machine = Machine::new(Box::new(loader));
    machine.attach_current_thread("main");
    machine
}

fn two_worlds_machine() -> Machine {
    fin_machine(vec![
        ("Fin", fin_bytes()),
        ("Fin/Holder", holder_bytes()),
        ("Fin/Res", res_bytes()),
        ("Fin/Plain", plain_bytes()),
    ])
}

fn static_int(m: &mut Machine, class: &str, k: usize) -> i32 {
    let entry = m.load_class(class).expect(class);
    let statics = entry.statics.lock().unwrap().clone();
    match statics.get(k) {
        Some(Value::Int(n)) => *n,
        other => panic!("{class} static {k}: expected an int, got {other:?}"),
    }
}

fn static_ref(m: &mut Machine, class: &str, k: usize) -> bdj_vm::mem::JRef {
    let entry = m.load_class(class).expect(class);
    let statics = entry.statics.lock().unwrap().clone();
    match statics.get(k) {
        Some(Value::Ref(r)) => *r,
        other => panic!("{class} static {k}: expected a reference, got {other:?}"),
    }
}

fn await_static(m: &mut Machine, class: &str, k: usize, target: i32, what: &str) {
    let deadline = Instant::now() + WATCHDOG;
    loop {
        if static_int(m, class, k) >= target {
            return;
        }
        if Instant::now() > deadline {
            panic!("watchdog fired waiting for {what} ({class}.{k} == {target})");
        }
        common::pause(m);
    }
}

fn await_stale(m: &mut Machine, r: bdj_vm::mem::JRef, what: &str) {
    let deadline = Instant::now() + WATCHDOG;
    loop {
        if m.memory().resolve(r).is_err() {
            return;
        }
        if Instant::now() > deadline {
            panic!("watchdog fired waiting for {what} (handle went stale)");
        }
        common::pause(m);
    }
}

/// A clean `void` return shows up as an error from `call_method` that counts as success here.
fn ping(m: &mut Machine, r: bdj_vm::mem::JRef, what: &str) {
    match m.call_method(r, "ping", "()V", &[]) {
        Ok(_) => {}
        Err(bdj_vm::VmError::Java(bdj_vm::JavaFault::IncompatibleClassChangeError {
            what: msg,
        })) if msg.ends_with("returned void") => {}
        Err(e) => panic!("{what}: resurrected object unreadable: {e:?}"),
    }
}

#[test]
fn two_pass_finalization() {
    for round in 0..5 {
        let mut m = two_worlds_machine();
        let printed = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let output = std::sync::Arc::clone(&printed);
        let sink: bdj_vm::OutputSink = std::sync::Arc::new(move |s: &str| output.lock().unwrap().push_str(s));
        m.set_output_sink(std::sync::Arc::new(sink));
        for i in 1..=6 {
            m.invoke_static("Fin", "dropOne", "()V", &[])
                .unwrap_or_else(|e| panic!("dropOne: {e:?}"));
            m.invoke_static("Fin", "churn", "()V", &[])
                .unwrap_or_else(|e| panic!("churn: {e:?}"));
            await_static(&mut m, "Fin", 0, i, &format!("round {round}: finalize #{i}"));
            assert!(
                m.finalization_queue_len() == 0,
                "round {round}: the finalizer queue must drain ({} left)",
                m.finalization_queue_len()
            );
        }
        // Only the main and Finalizer threads are alive.
        assert_eq!(
            m.thread_accounting().live, 2,
            "round {round}: main + the Finalizer daemon"
        );
        // The last object is let go only after its `finalize()` has returned.
        let deadline = Instant::now() + WATCHDOG;
        while m.memory().pending_finalization() > 0 {
            assert!(Instant::now() < deadline, "round {round}: no block may stay held after finalization");
            common::pause(&mut m);
        }
        assert_eq!(*printed.lock().unwrap(), "");
        m.stop_finalizer();
    }
}

#[test]
fn dropping_the_machine_ends_the_finalizer_thread() {
    let mut m = two_worlds_machine();
    m.invoke_static("Fin", "dropOne", "()V", &[]).expect("dropOne");
    m.invoke_static("Fin", "churn", "()V", &[]).expect("churn");
    await_static(&mut m, "Fin", 0, 1, "a finalization");
    let session = m.stw_gate();
    drop(m);
    let deadline = Instant::now() + WATCHDOG;
    while std::sync::Arc::strong_count(&session) > 1 {
        assert!(Instant::now() < deadline, "the finalizer thread still holds the session");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn resurrection_survives_then_collects() {
    for round in 0..5 {
        let mut m = two_worlds_machine();
        m.invoke_static("Fin", "makeRes", "()V", &[]).expect("makeRes");
        m.invoke_static("Fin", "churn", "()V", &[]).expect("churn");
        await_static(&mut m, "Fin", 2, 1, &format!("round {round}: resurrection finalize"));
        let keep = static_ref(&mut m, "Fin", 1);
        assert!(!keep.is_null(), "round {round}: keep must hold the object");

        assert!(
            m.memory().resolve(keep).is_ok(),
            "round {round}: the resurrected object's handle must stay live"
        );
        ping(&mut m, keep, &format!("round {round}"));

        m.invoke_static("Fin", "churn", "()V", &[]).expect("churn");
        m.invoke_static("Fin", "churn", "()V", &[]).expect("churn");
        ping(&mut m, keep, &format!("round {round}: resurrection did not survive"));
        assert_eq!(
            m.memory().pending_finalization(),
            0,
            "round {round}: finalize ran at most once: no re-enqueue"
        );

        m.invoke_static("Fin", "clearKeep", "()V", &[]).expect("clearKeep");
        m.invoke_static("Fin", "churn", "()V", &[]).expect("churn");
        await_stale(&mut m, keep, &format!("round {round}: post-resurrection collection"));
        m.stop_finalizer();
    }
}

#[test]
fn no_finalize_leaves_the_path_unchanged() {
    for round in 0..5 {
        let mut m = two_worlds_machine();
        let gc_before = m.memory().snapshot().gc_count;
        for _ in 0..4 {
            m.invoke_static("Fin/Plain", "dropOne", "()V", &[])
                .expect("Plain.dropOne");
            m.invoke_static("Fin", "churn", "()V", &[]).expect("churn");
        }
        assert!(
            m.memory().snapshot().gc_count > gc_before,
            "round {round}: the GC must have run (the churn is real)"
        );
        assert_eq!(
            m.finalization_queue_len(),
            0,
            "round {round}: nothing may be enqueued without a finalize() override"
        );
        assert_eq!(
            m.memory().pending_finalization(),
            0,
            "round {round}: nothing may stay held"
        );
        assert_eq!(
            m.thread_accounting().live, 1,
            "round {round}: the Finalizer daemon must never spawn"
        );
    }
}

#[test]
fn heap_level_handoff_and_second_pass() {
    use bdj_vm::mem::{HeapConfig, MemoryCore};

    let mut mem = MemoryCore::new(HeapConfig::default());
    let finalizable: std::collections::HashSet<u32> = [1u32].into_iter().collect();

    let obj = mem.alloc(32, 1, &[]).expect("alloc finalizable");
    let plain = mem.alloc(32, 2, &[]).expect("alloc plain");
    assert!(!obj.is_null() && !plain.is_null());

    // Allocate past `min_gc_bytes` so that a collection runs.
    mem.alloc(2 * 1024 * 1024, 2, &[]).expect("churn");

    let (_report, queued) = mem
        .collect_if_needed_finalize(&[], &finalizable)
        .expect("the pressure fired");
    assert_eq!(queued.len(), 1, "only the finalizable class enqueues");
    assert_eq!(
        mem.pending_finalization(),
        1,
        "the enqueued block is held, not swept"
    );

    mem.finalize_completed(queued[0]).expect("finalize_completed");
    assert_eq!(mem.pending_finalization(), 0, "nothing stays held");
    assert!(
        mem.resolve(queued[0]).is_ok(),
        "the demoted handle stays live"
    );

    // A finalized object is collected, not queued again.
    mem.alloc(2 * 1024 * 1024, 2, &[]).expect("churn 2");
    let (_report2, queued2) = mem
        .collect_if_needed_finalize(&[], &finalizable)
        .expect("the pressure fired again");
    assert!(queued2.is_empty(), "finalize ran at most once: no re-enqueue");
    assert_eq!(
        mem.snapshot().bytes_in_use, 0,
        "both objects swept: the held block went with the second pass"
    );
    assert!(mem.resolve(obj).is_err(), "the dead object's handle is stale");
    assert!(mem.resolve(queued[0]).is_err(), "the finalized handle is reclaimed");
}

/// `finalize` may still use everything its object refers to.
#[test]
fn a_queued_object_keeps_what_it_refers_to() {
    use bdj_vm::mem::{HeapConfig, MemoryCore};

    let mut mem = MemoryCore::new(HeapConfig::default());
    let finalizable = [1u32].into_iter().collect();
    let (dying, middle, leaf) =
        (mem.alloc(8, 1, &[8]).unwrap(), mem.alloc(8, 2, &[8]).unwrap(), mem.alloc(8, 2, &[]).unwrap());
    for (from, to) in [(dying, middle), (middle, leaf)] {
        let to = mem.resolve(to).unwrap();
        mem.write_word(from, 8, to).unwrap();
    }
    mem.write_word(leaf, 8, 77).unwrap();
    for round in 0..2 {
        mem.alloc(2 * 1024 * 1024, 2, &[]).unwrap();
        let (_, queued) = mem.collect_if_needed_finalize(&[], &finalizable).expect("the pressure fired");
        assert_eq!(queued.len(), 1 - round);
        assert_eq!(mem.read_word(leaf, 8).ok(), Some(77), "round {round}");
        queued.iter().for_each(|&q| assert_eq!(q, dying, "references keep comparing equal"));
    }
    mem.finalize_completed(dying).unwrap();
    mem.alloc(2 * 1024 * 1024, 2, &[]).unwrap();
    mem.collect_if_needed_finalize(&[], &finalizable).expect("the pressure fired");
    assert_eq!(mem.snapshot().bytes_in_use, 0);
}

#[test]
fn empty_finalizable_set_is_the_old_path() {
    use bdj_vm::mem::{HeapConfig, MemoryCore};

    let mut mem = MemoryCore::new(HeapConfig::default());
    mem.alloc(32, 1, &[]).expect("alloc");
    {
        let mut h = mem.heap_lock().lock();
        h.collect(&[]);
        assert_eq!(h.pending_finalization(), 0);
    }
    assert_eq!(mem.snapshot().bytes_in_use, 0, "plain garbage collected");
}