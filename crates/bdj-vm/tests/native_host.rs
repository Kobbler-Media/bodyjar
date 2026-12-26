//! Native methods called from the host must initialize, check the receiver and lock like the
//! ordinary invoke paths.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};
use std::time::Duration;

use bdj_vm::{JavaFault, Machine, MapClassLoader, Value, VmError};
use common::{Assembler, Field, Method};

const ACC_PUBLIC: u16 = 0x0001;
const ACC_STATIC: u16 = 0x0008;
const ACC_SYNCHRONIZED: u16 = 0x0020;
const ACC_NATIVE: u16 = 0x0100;

enum Clinit {
    SideEffect,
    Throw,
}

fn native_class(name: &str, native_access: u16, clinit: Option<Clinit>) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class(name);
    let object = a.class("java/lang/Object");
    let native = Method::native(native_access, a.utf8("ping"), a.utf8("()I"));
    let mut fields = Vec::new();
    let mut methods = Vec::new();
    if let Some(clinit) = clinit {
        let clinit_name = a.utf8("<clinit>");
        let void = a.utf8("()V");
        match clinit {
            Clinit::SideEffect => {
                fields.push(Field {
                    access: ACC_STATIC,
                    name_idx: a.utf8("clinitCount"),
                    desc_idx: a.utf8("I"),
                });
                let field_name_type = a.name_and_type("clinitCount", "I");
                let field_ref = a.fieldref(this, field_name_type);
                let [hi, lo] = field_ref.to_be_bytes();
                let code = vec![
                    0xb2, hi, lo,   // getstatic
                    0x04, // iconst_1
                    0x60, // iadd
                    0xb3, hi, lo,   // putstatic
                    0xb1, // return
                ];
                methods.push(Method::java(ACC_STATIC, clinit_name, void, 2, 0, code));
            }
            Clinit::Throw => {
                methods.push(Method::java(
                    ACC_STATIC,
                    clinit_name,
                    void,
                    1,
                    0,
                    vec![0x01, 0xbf],
                ));
            }
        }
    }
    methods.push(native);
    a.build(this, Some(object), ACC_PUBLIC, &fields, &methods)
}

fn machine_with(name: &str, bytes: Vec<u8>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    loader.insert(name, bytes);
    Machine::new(Box::new(loader))
}

fn static_int(machine: &mut Machine, class: &str, name: &str) -> i32 {
    let entry = machine.load_class(class).expect("load probe class");
    let slot = entry
        .static_fields
        .iter()
        .find(|field| field.name == name)
        .unwrap_or_else(|| panic!("missing static field {class}.{name}"))
        .slot;
    let statics = entry.statics.lock().unwrap();
    match &statics[usize::from(slot)] {
        Value::Int(value) => *value,
        other => panic!("{class}.{name}: expected int, got {other:?}"),
    }
}

