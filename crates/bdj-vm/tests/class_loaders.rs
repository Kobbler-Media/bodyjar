//! What `java.lang.ClassLoader` needs from scopes: parents first, classes defined from
//! bytes, a finder for the rest, and a lifetime tied to the loader object.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Weak};

use bdj_vm::interp::ClassFinder;
use bdj_vm::mem::JRef;
use bdj_vm::resolve::{ClassEntry, ScopeId};
use bdj_vm::{JavaFault, Machine, Value, VmError};
use common::{u1, Assembler, Method};

/// `class name { static int id() { return id; } }`
fn class(name: &str, id: u8) -> Vec<u8> {
    let mut a = Assembler::new();
    let (this, object) = (a.class(name), a.class("java/lang/Object"));
    let code = [u1(0x10, id), vec![0xac]].concat();
    let method = Method::java(9, a.utf8("id"), a.utf8("()I"), 1, 0, code);
    a.build(this, Some(object), 0x21, &[], &[method])
}

fn id(m: &mut Machine, scope: ScopeId, name: &str) -> Option<i32> {
    match m.invoke_static_in(scope, name, "id", "()I", &[]) {
        Ok(Some(Value::Int(id))) => Some(id),
        Err(VmError::Java(JavaFault::NoClassDefFoundError { .. })) => None,
        other => panic!("{name}: {other:?}"),
    }
}

fn collect(m: &mut Machine) {
    m.close_scope(ScopeId::ROOT);
    m.invoke_static("bench/Bench", "loop", "(II)J", &[Value::Int(2000), Value::Int(1)]).unwrap();
}

fn object(m: &mut Machine) -> JRef {
    common::unkept(m, |m| {
        let Value::Ref(r) = common::dummy_obj(m) else { unreachable!() };
        m.promote_global(r).unwrap()
    })
}

#[test]
fn parents_come_first_whatever_was_loaded_before() {
    for parent_loaded in [false, true] {
        let mut m = common::fixture_machine();
        m.add_host_classes([("t/Shared", class("t/Shared", 1))]);
        let outer = m.open_scope(ScopeId::ROOT);
        let inner = m.open_scope(outer);
        for (scope, seed) in [(outer, 10), (inner, 20)] {
            m.add_host_classes_in(scope, ["t/Shared", "t/Own"].map(|n| (n, class(n, seed))));
        }
        m.add_host_classes_in(inner, [("t/Inner", class("t/Inner", 21))]);
        if parent_loaded {
            assert_eq!(id(&mut m, ScopeId::ROOT, "t/Shared"), Some(1));
        }
        let expected = [
            (inner, "t/Shared", Some(1)),
            (outer, "t/Shared", Some(1)),
            (inner, "t/Own", Some(10)),
            (outer, "t/Own", Some(10)),
            (inner, "t/Inner", Some(21)),
            (outer, "t/Inner", None),
            (ScopeId::ROOT, "t/Own", None),
        ];
        for (scope, name, found) in expected {
            assert_eq!(id(&mut m, scope, name), found, "{name} in {scope:?}");
        }
    }
}

#[test]
fn a_class_is_defined_once_and_under_its_name() {
    let mut m = common::fixture_machine();
    let (scope, sibling) = (m.open_scope(ScopeId::ROOT), m.open_scope(ScopeId::ROOT));
    let child = m.open_scope(scope);
    let bytes = class("t/Made", 5);
    let wrong = m.define_class_in(scope, Some("t/Other"), &bytes).unwrap_err();
    assert!(matches!(wrong, VmError::Java(JavaFault::NoClassDefFoundError { .. })));
    assert_eq!(m.define_class_in(scope, None, &bytes).unwrap().scope, scope);
    let again = m.define_class_in(scope, Some("t/Made"), &bytes).unwrap_err();
    assert!(matches!(again, VmError::Java(JavaFault::IncompatibleClassChangeError { .. })));
    assert!(m.define_class_in(scope, None, &bytes[..20]).is_err());
    let expected = [(scope, Some(5)), (child, Some(5)), (sibling, None), (ScopeId::ROOT, None)];
    for (scope, found) in expected {
        assert_eq!(id(&mut m, scope, "t/Made"), found);
    }
}

#[test]
fn the_finder_is_asked_last_and_once() {
    let mut m = common::fixture_machine();
    m.add_host_classes([("t/Shared", class("t/Shared", 1))]);
    let scope = m.open_scope(ScopeId::ROOT);
    m.add_host_classes_in(scope, [("t/Own", class("t/Own", 2))]);
    let asked = Arc::new(AtomicUsize::new(0));
    let finder: ClassFinder = {
        let asked = Arc::clone(&asked);
        Arc::new(move |m, name| {
            asked.fetch_add(1, Ordering::Relaxed);
            match name {
                "t/Found" => Ok(Some(class(name, 3))),
                "t/Defined" => {
                    m.define_class_in(scope, Some(name), &class(name, 4)).unwrap();
                    Ok(None)
                }
                "t/Deep" => {
                    assert_eq!(id(m, scope, "t/Found"), Some(3));
                    assert_eq!(id(m, scope, name), None);
                    Ok(Some(class(name, 5)))
                }
                "t/Broken" => Err(JavaFault::NullPointerException),
                _ => Ok(None),
            }
        })
    };
    m.set_scope_finder(scope, finder);
    for (name, found, calls) in [
        ("t/Shared", Some(1), 0),
        ("t/Own", Some(2), 0),
        ("t/Deep", Some(5), 2),
        ("t/Found", Some(3), 2),
        ("t/Defined", Some(4), 3),
        ("t/Defined", Some(4), 3),
        ("t/Missing", None, 4),
    ] {
        assert_eq!(id(&mut m, scope, name), found, "{name}");
        assert_eq!(asked.load(Ordering::Relaxed), calls, "{name}");
    }
    let broken = m.load_class_in(scope, "t/Broken").unwrap_err();
    assert!(matches!(broken, VmError::Java(JavaFault::NullPointerException)));
}

