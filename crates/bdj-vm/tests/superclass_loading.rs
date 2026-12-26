//! Loading a class loads its superclass and superinterfaces, and initializes none of them.

mod common;

use std::sync::Arc;

use bdj_vm::resolve::ScopeId;
use bdj_vm::{Machine, Value, VmError};
use common::Assembler;

const FIXTURE: &str = "exec/Inherit";
const PRESENT: [&str; 11] = [
    "", "$Top", "$Root", "$Leaf", "$Middle", "$Concrete", "$Shape", "$Plain", "$Square", "$Orphan", "$Lost",
];
const OBJECT: &str = "java/lang/Object";

/// What a JVM prints for `java exec.Inherit <case>` without `Gone` and `Missing`.
const CASES: [(&str, &str); 21] = [
    ("invokevirtual of a superclass method", "null "),
    ("invokeinterface of a superinterface method", "null "),
    ("invokevirtual of a superinterface method", "null "),
    ("invokestatic", "helped Top"),
    ("getfield", "null "),
    ("putfield", "null "),
    ("getstatic", "5 Top"),
    ("putstatic", "9 Top"),
    ("getstatic of a superinterface field", "5 Root"),
    ("missing superclass", "no exec/Inherit$Gone "),
    ("missing superinterface", "no exec/Inherit$Missing "),
    ("both through an abstract class", "acted TopMiddleact"),
    ("a method only the interface of an abstract class declares", "4 8 "),
    ("the same on null", "null "),
    ("clone of an int array", "2 3 true "),
    ("clone of reference arrays", "yxtrue "),
    ("clone of null", "null "),
    ("Object methods through an interface", "squaretruefalsetrueexec.Inherit$Square "),
    ("the same on null", "null "),
    ("a default method through classes and super", "4 4 5 "),
    ("the same on null", "null "),
];

#[test]
fn members_resolve_through_every_supertype() {
    for (case, (what, expected)) in CASES.into_iter().enumerate() {
        for checked in [false, true] {
            for own_scope in [false, true] {
                let mut m = common::fixture_machine();
                common::install_corelib(&mut m);
                m.set_checked_only(checked);
                let scope = if own_scope { m.open_scope(ScopeId::ROOT) } else { ScopeId::ROOT };
                let classes = PRESENT.map(|p| (format!("{FIXTURE}{p}"), common::read_fixture(&format!("Inherit{p}.class"))));
                m.add_host_classes_in(scope, classes);
                let args = [Value::Int(case as i32)];
                let result = m.invoke_static_in(scope, FIXTURE, "test", "(I)Ljava/lang/String;", &args);
                let Ok(Some(Value::Ref(text))) = result else { panic!("{what}: {result:?}") };
                let text = String::from_utf16(&m.str_units_of(text).unwrap()).unwrap();
                assert_eq!(text, expected, "{what}, checked {checked}, own scope {own_scope}");
            }
        }
    }
}

fn class(name: &str, superclass: &str, interfaces: &[&str]) -> Vec<u8> {
    let mut a = Assembler::new();
    let (this, sup) = (a.class(name), a.class(superclass));
    let interfaces: Vec<u16> = interfaces.iter().map(|i| a.class(i)).collect();
    let access = if interfaces.is_empty() { 0x21 } else { 0x601 };
    a.build_opts(this, Some(sup), access, &[], &[], &interfaces, 52)
}

fn fault(result: Result<Arc<bdj_vm::resolve::ClassEntry>, VmError>) -> (String, String) {
    match result {
        Err(VmError::Java(f)) => (f.java_class().unwrap().to_string(), f.java_message().unwrap_or_default()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_class_cannot_be_its_own_ancestor() {
    let cycles: [&[(&str, &str, &[&str])]; 4] = [
        &[("t/A", "t/A", &[])],
        &[("t/A", "t/B", &[]), ("t/B", "t/C", &[]), ("t/C", "t/A", &[])],
        &[("t/A", OBJECT, &["t/A"])],
        &[("t/A", OBJECT, &["t/B"]), ("t/B", OBJECT, &["t/A"])],
    ];
    for cycle in cycles {
        for found_by_loader in [false, true] {
            let mut m = common::fixture_machine();
            let scope = m.open_scope(ScopeId::ROOT);
            let classes = cycle.iter().map(|&(name, sup, ifs)| (name, class(name, sup, ifs)));
            if found_by_loader {
                let classes: std::collections::HashMap<_, _> = classes.collect();
                m.set_scope_finder(scope, Arc::new(move |_: &mut Machine, name: &str| Ok(classes.get(name).cloned())));
            } else {
                m.add_host_classes_in(scope, classes);
            }
            for _ in 0..2 {
                let (class, message) = fault(m.load_class_in(scope, "t/A"));
                assert_eq!((&*class, &*message), ("java/lang/ClassCircularityError", "t/A"));
            }
        }
    }
}

#[test]
fn a_class_without_its_superclass_is_not_defined() {
    let mut m = common::fixture_machine();
    let scope = m.open_scope(ScopeId::ROOT);
    let bytes = class("t/Child", "t/Parent", &[]);
    let missing = ("java/lang/NoClassDefFoundError".to_string(), "t/Parent".to_string());
    assert_eq!(fault(m.define_class_in(scope, None, &bytes)), missing);
    m.add_host_classes_in(scope, [("t/Parent", class("t/Parent", OBJECT, &[]))]);
    m.define_class_in(scope, None, &bytes).unwrap();
}

#[test]
fn an_endless_line_of_ancestors_faults() {
    let mut m = common::fixture_machine();
    let scope = m.open_scope(ScopeId::ROOT);
    m.set_scope_finder(
        scope,
        Arc::new(|_: &mut Machine, name: &str| {
            let n: u32 = name["t/N".len()..].parse().unwrap();
            Ok(Some(class(name, &format!("t/N{}", n + 1), &[])))
        }),
    );
    assert_eq!(fault(m.load_class_in(scope, "t/N0")).0, "java/lang/StackOverflowError");
}