#[test]
fn host_static_native_runs_clinit_exactly_once() {
    let class = "nativeHost/StaticInit";
    let mut machine = machine_with(
        class,
        native_class(
            class,
            ACC_PUBLIC | ACC_STATIC | ACC_NATIVE,
            Some(Clinit::SideEffect),
        ),
    );
    let calls = Arc::new(AtomicUsize::new(0));
    let native_calls = Arc::clone(&calls);
    machine.register_native(class, "ping", "()I", move |_, _| {
        native_calls.fetch_add(1, Ordering::SeqCst);
        Ok(Some(Value::Int(17)))
    });

    for _ in 0..2 {
        assert_eq!(
            machine.invoke_static(class, "ping", "()I", &[]).unwrap(),
            Some(Value::Int(17))
        );
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(static_int(&mut machine, class, "clinitCount"), 1);
}

#[test]
fn host_static_native_does_not_bypass_a_throwing_clinit() {
    let class = "nativeHost/ThrowingInit";
    let mut machine = machine_with(
        class,
        native_class(
            class,
            ACC_PUBLIC | ACC_STATIC | ACC_NATIVE,
            Some(Clinit::Throw),
        ),
    );
    let calls = Arc::new(AtomicUsize::new(0));
    let native_calls = Arc::clone(&calls);
    machine.register_native(class, "ping", "()I", move |_, _| {
        native_calls.fetch_add(1, Ordering::SeqCst);
        Ok(Some(Value::Int(17)))
    });

    let first = machine
        .invoke_static(class, "ping", "()I", &[])
        .expect_err("the throwing <clinit> must escape");
    assert!(
        matches!(first, VmError::Java(JavaFault::NullPointerException)),
        "{first:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);

    let second = machine
        .invoke_static(class, "ping", "()I", &[])
        .expect_err("a failed class stays failed");
    assert!(
        matches!(
            second,
            VmError::Java(JavaFault::NoClassDefFoundError { ref name })
                if *name == format!("Could not initialize class {}", class.replace('/', "."))
        ),
        "{second:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn host_instance_native_requires_a_receiver_and_initializes() {
    let class = "nativeHost/Instance";
    let mut machine = machine_with(
        class,
        native_class(class, ACC_PUBLIC | ACC_NATIVE, Some(Clinit::SideEffect)),
    );
    let calls = Arc::new(AtomicUsize::new(0));
    let native_calls = Arc::clone(&calls);
    machine.register_native(class, "ping", "()I", move |_, _| {
        native_calls.fetch_add(1, Ordering::SeqCst);
        Ok(Some(Value::Int(23)))
    });

    // The misuse must fail without initializing the class.
    let misuse = machine
        .invoke_static(class, "ping", "()I", &[])
        .expect_err("instance native through invokestatic");
    assert!(
        matches!(
            misuse,
            VmError::Java(JavaFault::IncompatibleClassChangeError { .. })
        ),
        "{misuse:?}"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(static_int(&mut machine, class, "clinitCount"), 0);

    let entry = machine.load_class(class).unwrap();
    let layout = machine.instance_layout(&entry).unwrap();
    let receiver = machine.alloc_instance_obj(&entry, &layout).unwrap();
    for _ in 0..2 {
        assert_eq!(
            machine.call_method(receiver, "ping", "()I", &[]).unwrap(),
            Value::Int(23)
        );
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(static_int(&mut machine, class, "clinitCount"), 1);
}

#[derive(Default)]
struct ActiveProbe {
    active: AtomicUsize,
    max_active: AtomicUsize,
}

#[test]
fn host_static_synchronized_native_is_serialized() {
    let class = "nativeHost/Synchronized";
    let mut machine = machine_with(
        class,
        native_class(
            class,
            ACC_PUBLIC | ACC_STATIC | ACC_SYNCHRONIZED | ACC_NATIVE,
            Some(Clinit::SideEffect),
        ),
    );
    let probe = Arc::new(ActiveProbe::default());
    let native_probe = Arc::clone(&probe);
    machine.register_native(class, "ping", "()I", move |_, ctx| {
        let active = native_probe.active.fetch_add(1, Ordering::SeqCst) + 1;
        native_probe.max_active.fetch_max(active, Ordering::SeqCst);
        // A native holds the heap, so give it up for the sleep to let a second caller overlap.
        let gate = ctx.machine().stw_gate();
        let _block = gate.begin_block();
        std::thread::sleep(Duration::from_millis(75));
        native_probe.active.fetch_sub(1, Ordering::SeqCst);
        Ok(Some(Value::Int(31)))
    });

    let barrier = Arc::new(Barrier::new(2));
    let mut workers = Vec::new();
    for _ in 0..2 {
        let parts = machine.fork_parts();
        let barrier = Arc::clone(&barrier);
        workers.push(std::thread::spawn(move || {
            let mut child = Machine::from_parts(parts);
            child.attach_current_thread("native-host-test");
            barrier.wait();
            let result = child.invoke_static(class, "ping", "()I", &[]);
            child.detach_current_thread();
            result
        }));
    }
    for worker in workers {
        assert_eq!(
            worker.join().expect("native host worker").unwrap(),
            Some(Value::Int(31))
        );
    }

    assert_eq!(probe.active.load(Ordering::SeqCst), 0);
    assert_eq!(probe.max_active.load(Ordering::SeqCst), 1);
    assert_eq!(static_int(&mut machine, class, "clinitCount"), 1);
}
