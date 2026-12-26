//! A closed scope goes, classes, statics and bytes, once nothing reachable refers to its
//! classes, and not before.

mod common;

use std::sync::{mpsc, Arc, Weak};
use std::time::Duration;

use bdj_vm::mem::JRef;
use bdj_vm::resolve::{ClassEntry, ScopeId};
use bdj_vm::{Machine, Value};

const NAMES: [&str; 8] = [
    "exec/Linkage",
    "exec/Linkage$Top",
    "exec/Linkage$Left",
    "exec/Linkage$Right",
    "exec/Linkage$Base",
    "exec/Linkage$Impl",
    "exec/Linkage$Named",
    "exec/Linkage$Quiet",
];
const TEXT: &str = "()Ljava/lang/String;";
const OBJECT: &str = "()Ljava/lang/Object;";

fn machine(checked: bool) -> Machine {
    let mut m = common::fixture_machine();
    common::install_corelib(&mut m);
    m.set_checked_only(checked);
    m
}

const LIMIT: Duration = Duration::from_secs(20);

fn eventually(m: &mut Machine, done: impl FnMut(&mut Machine) -> bool) {
    assert!(common::wait_until(m, done, LIMIT), "it never happened");
}

fn both_tiers(test: impl Fn(Machine)) {
    [false, true].into_iter().for_each(|checked| test(machine(checked)));
}

fn open(m: &mut Machine, parent: ScopeId) -> ScopeId {
    let scope = m.open_scope(parent);
    let classes = NAMES.map(|n| (n, common::read_fixture(&format!("{}.class", &n[5..]))));
    m.add_host_classes_in(scope, classes);
    scope
}

fn text(m: &mut Machine, scope: ScopeId, method: &str) -> String {
    common::unkept(m, |m| match m.invoke_static_in(scope, NAMES[0], method, TEXT, &[]) {
        Ok(Some(Value::Ref(r))) => String::from_utf16(&m.str_units_of(r).unwrap()).unwrap(),
        other => format!("{other:?}"),
    })
}

fn made_by(m: &mut Machine, scope: ScopeId, method: &str) -> JRef {
    common::unkept(m, |m| match m.invoke_static_in(scope, NAMES[0], method, OBJECT, &[]) {
        Ok(Some(Value::Ref(r))) => m.globalize(r).unwrap(),
        other => panic!("{method}: {other:?}"),
    })
}

/// Run enough of the scope to fill every cache, and watch its classes.
fn used(m: &mut Machine, scope: ScopeId) -> Vec<Weak<ClassEntry>> {
    for (method, expected) in [
        ("clones", "truefalse2b45310995116277761.53.5xnulltrue22truefalsetrue0"),
        ("identities", "true true true true true true true true true"),
        ("arrayTypes", "true true false true refused true"),
        ("reflection", "constant 42 text quiet 500 8"),
    ] {
        assert_eq!(text(m, scope, method), expected);
    }
    NAMES.map(|n| Arc::downgrade(&m.load_class_in(scope, n).unwrap())).to_vec()
}

fn gone(classes: &[Weak<ClassEntry>]) -> bool {
    classes.iter().all(|c| c.strong_count() == 0)
}

/// Close (again) and run code of the root scope until a collection has happened.
fn close(m: &mut Machine, scope: ScopeId) {
    m.close_scope(scope);
    m.invoke_static("bench/Bench", "loop", "(II)J", &[Value::Int(2000), Value::Int(1)]).unwrap();
}

#[test]
fn an_unused_closed_scope_is_freed() {
    both_tiers(|mut m| {
        let (a, b) = (open(&mut m, ScopeId::ROOT), open(&mut m, ScopeId::ROOT));
        let (in_a, in_b) = (used(&mut m, a), used(&mut m, b));
        close(&mut m, a);
        assert!(gone(&in_a));
        assert!(!gone(&in_b), "a namesake in an open scope stays");
        assert_eq!((m.scope_parent(a), m.scope_parent(b)), (None, Some(ScopeId::ROOT)));
        assert!(m.load_class_in(a, NAMES[0]).is_err(), "its class files are gone too");
        used(&mut m, b);
    });
}

#[test]
fn an_open_scope_survives_collections() {
    both_tiers(|mut m| {
        let (a, b) = (open(&mut m, ScopeId::ROOT), open(&mut m, ScopeId::ROOT));
        let classes = used(&mut m, a);
        close(&mut m, b);
        assert!(!gone(&classes));
        used(&mut m, a);
    });
}

#[test]
fn whatever_refers_to_a_class_keeps_the_scope() {
    type Holder = fn(&mut Machine, ScopeId) -> JRef;
    let holders: [(&str, Holder); 4] = [
        ("instance", |m, s| made_by(m, s, "impl")),
        ("array", |m, s| made_by(m, s, "impls")),
        ("class object", |m, s| {
            let class = m.class_object_pub_in(s, NAMES[5]).unwrap();
            m.promote_global(class).unwrap()
        }),
        ("array class object", |m, s| {
            let class = m.class_object_pub_in(s, "[[Lexec/Linkage$Impl;").unwrap();
            m.promote_global(class).unwrap()
        }),
    ];
    for (what, hold) in holders {
        both_tiers(|mut m| {
            let scope = open(&mut m, ScopeId::ROOT);
            let classes = used(&mut m, scope);
            let log = text(&mut m, scope, "log");
            let held = common::unkept(&mut m, |m| hold(m, scope));
            for _ in 0..3 {
                close(&mut m, scope);
                assert!(!gone(&classes), "{what}");
            }
            assert_eq!(text(&mut m, scope, "log"), log, "{what}: statics are kept");
            m.memory_mut().delete(held).unwrap();
            close(&mut m, scope);
            assert!(gone(&classes), "{what}");
        });
    }
}

