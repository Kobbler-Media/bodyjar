//! Wrapper, `Math`, `Character` and `Boolean` natives reached from hand-built bytecode.

mod common;

use bdj_vm::{Machine, MapClassLoader, Value};
use common::{object_class_bytes, Assembler, Method};

fn world(extra: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", object_class_bytes());
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    let mut m = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut m);
    m.add_host_classes(extra);
    m
}

fn i32_row(m: &mut Machine, method: &str) -> i32 {
    let out = m
        .invoke_static("lang_natives/Main", method, "()I", &[])
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    match out {
        Some(Value::Int(i)) => i,
        other => panic!("{method}: expected an int, got {other:?}"),
    }
}

fn main_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("lang_natives/Main");
    let int_idx = a.class("java/lang/Integer");
    let math_idx = a.class("java/lang/Math");
    let char_idx = a.class("java/lang/Character");

    let parse_s = { let n = a.name_and_type("parseInt", "(Ljava/lang/String;)I"); a.methodref(int_idx, n) };
    let abs_i = { let n = a.name_and_type("abs", "(I)I"); a.methodref(math_idx, n) };
    let digit_ci = { let n = a.name_and_type("digit", "(CI)I"); a.methodref(char_idx, n) };
    let max_value_f = { let n = a.name_and_type("MAX_VALUE", "I"); a.fieldref(int_idx, n) };
    let min_value_f = { let n = a.name_and_type("MIN_VALUE", "I"); a.fieldref(int_idx, n) };
    let s_42 = { let u = a.utf8("42"); a.add_string(u) };
    let s_m7 = { let u = a.utf8("-7"); a.add_string(u) };

    let v = |x: u16| vec![(x >> 8) as u8, (x & 0xff) as u8];

    // maxValue()I { return Integer.MAX_VALUE; }
    let max_value = [vec![0xb2], v(max_value_f), vec![0xac]].concat();
    // parseSum()I { return Integer.parseInt("42") + Integer.parseInt("-7"); }
    let parse_sum = [
        vec![0x13], v(s_42), vec![0xb8], v(parse_s),
        vec![0x13], v(s_m7), vec![0xb8], v(parse_s),
        vec![0x60, 0xac], // iadd; ireturn
    ].concat();
    // mathAbsMin()I { return Math.abs(Integer.MIN_VALUE); }
    let abs_min = [vec![0xb2], v(min_value_f), vec![0xb8], v(abs_i), vec![0xac]].concat();
    // charDigit()I { return Character.digit('a', 16); }
    let digit = [vec![0x10, b'a', 0x10, 16], vec![0xb8], v(digit_ci), vec![0xac]].concat();

    let st = 0x0001 | 0x0008; // ACC_PUBLIC | ACC_STATIC
    let d_i = a.utf8("()I");
    let ms = vec![
        Method::java(st, a.utf8("maxValue"), d_i, 1, 0, max_value),
        Method::java(st, a.utf8("parseSum"), d_i, 2, 0, parse_sum),
        Method::java(st, a.utf8("mathAbsMin"), d_i, 1, 0, abs_min),
        Method::java(st, a.utf8("charDigit"), d_i, 2, 0, digit),
    ];
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

#[test]
fn integer_max_value_via_getstatic() {
    let mut m = world(vec![("lang_natives/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "maxValue"), i32::MAX);
}

#[test]
fn parse_round_trip_via_invokestatic() {
    let mut m = world(vec![("lang_natives/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "parseSum"), 42 + -7);
}

#[test]
fn math_abs_of_min_value() {
    let mut m = world(vec![("lang_natives/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "mathAbsMin"), i32::MIN);
}

#[test]
fn character_digit_via_invokestatic() {
    let mut m = world(vec![("lang_natives/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "charDigit"), 10);
}

/// `boolTrueToString` and `boolSingletonIdentity` read `Boolean.TRUE` before any `Boolean` native
/// has run.
fn boo_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("lang_natives/Boo");
    let bool_idx = a.class("java/lang/Boolean");
    let str_idx = a.class("java/lang/String");

    let true_f = { let n = a.name_and_type("TRUE", "Ljava/lang/Boolean;"); a.fieldref(bool_idx, n) };
    let to_s = { let n = a.name_and_type("toString", "()Ljava/lang/String;"); a.methodref(bool_idx, n) };
    let equals_o = { let n = a.name_and_type("equals", "(Ljava/lang/Object;)Z"); a.methodref(str_idx, n) };
    let s_true = { let u = a.utf8("true"); a.add_string(u) };

    let v = |x: u16| vec![(x >> 8) as u8, (x & 0xff) as u8];

    // boolTrueToString()Z { return Boolean.TRUE.toString().equals("true"); }
    let bool_to_string = [
        vec![0xb2], v(true_f),
        vec![0xb6], v(to_s),
        vec![0x13], v(s_true),
        vec![0xb6], v(equals_o),
        vec![0xac], // ireturn
    ].concat();
    // boolSingletonIdentity()I { return Boolean.TRUE == Boolean.TRUE ? 1 : 0; }
    // if_acmpne at 6 jumps to 11 (iconst_0).
    let bool_identity = [
        vec![0xb2], v(true_f),
        vec![0xb2], v(true_f),
        vec![0xa6, 0x00, 0x05],
        vec![0x04, 0xac],
        vec![0x03, 0xac],
    ].concat();

    let st = 0x0001 | 0x0008; // ACC_PUBLIC | ACC_STATIC
    let d_i = a.utf8("()I");
    let d_z = a.utf8("()Z");
    let ms = vec![
        Method::java(st, a.utf8("boolTrueToString"), d_z, 2, 0, bool_to_string),
        Method::java(st, a.utf8("boolSingletonIdentity"), d_i, 2, 0, bool_identity),
    ];
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

#[test]
fn boolean_singleton_getstatic_first() {
    let mut m = world(vec![("lang_natives/Boo", boo_bytes())]);
    let row = |m: &mut Machine, method: &str| {
        let out = m
            .invoke_static("lang_natives/Boo", method, "()I", &[])
            .unwrap_or_else(|e| panic!("{method}: {e}"));
        match out {
            Some(Value::Int(i)) => i,
            other => panic!("{method}: expected an int, got {other:?}"),
        }
    };
    let z = m
        .invoke_static("lang_natives/Boo", "boolTrueToString", "()Z", &[])
        .unwrap_or_else(|e| panic!("boolTrueToString: {e}"));
    match &z {
        Some(Value::Int(1)) => {}
        other => panic!("Boolean.TRUE.toString().equals(\'true\') gave {other:?}"),
    }
    assert_eq!(row(&mut m, "boolSingletonIdentity"), 1);
}

/// A failing `<clinit>` hook marks its class failed, like a failing `<clinit>`.
#[test]
fn faulting_clinit_hook_marks_class_failed() {
    use bdj_vm::VmError;
    let mut m = world(vec![("lang_natives/Main", main_bytes())]);
    m.add_native_clinit("lang_natives/Main", std::sync::Arc::new(|_| {
        Err(bdj_vm::JavaFault::IllegalStateException {
            what: "hook probe".to_string(),
        })
    }));
    let first = m.invoke_static("lang_natives/Main", "maxValue", "()I", &[]);
    match first {
        Err(VmError::Thrown(t)) => assert_eq!(t.class_name, "java/lang/ExceptionInInitializerError"),
        other => panic!("expected the hook's fault wrapped, got {other:?}"),
    }
    let second = m.invoke_static("lang_natives/Main", "maxValue", "()I", &[]);
    assert!(matches!(second, Err(VmError::Java(_))), "sticky Failed: {second:?}");
}
