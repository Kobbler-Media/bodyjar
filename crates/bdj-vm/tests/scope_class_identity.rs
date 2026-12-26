//! Every way to get a `Class` object, and static synchronized entry, must tell apart two class
//! loader scopes that define the same class name.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use bdj_vm::mem::JRef;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{Machine, MapClassLoader, Value};
use common::{Assembler, Method};

const ACC_PUBLIC: u16 = 0x0001;
const ACC_STATIC: u16 = 0x0008;
const ACC_SYNCHRONIZED: u16 = 0x0020;
const ACC_NATIVE: u16 = 0x0100;
const CLASS_DESC: &str = "()Ljava/lang/Class;";

fn ldc(index: u16) -> Vec<u8> {
    if index <= u8::MAX as u16 {
        vec![0x12, index as u8]
    } else {
        vec![0x13, (index >> 8) as u8, index as u8]
    }
}

fn push_index(code: &mut Vec<u8>, index: u16) {
    code.extend_from_slice(&index.to_be_bytes());
}

/// `t/Probe` with three static class-returning methods:
///
/// * `ldcClass`: `ldc t/Probe`;
/// * `getClass`: allocate a `t/Probe` and call `Object.getClass`;
/// * `forName`: call `Class.forName("t/Probe")`.
fn probe_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("t/Probe");
    let object = a.class("java/lang/Object");
    let class_desc = a.utf8(CLASS_DESC);
    let void_desc = a.utf8("()V");
    let init_name = a.utf8("<init>");

    let init_nat = a.name_and_type("<init>", "()V");
    let init_ref = a.methodref(object, init_nat);
    let mut init_code = vec![0x2a, 0xb7];
    push_index(&mut init_code, init_ref);
    init_code.push(0xb1); // return

    let probe_class = a.class("t/Probe");
    let mut ldc_code = ldc(probe_class);
    ldc_code.push(0xb0); // areturn

    let new_probe = a.class("t/Probe");
    let init_nat = a.name_and_type("<init>", "()V");
    let init_ref = a.methodref(new_probe, init_nat);
    let object_class = a.class("java/lang/Object");
    let get_class_nat = a.name_and_type("getClass", CLASS_DESC);
    let get_class_ref = a.methodref(object_class, get_class_nat);
    let mut get_class_code = vec![0xbb];
    push_index(&mut get_class_code, new_probe);
    get_class_code.push(0x59); // dup
    get_class_code.push(0xb7); // invokespecial <init>
    push_index(&mut get_class_code, init_ref);
    get_class_code.push(0xb6); // invokevirtual Object.getClass
    push_index(&mut get_class_code, get_class_ref);
    get_class_code.push(0xb0); // areturn

    let string_utf = a.utf8("t/Probe");
    let string_constant = a.add_string(string_utf);
    let class_class = a.class("java/lang/Class");
    let for_name_nat = a.name_and_type("forName", "(Ljava/lang/String;)Ljava/lang/Class;");
    let for_name_ref = a.methodref(class_class, for_name_nat);
    let mut for_name_code = ldc(string_constant);
    for_name_code.push(0xb8); // invokestatic Class.forName
    push_index(&mut for_name_code, for_name_ref);
    for_name_code.push(0xb0); // areturn

    let methods = vec![
        Method::java(ACC_PUBLIC, init_name, void_desc, 1, 1, init_code),
        Method::java(
            ACC_PUBLIC | ACC_STATIC,
            a.utf8("ldcClass"),
            class_desc,
            1,
            0,
            ldc_code,
        ),
        Method::java(
            ACC_PUBLIC | ACC_STATIC,
            a.utf8("getClass"),
            class_desc,
            2,
            0,
            get_class_code,
        ),
        Method::java(
            ACC_PUBLIC | ACC_STATIC,
            a.utf8("forName"),
            class_desc,
            1,
            0,
            for_name_code,
        ),
    ];
    a.build(this, Some(object), 0x0031, &[], &methods)
}

fn probe_machine() -> (Machine, ScopeId, ScopeId) {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    let mut machine = Machine::new(Box::new(loader));
    common::install_corelib(&mut machine);
    let a = machine.open_scope(ScopeId::ROOT);
    let b = machine.open_scope(ScopeId::ROOT);
    machine.add_host_classes_in(a, [("t/Probe", probe_bytes())]);
    machine.add_host_classes_in(b, [("t/Probe", probe_bytes())]);
    (machine, a, b)
}

fn class_result(machine: &mut Machine, scope: ScopeId, method: &str) -> JRef {
    match machine
        .invoke_static_in(scope, "t/Probe", method, CLASS_DESC, &[])
        .unwrap_or_else(|e| panic!("{method} failed: {e:?}"))
    {
        Some(Value::Ref(reference)) => reference,
        other => panic!("{method} returned {other:?}"),
    }
}