#[test]
fn a_scope_lives_as_long_as_its_loader_or_its_objects() {
    let mut m = common::fixture_machine();
    let scope = m.open_scope(ScopeId::ROOT);
    let loader = object(&mut m);
    m.set_scope_loader(scope, loader);
    assert_eq!(m.scope_loader(scope), Some(loader));
    let (instance, made): (JRef, Weak<ClassEntry>) = common::unkept(&mut m, |m| {
        let made = m.define_class_in(scope, None, &class("t/Made", 5)).unwrap();
        let layout = m.instance_layout(&made).unwrap();
        let instance = m.alloc_instance_obj(&made, &layout).unwrap();
        (m.promote_global(instance).unwrap(), Arc::downgrade(&made))
    });

    collect(&mut m);
    m.memory_mut().demote_global(loader).unwrap();
    collect(&mut m);
    assert!(made.strong_count() > 0, "the instance keeps it");
    let kept = m.scope_loader(scope).unwrap();
    assert!(m.memory_mut().resolve(kept).is_ok(), "and its loader");

    m.memory_mut().demote_global(instance).unwrap();
    collect(&mut m);
    assert_eq!(made.strong_count(), 0);
    assert_eq!(m.scope_loader(scope), None);
    assert!(m.memory_mut().resolve(loader).is_err());
}

/// Both threads are inside the finder at once, so no lock can be held across it.
#[test]
fn two_threads_finding_a_class_get_the_same_one() {
    let mut m = common::fixture_machine();
    let scope = m.open_scope(ScopeId::ROOT);
    let both = Barrier::new(2);
    m.set_scope_finder(
        scope,
        Arc::new(move |_, name| {
            both.wait();
            Ok(Some(class(name, 6)))
        }),
    );
    let parts = m.fork_parts();
    let other = std::thread::spawn(move || {
        let mut m = Machine::from_parts(parts);
        assert_eq!(id(&mut m, scope, "t/Raced"), Some(6));
        m.load_class_in(scope, "t/Raced").unwrap()
    });
    assert_eq!(id(&mut m, scope, "t/Raced"), Some(6));
    let mine = m.load_class_in(scope, "t/Raced").unwrap();
    assert!(Arc::ptr_eq(&mine, &other.join().unwrap()));
}

/// The finder runs Java in the middle of a call, deep enough to move the register stack the
/// call's receiver is on.
#[test]
fn a_finder_may_run_java() {
    for checked in [false, true] {
        let mut m = common::fixture_machine();
        common::install_corelib(&mut m);
        m.set_checked_only(checked);
        m.add_host_classes([("t/Deep", deep())]);
        let scope = m.open_scope(ScopeId::ROOT);
        m.add_host_classes_in(scope, [("t/User", user("t/Found"))]);
        m.set_scope_finder(
            scope,
            Arc::new(|m, name| {
                m.invoke_static("t/Deep", "down", "(I)V", &[Value::Int(50)]).unwrap();
                Ok((name == "t/Found").then(|| class(name, 7)))
            }),
        );
        let it = common::dummy_obj(&mut m);
        let args = std::slice::from_ref(&it);
        let same = m.invoke_static_in(scope, "t/User", "same", "(Ljava/lang/Object;)Z", args);
        assert_eq!(same.unwrap(), Some(Value::Int(1)), "checked {checked}");
    }
}

/// `class t/User { static boolean same(Object it) { return ((found) it).equals(it); } }`,
/// without the cast.
fn user(found: &str) -> Vec<u8> {
    let mut a = Assembler::new();
    let (this, object, found) = (a.class("t/User"), a.class("java/lang/Object"), a.class(found));
    let member = a.name_and_type("equals", "(Ljava/lang/Object;)Z");
    let code = [vec![0x2a, 0x2a], common::u2(0xb6, a.methodref(found, member)), vec![0xac]].concat();
    let method = Method::java(9, a.utf8("same"), a.utf8("(Ljava/lang/Object;)Z"), 2, 1, code);
    a.build(this, Some(object), 0x21, &[], &[method])
}

/// `class t/Deep { static void down(int n) { if (n != 0) down(n - 1); } }` with large frames.
fn deep() -> Vec<u8> {
    let mut a = Assembler::new();
    let (this, object) = (a.class("t/Deep"), a.class("java/lang/Object"));
    let member = a.name_and_type("down", "(I)V");
    let down = common::u2(0xb8, a.methodref(this, member));
    let code = [vec![0x1a, 0x99, 0, 9, 0x1a, 0x04, 0x64], down, vec![0xb1]].concat();
    let method = Method::java(9, a.utf8("down"), a.utf8("(I)V"), 2, 200, code);
    a.build(this, Some(object), 0x21, &[], &[method])
}