#[test]
fn a_scope_closes_with_its_children_and_lives_as_long_as_any() {
    both_tiers(|mut m| {
        let parent = open(&mut m, ScopeId::ROOT);
        let child = m.open_scope(parent);
        m.add_host_classes_in(child, [("bench/Own", object_subclass("bench/Own"))]);
        let classes = used(&mut m, child);
        let own = m.load_class_in(child, "bench/Own").unwrap();
        let layout = m.instance_layout(&own).unwrap();
        let held = m.alloc_instance_obj(&own, &layout).unwrap();
        m.promote_global(held).unwrap();
        drop(own);
        close(&mut m, parent);
        assert!(!gone(&classes), "the child's object needs the parent");
        m.memory_mut().delete(held).unwrap();
        close(&mut m, parent);
        assert!(gone(&classes));
        assert_eq!((m.scope_parent(parent), m.scope_parent(child)), (None, None));
    });
}

fn object_subclass(name: &str) -> Vec<u8> {
    let mut a = common::Assembler::new();
    let (this, object) = (a.class(name), a.class("java/lang/Object"));
    a.build(this, Some(object), 0x21, &[], &[])
}

#[test]
fn class_ids_are_reused_only_once_every_thread_forgot_them() {
    let mut m = machine(false);
    let (first, second) = (open(&mut m, ScopeId::ROOT), open(&mut m, ScopeId::ROOT));
    used(&mut m, first);
    let mut ids = m.class_id_count();
    let mut grown = |m: &Machine| m.class_id_count() - std::mem::replace(&mut ids, m.class_id_count());
    let (parts, (say, hear), (tell, told)) = (m.fork_parts(), mpsc::channel(), mpsc::channel::<()>());
    let other = std::thread::spawn(move || {
        let mut m = Machine::from_parts(parts);
        used(&mut m, first);
        say.send(()).unwrap();
        told.recv().unwrap();
        // Its caches know the first scope's classes by the ids about to be reused.
        close(&mut m, first);
        say.send(()).unwrap();
        told.recv().unwrap();
        used(&mut m, second);
    });
    hear.recv_timeout(LIMIT).unwrap();
    grown(&m);
    close(&mut m, first);
    let next = open(&mut m, ScopeId::ROOT);
    used(&mut m, next);
    assert!(grown(&m) > 0, "the other thread may still use the old ids");
    tell.send(()).unwrap();
    hear.recv_timeout(LIMIT).unwrap();
    close(&mut m, ScopeId::ROOT);
    used(&mut m, second);
    assert_eq!(grown(&m), 0);
    tell.send(()).unwrap();
    other.join().unwrap();
}

#[test]
fn code_running_in_a_scope_keeps_it() {
    both_tiers(|mut m| {
        // Collecting before the call would unload the closed scope.
        m.set_collect_always(false);
        let scope = open(&mut m, ScopeId::ROOT);
        let classes = used(&mut m, scope);
        m.close_scope(scope);
        let spun = m.invoke_static_in(scope, NAMES[0], "spin", "(I)I", &[Value::Int(5000)]);
        assert_eq!(spun.unwrap(), Some(Value::Int(500)));
        assert!(!gone(&classes));
        close(&mut m, scope);
        assert!(gone(&classes));
    });
}

/// A thread waiting in one scope keeps that one, and none it only ran code of before.
#[test]
fn a_waiting_thread_keeps_the_scope_it_waits_in() {
    both_tiers(|mut m| {
        let (a, b) = (open(&mut m, ScopeId::ROOT), open(&mut m, ScopeId::ROOT));
        let gate = m.stw_gate();
        let (tx, rx) = mpsc::channel();
        let (parts, there) = (m.fork_parts(), Arc::clone(&gate));
        let waiter = std::thread::spawn(move || {
            there.join_session();
            let mut m = Machine::from_parts(parts);
            tx.send((used(&mut m, a), used(&mut m, b))).unwrap();
            let end = text(&mut m, b, "park");
            drop(m);
            there.leave_session();
            end
        });
        let (in_a, in_b) = rx.recv_timeout(LIMIT).unwrap();
        gate.join_session();
        eventually(&mut m, |m| text(m, b, "isParked") == "true");
        m.close_scope(b);
        eventually(&mut m, |m| {
            close(m, a);
            gone(&in_a)
        });
        assert!(!gone(&in_b));
        assert_eq!(text(&mut m, b, "release"), "done");
        assert_eq!(common::blocked(&mut m, || waiter.join().unwrap()), "released");
        eventually(&mut m, |m| {
            close(m, b);
            gone(&in_b)
        });
        gate.leave_session();
    });
}

#[test]
fn five_hundred_title_switches_leave_nothing_behind() {
    for (checked, cycles) in [(false, 500), (true, 20)] {
        let mut m = machine(checked);
        let mut settled = None;
        for cycle in 0..cycles {
            let scope = open(&mut m, ScopeId::ROOT);
            let classes = used(&mut m, scope);
            close(&mut m, scope);
            assert!(gone(&classes), "cycle {cycle}");
            if cycle < 2 {
                continue;
            }
            let heap = m.memory().snapshot().bytes_in_use;
            let now = (m.class_count(), m.class_id_count(), m.memory().live_handles(), heap);
            assert_eq!(*settled.get_or_insert(now), now, "cycle {cycle}");
        }
    }
}