#[test]
fn scoped_ldc_and_getclass_use_the_frame_scope() {
    let (mut machine, a, b) = probe_machine();
    let class_a = machine.class_object_pub_in(a, "t/Probe").unwrap();
    let class_b = machine.class_object_pub_in(b, "t/Probe").unwrap();
    assert_ne!(class_a, class_b);

    for (scope, expected) in [(a, class_a), (b, class_b)] {
        assert_eq!(
            class_result(&mut machine, scope, "ldcClass"),
            expected,
            "ldc must use the executing frame's scope"
        );
        assert_eq!(
            class_result(&mut machine, scope, "getClass"),
            expected,
            "Object.getClass must use the receiver's runtime scope"
        );
    }
    assert_ne!(
        class_result(&mut machine, a, "ldcClass"),
        class_result(&mut machine, b, "ldcClass")
    );
}

#[test]
fn scoped_class_for_name_uses_the_calling_scope() {
    let (mut machine, a, b) = probe_machine();
    let class_a = machine.class_object_pub_in(a, "t/Probe").unwrap();
    let class_b = machine.class_object_pub_in(b, "t/Probe").unwrap();

    assert_eq!(class_result(&mut machine, a, "forName"), class_a);
    assert_eq!(class_result(&mut machine, b, "forName"), class_b);
    assert_ne!(class_a, class_b);
}

fn synchronized_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("t/Sync");
    let object = a.class("java/lang/Object");
    let void = a.utf8("()V");
    let native_access = ACC_PUBLIC | ACC_STATIC | ACC_SYNCHRONIZED | ACC_NATIVE;
    let methods = vec![
        Method::native(native_access, a.utf8("cross"), void),
        Method::native(native_access, a.utf8("same"), void),
    ];
    a.build(this, Some(object), 0x0031, &[], &methods)
}

fn synchronized_machine() -> (Machine, ScopeId, ScopeId) {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    let mut machine = Machine::new(Box::new(loader));
    let a = machine.open_scope(ScopeId::ROOT);
    let b = machine.open_scope(ScopeId::ROOT);
    machine.add_host_classes_in(a, [("t/Sync", synchronized_bytes())]);
    machine.add_host_classes_in(b, [("t/Sync", synchronized_bytes())]);
    (machine, a, b)
}

#[derive(Default)]
struct CrossProbe {
    active: AtomicUsize,
    max_active: AtomicUsize,
    entered: AtomicUsize,
}

#[derive(Default)]
struct SameProbe {
    active: AtomicUsize,
    max_active: AtomicUsize,
}

fn invoke_pair(machine: &Machine, first: ScopeId, second: ScopeId, method: &'static str) {
    let barrier = Arc::new(Barrier::new(2));
    let mut workers = Vec::new();
    for scope in [first, second] {
        let parts = machine.fork_parts();
        let barrier = Arc::clone(&barrier);
        workers.push(std::thread::spawn(move || {
            let mut child = Machine::from_parts(parts);
            child.attach_current_thread("scope-class-monitor-test");
            barrier.wait();
            let result = child.invoke_static_in(scope, "t/Sync", method, "()V", &[]);
            child.detach_current_thread();
            result
        }));
    }
    for worker in workers {
        worker
            .join()
            .expect("scoped monitor worker")
            .expect("scoped static native call");
    }
}

#[test]
fn static_synchronized_native_monitor_is_scoped_and_still_serializes_within_a_scope() {
    let (mut machine, a, b) = synchronized_machine();
    let cross = Arc::new(CrossProbe::default());
    let same = Arc::new(SameProbe::default());

    let cross_native = Arc::clone(&cross);
    machine.register_native("t/Sync", "cross", "()V", move |_, ctx| {
        let active = cross_native.active.fetch_add(1, Ordering::SeqCst) + 1;
        cross_native.max_active.fetch_max(active, Ordering::SeqCst);
        cross_native.entered.fetch_add(1, Ordering::SeqCst);
        let gate = ctx.machine().stw_gate();
        let _block = gate.begin_block();
        // Both calls must be inside at once. The wait is bounded so a shared monitor fails the test
        // instead of deadlocking it.
        let deadline = Instant::now() + Duration::from_millis(1_000);
        while cross_native.entered.load(Ordering::SeqCst) < 2 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        cross_native.active.fetch_sub(1, Ordering::SeqCst);
        Ok(None)
    });

    let same_native = Arc::clone(&same);
    machine.register_native("t/Sync", "same", "()V", move |_, ctx| {
        let active = same_native.active.fetch_add(1, Ordering::SeqCst) + 1;
        same_native.max_active.fetch_max(active, Ordering::SeqCst);
        let gate = ctx.machine().stw_gate();
        let _block = gate.begin_block();
        std::thread::sleep(Duration::from_millis(75));
        same_native.active.fetch_sub(1, Ordering::SeqCst);
        Ok(None)
    });

    invoke_pair(&machine, a, b, "cross");
    assert_eq!(cross.active.load(Ordering::SeqCst), 0);
    assert_eq!(
        cross.max_active.load(Ordering::SeqCst),
        2,
        "different scopes' static methods must not share the root Class monitor"
    );

    invoke_pair(&machine, a, a, "same");
    assert_eq!(same.active.load(Ordering::SeqCst), 0);
    assert_eq!(
        same.max_active.load(Ordering::SeqCst),
        1,
        "two callers in one scope must still serialize on that scope's Class monitor"
    );
}
