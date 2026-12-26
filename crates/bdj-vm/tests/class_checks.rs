//! Which class files load, as with `java -Xverify:all`.

mod common;

use bdj_vm::{JavaFault, Machine, VmError};
use common::{Assembler, Method};

const PUBLIC_STATIC: u16 = 0x0009;
const PUBLIC_INTERFACE: u16 = 0x0601;
const NOP: u8 = 0x00;
const ACONST_NULL: u8 = 0x01;
const ICONST_1: u8 = 0x04;
const POP: u8 = 0x57;
const RETURN: u8 = 0xb1;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKESTATIC: u8 = 0xb8;
const INVOKEINTERFACE: u8 = 0xb9;
const MULTIANEWARRAY: u8 = 0xc5;

fn with_op(op: u8, index: u16, rest: &[u8]) -> Vec<u8> {
    let mut code = common::u2(op, index);
    code.extend_from_slice(rest);
    code
}

/// Class `t/Checked implements t/I` of version `major` with the method `body` makes.
fn class(major: u16, body: impl FnOnce(&mut Assembler) -> Method) -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("t/Checked");
    let (object, interface) = (a.class("java/lang/Object"), a.class("t/I"));
    let method = body(&mut a);
    a.build_opts(this, Some(object), 0x0021, &[], &[method], &[interface], major)
}

fn method(a: &mut Assembler, stack: u16, code: Vec<u8>) -> Method {
    Method::java(PUBLIC_STATIC, a.utf8("run"), a.utf8("()V"), stack, 1, code)
}

/// A class or interface with a static `m()`.
fn callee(name: &str, access: u16) -> Vec<u8> {
    let mut a = Assembler::new();
    let (this, object) = (a.class(name), a.class("java/lang/Object"));
    let m = Method::java(PUBLIC_STATIC, a.utf8("m"), a.utf8("()V"), 0, 0, vec![RETURN]);
    a.build_opts(this, Some(object), access, &[], &[m], &[], 52)
}

fn machine(checked: Vec<u8>) -> Machine {
    let mut m = common::fixture_machine();
    common::install_corelib(&mut m);
    let callees = [("t/I", callee("t/I", PUBLIC_INTERFACE)), ("t/C", callee("t/C", 0x0021))];
    m.add_host_classes(callees);
    m.add_host_classes([("t/Checked", checked)]);
    m
}

fn loads(bytes: Vec<u8>) -> bool {
    match machine(bytes).load_class("t/Checked") {
        Ok(_) => true,
        Err(VmError::Java(JavaFault::VerifyError { .. })) => false,
        Err(other) => panic!("{other:?}"),
    }
}

#[test]
fn an_array_may_have_more_dimensions_than_are_given_lengths() {
    for (name, dims, legal) in [("[[[I", 1, true), ("[[[I", 2, true), ("[[[I", 3, true), ("[[I", 3, false)] {
        let bytes = class(52, |a| {
            let mut code = vec![ICONST_1; usize::from(dims)];
            code.extend(with_op(MULTIANEWARRAY, a.class(name), &[dims, POP, RETURN]));
            method(a, 3, code)
        });
        assert_eq!(loads(bytes), legal, "{dims} lengths for {name}");
    }
}

#[test]
fn debug_tables_need_no_order_but_stay_inside_the_code() {
    let line = |pc: u16| vec![pc, 7];
    let variable = |pc: u16, length: u16| vec![pc, length, 0, 0, 0];
    for (table, rows, legal) in [
        ("LineNumberTable", vec![line(0), line(1)], true),
        ("LineNumberTable", vec![line(1), line(0)], true),
        ("LineNumberTable", vec![line(1), line(1)], true),
        ("LineNumberTable", vec![line(2)], false),
        ("LocalVariableTable", vec![variable(0, 2)], true),
        ("LocalVariableTable", vec![variable(1, 0)], true),
        ("LocalVariableTable", vec![variable(1, 2)], false),
        ("LocalVariableTable", vec![variable(2, 0)], false),
    ] {
        let bytes = class(52, |a| {
            let mut contents = (rows.len() as u16).to_be_bytes().to_vec();
            for row in &rows {
                let mut row = row.clone();
                if table == "LocalVariableTable" {
                    (row[2], row[3]) = (a.utf8("v"), a.utf8("I"));
                }
                contents.extend(row.iter().flat_map(|v| v.to_be_bytes()));
            }
            let name = a.utf8(table);
            method(a, 0, vec![NOP, RETURN]).with_code_attribute(name, contents)
        });
        assert_eq!(loads(bytes), legal, "{table} {rows:?}");
    }
}

#[test]
fn calls_name_the_kinds_of_method_their_version_allows() {
    for (op, interface, major, legal) in [
        (INVOKESTATIC, true, 52, true),
        (INVOKESPECIAL, true, 52, true),
        (INVOKESTATIC, true, 51, false),
        (INVOKESPECIAL, true, 51, false),
        (INVOKESTATIC, false, 51, true),
        (INVOKEVIRTUAL, true, 52, false),
        (INVOKEINTERFACE, false, 52, false),
        (INVOKEINTERFACE, true, 51, true),
    ] {
        let bytes = class(major, |a| {
            let (owner, nat) = (a.class("t/I"), a.name_and_type("m", "()V"));
            let target = if interface { a.interface_methodref(owner, nat) } else { a.methodref(owner, nat) };
            let rest: &[u8] = if op == INVOKEINTERFACE { &[1, 0, RETURN] } else { &[RETURN] };
            let mut code = if op == INVOKESTATIC { vec![] } else { vec![ACONST_NULL] };
            code.extend(with_op(op, target, rest));
            method(a, 1, code)
        });
        assert_eq!(loads(bytes), legal, "op {op:#x}, interface {interface}, version {major}");
    }
}

#[test]
fn a_call_must_know_whether_it_names_an_interface() {
    for checked in [false, true] {
        for (owner, as_interface) in [("t/I", true), ("t/I", false), ("t/C", true), ("t/C", false)] {
            let caller = class(52, |a| {
                let (class, nat) = (a.class(owner), a.name_and_type("m", "()V"));
                let target = if as_interface { a.interface_methodref(class, nat) } else { a.methodref(class, nat) };
                method(a, 0, with_op(INVOKESTATIC, target, &[RETURN]))
            });
            let mut m = machine(caller);
            m.set_checked_only(checked);
            let result = m.invoke_static("t/Checked", "run", "()V", &[]);
            if (owner == "t/I") == as_interface {
                assert!(result.is_ok(), "{owner}: {result:?}");
            } else {
                let icce = matches!(&result, Err(e) if format!("{e:?}").contains("IncompatibleClassChangeError"));
                assert!(icce, "{owner} as an interface {as_interface}: {result:?}");
            }
        }
    }
}
