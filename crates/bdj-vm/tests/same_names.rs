//! Classes of the same name from two class loaders are two types to casts, array stores and handlers.

mod common;

use bdj_vm::mem::JRef;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{Machine, Value};
use common::{Assembler, Method};

const PUBLIC: u16 = 0x0001;
const PUBLIC_STATIC: u16 = 0x0009;
const ICONST_0: u8 = 0x03;
const ICONST_1: u8 = 0x04;
const ALOAD_0: u8 = 0x2a;
const AASTORE: u8 = 0x53;
const POP: u8 = 0x57;
const DUP: u8 = 0x59;
const IRETURN: u8 = 0xac;
const ARETURN: u8 = 0xb0;
const RETURN: u8 = 0xb1;
const INVOKESPECIAL: u8 = 0xb7;
const NEW: u8 = 0xbb;
const ANEWARRAY: u8 = 0xbd;
const ATHROW: u8 = 0xbf;
const CHECKCAST: u8 = 0xc0;
const INSTANCEOF: u8 = 0xc1;

const EXCEPTION: &str = "java/lang/RuntimeException";
const USES: [&str; 5] = ["is", "isArray", "cast", "store", "caught"];

fn code(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

/// `t/Mine` extends `RuntimeException`, so that it can be thrown.
fn mine() -> Vec<u8> {
    let mut a = Assembler::new();
    let (this, parent) = (a.class("t/Mine"), a.class(EXCEPTION));
    let nat = a.name_and_type("<init>", "()V");
    let init = a.methodref(parent, nat);
    let body = code(&[&[ALOAD_0], &common::u2(INVOKESPECIAL, init), &[RETURN]]);
    let init = Method::java(PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, body);
    a.build(this, Some(parent), 0x0021, &[], &[init])
}

/// `make` and `makeArray` create, and the others use, the `t/Mine` of the class's own scope.
fn uses() -> Vec<u8> {
    let mut a = Assembler::new();
    let (this, object, mine) = (a.class("t/Uses"), a.class("java/lang/Object"), a.class("t/Mine"));
    let mines = a.class("[Lt/Mine;");
    let throwable = a.class("java/lang/Throwable");
    let nat = a.name_and_type("<init>", "()V");
    let init = a.methodref(mine, nat);
    let new_array = code(&[&[ICONST_1], &common::u2(ANEWARRAY, mine)]);
    let made = "()Ljava/lang/Object;";
    let test = "(Ljava/lang/Object;)I";
    let methods = [
        ("make", made, code(&[&common::u2(NEW, mine), &[DUP], &common::u2(INVOKESPECIAL, init), &[ARETURN]])),
        ("makeArray", made, code(&[&new_array, &[ARETURN]])),
        ("is", test, code(&[&[ALOAD_0], &common::u2(INSTANCEOF, mine), &[IRETURN]])),
        ("isArray", test, code(&[&[ALOAD_0], &common::u2(INSTANCEOF, mines), &[IRETURN]])),
        ("cast", test, code(&[&[ALOAD_0], &common::u2(CHECKCAST, mine), &[POP, ICONST_1, IRETURN]])),
        ("store", test, code(&[&new_array, &[ICONST_0, ALOAD_0, AASTORE, ICONST_1, IRETURN]])),
        ("caught", test, code(&[&[ALOAD_0], &common::u2(CHECKCAST, throwable), &[ATHROW, POP, ICONST_1, IRETURN]])),
    ]
    .map(|(name, desc, body)| {
        let m = Method::java(PUBLIC_STATIC, a.utf8(name), a.utf8(desc), 3, 1, body);
        if name == "caught" { m.with_exceptions(&[(0, 5, 5, mine)]) } else { m }
    });
    a.build(this, Some(object), 0x0021, &[], &methods)
}

fn make(m: &mut Machine, scope: ScopeId, method: &str) -> JRef {
    match m.invoke_static_in(scope, "t/Uses", method, "()Ljava/lang/Object;", &[]) {
        Ok(Some(Value::Ref(made))) => made,
        other => panic!("{method}: {other:?}"),
    }
}

/// What `method` of `scope` says of `object`, or what it throws.
fn ask(m: &mut Machine, scope: ScopeId, method: &str, object: JRef) -> String {
    match m.invoke_static_in(scope, "t/Uses", method, "(Ljava/lang/Object;)I", &[Value::Ref(object)]) {
        Ok(Some(Value::Int(answer))) => answer.to_string(),
        Err(e) => {
            let text = format!("{e:?}");
            let known = ["ClassCastException", "ArrayStoreException", "t/Mine"];
            known.into_iter().find(|k| text.contains(k)).unwrap_or(&text).to_string()
        }
        other => panic!("{method}: {other:?}"),
    }
}

#[test]
fn a_class_of_the_same_name_is_another_type() {
    for checked in [false, true] {
        let mut m = common::fixture_machine();
        common::install_corelib(&mut m);
        m.set_checked_only(checked);
        let [a, b] = [(), ()].map(|_| {
            let scope = m.open_scope(ScopeId::ROOT);
            m.add_host_classes_in(scope, [("t/Mine", mine()), ("t/Uses", uses())]);
            scope
        });
        for (from, to, expected) in [
            (a, a, ["1", "1", "1", "1", "1"]),
            (a, b, ["0", "0", "ClassCastException", "ArrayStoreException", "t/Mine"]),
            (b, a, ["0", "0", "ClassCastException", "ArrayStoreException", "t/Mine"]),
            (b, b, ["1", "1", "1", "1", "1"]),
        ] {
            let object = make(&mut m, from, "make");
            let array = make(&mut m, from, "makeArray");
            // Twice, as the first use fills the call site's cache.
            for round in 0..2 {
                let answers = USES.map(|u| ask(&mut m, to, u, if u == "isArray" { array } else { object }));
                assert_eq!(answers, expected, "checked {checked}, {from:?} to {to:?}, round {round}");
            }
        }
    }
}
