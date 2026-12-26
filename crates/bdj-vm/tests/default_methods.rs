//! Calls that find several default methods, or an abstract one. javac refuses such classes, but they
//! arise when an interface changes after its users were compiled.

mod common;

use bdj_vm::{JavaFault, Machine, Value, VmError};
use common::{u2, Assembler, Method};

const PUBLIC: u16 = 0x0001;
const PUBLIC_STATIC: u16 = 0x0009;
const ABSTRACT: u16 = 0x0400;
const INTERFACE: u16 = 0x0601;
const OBJECT: &str = "java/lang/Object";
const WHO: &str = "()I";

/// `t/<name>` whose `who()` returns `answer`, or is abstract if that is `None`.
fn interface(name: &str, parents: &[&str], answer: Option<u8>) -> Vec<u8> {
    let mut a = Assembler::new();
    let (this, object) = (a.class(name), a.class(OBJECT));
    let parents: Vec<u16> = parents.iter().map(|p| a.class(p)).collect();
    let who = match answer {
        Some(n) => Method::java(PUBLIC, a.utf8("who"), a.utf8(WHO), 1, 1, vec![0x03 + n, 0xac]),
        None => Method::native(PUBLIC | ABSTRACT, a.utf8("who"), a.utf8(WHO)),
    };
    a.build_opts(this, Some(object), INTERFACE, &[], &[who], &parents, 52)
}

/// `t/It`, which has no `who()` of its own. `virtually` and `interfacely` call it on a new one.
fn it(interfaces: &[&str]) -> Vec<u8> {
    let mut a = Assembler::new();
    let (this, object, first) = (a.class("t/It"), a.class(OBJECT), a.class(interfaces[0]));
    let interfaces: Vec<u16> = interfaces.iter().map(|i| a.class(i)).collect();
    let (init, who) = (a.name_and_type("<init>", "()V"), a.name_and_type("who", WHO));
    let body = [&[0x2a][..], &u2(0xb7, a.methodref(object, init)), &[0xb1]].concat();
    let new = [&u2(0xbb, this)[..], &[0x59], &u2(0xb7, a.methodref(this, init))].concat();
    let virtually = [&new[..], &u2(0xb6, a.methodref(this, who)), &[0xac]].concat();
    let interfacely = [&new[..], &u2(0xb9, a.interface_methodref(first, who)), &[1, 0, 0xac]].concat();
    let methods = [
        Method::java(PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, body),
        Method::java(PUBLIC_STATIC, a.utf8("virtually"), a.utf8(WHO), 2, 0, virtually),
        Method::java(PUBLIC_STATIC, a.utf8("interfacely"), a.utf8(WHO), 2, 0, interfacely),
    ];
    a.build_opts(this, Some(object), 0x0021, &[], &methods, &interfaces, 52)
}

fn call(m: &mut Machine, how: &str) -> String {
    match m.invoke_static("t/It", how, WHO, &[]) {
        Ok(Some(Value::Int(n))) => n.to_string(),
        Err(VmError::Java(JavaFault::IncompatibleClassChangeError { what })) => what,
        Err(VmError::Java(JavaFault::AbstractMethodError { .. })) => "abstract".to_string(),
        other => format!("{other:?}"),
    }
}

/// The answers are those of a JVM.
#[test]
fn defaults_conflict_unless_one_is_most_specific() {
    const CONFLICT: &str = "Conflicting default methods: t/L.who t/R.who";
    for (interfaces, expected) in [
        (&["t/L"][..], "1"),
        (&["t/L", "t/R"], CONFLICT),
        (&["t/L", "t/R", "t/LR"], "3"),
        (&["t/L", "t/AbstractR"], "1"),
        (&["t/AbstractR"], "abstract"),
        (&["t/R", "t/AbstractR"], "abstract"),
    ] {
        for checked in [false, true] {
            let mut m = common::fixture_machine();
            common::install_corelib(&mut m);
            m.set_checked_only(checked);
            m.add_host_classes([
                ("t/L", interface("t/L", &[], Some(1))),
                ("t/R", interface("t/R", &[], Some(2))),
                ("t/LR", interface("t/LR", &["t/L", "t/R"], Some(3))),
                ("t/AbstractR", interface("t/AbstractR", &["t/R"], None)),
                ("t/It", it(interfaces)),
            ]);
            for how in ["interfacely", "virtually"] {
                assert_eq!(call(&mut m, how), expected, "{interfaces:?} {how}, checked {checked}");
            }
        }
    }
}
