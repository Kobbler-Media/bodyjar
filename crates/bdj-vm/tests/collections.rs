//! `java.util` collections and boxes reached through hand-built bytecode: interface dispatch, type
//! checks and the exceptions they raise.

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
        .invoke_static("collections/Main", method, "()I", &[])
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    match out {
        Some(Value::Int(i)) => i,
        other => panic!("{method}: expected an int, got {other:?}"),
    }
}

fn fault_class(m: &mut Machine, method: &str) -> String {
    let err = m
        .invoke_static("collections/Main", method, "()I", &[])
        .err()
        .unwrap_or_else(|| panic!("{method}: expected a fault"));
    let f = match err {
        bdj_vm::VmError::Java(f) => f,
        other => panic!("{method}: expected a Java fault, got {other:?}"),
    };
    f.java_class()
        .unwrap_or_else(|| panic!("{method}: fault has no java class: {f:?}"))
        .to_string()
}

const NEW: u8 = 0xbb;
const DUP: u8 = 0x59;
const POP: u8 = 0x57;
const IRETURN: u8 = 0xac;
const IADD: u8 = 0x60;
const ISUB: u8 = 0x64;
const ILOAD_2: u8 = 0x1c;
const ASTORE_1: u8 = 0x4c;
const ASTORE_2: u8 = 0x4d;
const ALOAD_1: u8 = 0x2b;
const ALOAD_2: u8 = 0x2c;
const ICONST_0: u8 = 0x03;
const ISTORE_2: u8 = 0x3d;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKESTATIC: u8 = 0xb8;
const INVOKEINTERFACE: u8 = 0xb9;
const INSTANCEOF: u8 = 0xc1;
const CHECKCAST: u8 = 0xc0;
const INVOKEVIRTUAL: u8 = 0xb6;
const LDC_W: u8 = 0x13;
const SIPUSH: u8 = 0x11;
const BIPUSH: u8 = 0x10;
const LCONST_1: u8 = 0x0a;
const DCONST_1: u8 = 0x0f;
const FCONST_1: u8 = 0x0c;
const ACONST_NULL: u8 = 0x01;
const ICONST_1: u8 = 0x04;
const LDC: u8 = 0x12;
const LDC2_W: u8 = 0x14;

fn invokevirtual_row(
    a: &mut Assembler,
    v: &dyn Fn(u16) -> Vec<u8>,
    class_idx: u16,
    name: &str,
    desc: &str,
) -> Vec<u8> {
    let n = a.name_and_type(name, desc);
    let m = a.methodref(class_idx, n);
    let mut c = vec![INVOKEVIRTUAL];
    c.extend_from_slice(&v(m));
    c
}

fn main_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("collections/Main");
    let al_idx = a.class("java/util/ArrayList");
    let ll_idx = a.class("java/util/LinkedList");
    let list_idx = a.class("java/util/List");
    let coll_idx = a.class("java/util/Collection");
    let itr_idx = a.class("java/util/Iterator");
    let ra_idx = a.class("java/util/RandomAccess");
    let comp_idx = a.class("java/lang/Comparable");
    let int_idx = a.class("java/lang/Integer");
    let lng_idx = a.class("java/lang/Long");
    let char_idx = a.class("java/lang/Character");

    let v = |x: u16| vec![(x >> 8) as u8, (x & 0xff) as u8];

    let al_init = {
        let n = a.name_and_type("<init>", "()V");
        a.methodref(al_idx, n)
    };
    let obj_init = {
        let n = a.name_and_type("<init>", "()V");
        a.methodref(obj_idx, n)
    };
    let s_x = {
        let u = a.utf8("x");
        a.add_string(u)
    };
    let s_a = {
        let u = a.utf8("a");
        a.add_string(u)
    };
    let s_b = {
        let u = a.utf8("b");
        a.add_string(u)
    };
    let list_add = {
        let n = a.name_and_type("add", "(Ljava/lang/Object;)Z");
        a.interface_methodref(list_idx, n)
    };
    let list_size = {
        let n = a.name_and_type("size", "()I");
        a.interface_methodref(list_idx, n)
    };
    let coll_size = {
        let n = a.name_and_type("size", "()I");
        a.interface_methodref(coll_idx, n)
    };
    let list_get = {
        let n = a.name_and_type("get", "(I)Ljava/lang/Object;");
        a.interface_methodref(list_idx, n)
    };
    let list_iter = {
        let n = a.name_and_type("iterator", "()Ljava/util/Iterator;");
        a.interface_methodref(list_idx, n)
    };
    let itr_next = {
        let n = a.name_and_type("next", "()Ljava/lang/Object;");
        a.interface_methodref(itr_idx, n)
    };
    let itr_has_next = {
        let n = a.name_and_type("hasNext", "()Z");
        a.interface_methodref(itr_idx, n)
    };
    let itr_remove = {
        let n = a.name_and_type("remove", "()V");
        a.interface_methodref(itr_idx, n)
    };
    let ll_init = {
        let n = a.name_and_type("<init>", "()V");
        a.methodref(ll_idx, n)
    };
    let ll_get_first = {
        let n = a.name_and_type("getFirst", "()Ljava/lang/Object;");
        a.methodref(ll_idx, n)
    };
    let cmp_obj = {
        let n = a.name_and_type("compareTo", "(Ljava/lang/Object;)I");
        a.interface_methodref(comp_idx, n)
    };
    let int_value_of = {
        let n = a.name_and_type("valueOf", "(I)Ljava/lang/Integer;");
        a.methodref(int_idx, n)
    };
    let lng_value_of = {
        let n = a.name_and_type("valueOf", "(J)Ljava/lang/Long;");
        a.methodref(lng_idx, n)
    };
    let char_value_of = {
        let n = a.name_and_type("valueOf", "(C)Ljava/lang/Character;");
        a.methodref(char_idx, n)
    };
    let dbl_idx = a.class("java/lang/Double");
    let flt_idx = a.class("java/lang/Float");
    let dbl_value_of = {
        let n = a.name_and_type("valueOf", "(D)Ljava/lang/Double;");
        a.methodref(dbl_idx, n)
    };
    let flt_value_of = {
        let n = a.name_and_type("valueOf", "(F)Ljava/lang/Float;");
        a.methodref(flt_idx, n)
    };

    let byte_idx = a.class("java/lang/Byte");
    let short_idx = a.class("java/lang/Short");
    let bool_idx = a.class("java/lang/Boolean");
    let comparator_idx = a.class("java/util/Comparator");
    let byte_init = {
        let n = a.name_and_type("<init>", "(B)V");
        a.methodref(byte_idx, n)
    };
    let short_init = {
        let n = a.name_and_type("<init>", "(S)V");
        a.methodref(short_idx, n)
    };
    let int_init = {
        let n = a.name_and_type("<init>", "(I)V");
        a.methodref(int_idx, n)
    };
    let lng_init = {
        let n = a.name_and_type("<init>", "(J)V");
        a.methodref(lng_idx, n)
    };
    let dbl_init = {
        let n = a.name_and_type("<init>", "(D)V");
        a.methodref(dbl_idx, n)
    };
    let flt_init = {
        let n = a.name_and_type("<init>", "(F)V");
        a.methodref(flt_idx, n)
    };
    let bool_init = {
        let n = a.name_and_type("<init>", "(Z)V");
        a.methodref(bool_idx, n)
    };
    let char_init = {
        let n = a.name_and_type("<init>", "(C)V");
        a.methodref(char_idx, n)
    };
    let bool_value_of = {
        let n = a.name_and_type("valueOf", "(Z)Ljava/lang/Boolean;");
        a.methodref(bool_idx, n)
    };
    let int_int_value = invokevirtual_row(&mut a, &v, int_idx, "intValue", "()I");
    let lng_int_value = invokevirtual_row(&mut a, &v, lng_idx, "intValue", "()I");
    let dbl_int_value = invokevirtual_row(&mut a, &v, dbl_idx, "intValue", "()I");
    let flt_int_value = invokevirtual_row(&mut a, &v, flt_idx, "intValue", "()I");
    let byte_int_value = invokevirtual_row(&mut a, &v, byte_idx, "intValue", "()I");
    let short_int_value = invokevirtual_row(&mut a, &v, short_idx, "intValue", "()I");
    let char_value_m = invokevirtual_row(&mut a, &v, char_idx, "charValue", "()C");
    let bool_value_m = invokevirtual_row(&mut a, &v, bool_idx, "booleanValue", "()Z");
    let int_cmp_int =
        invokevirtual_row(&mut a, &v, int_idx, "compareTo", "(Ljava/lang/Integer;)I");
    let bool_cmp_bool =
        invokevirtual_row(&mut a, &v, bool_idx, "compareTo", "(Ljava/lang/Boolean;)I");
    let wide = |op: u8, idx: u16| {
        let mut c = vec![op];
        c.extend_from_slice(&v(idx));
        c
    };
    let l5 = a.long(5);
    let d25 = a.double(2.5);
    let f15 = a.float(1.5);

    let new_list = [
        vec![NEW],
        v(al_idx),
        vec![DUP, INVOKESPECIAL],
        v(al_init),
    ].concat();
    let iface_add = [
        new_list.clone(),
        vec![ASTORE_1, ALOAD_1, LDC_W],
        v(s_x),
        vec![INVOKEINTERFACE],
        v(list_add),
        vec![1, 0, ALOAD_1, INVOKEINTERFACE],
        v(list_size),
        vec![0, 0, IRETURN],
    ].concat();
    let iface_inherited = [
        new_list.clone(),
        vec![ASTORE_1, ALOAD_1, INVOKEINTERFACE],
        v(coll_size),
        vec![0, 0, IRETURN],
    ].concat();
    let iface_iterator = [
        new_list.clone(),
        vec![ASTORE_1, ALOAD_1, LDC_W],
        v(s_a),
        vec![INVOKEINTERFACE],
        v(list_add),
        vec![1, 0, POP, ALOAD_1, LDC_W],
        v(s_b),
        vec![INVOKEINTERFACE],
        v(list_add),
        vec![1, 0, POP, ALOAD_1, INVOKEINTERFACE],
        v(list_iter),
        vec![0, 0, ASTORE_2, ALOAD_2, INVOKEINTERFACE],
        v(itr_next),
        vec![0, 0, POP, ALOAD_2, INVOKEINTERFACE],
        v(itr_next),
        vec![0, 0, POP, ALOAD_2, INVOKEINTERFACE],
        v(itr_has_next),
        vec![0, 0, IRETURN],
    ].concat();
    let type_checks = [
        new_list.clone(),
        vec![ASTORE_1, ALOAD_1, INSTANCEOF],
        v(list_idx),
        vec![ISTORE_2, ALOAD_1, INSTANCEOF],
        v(coll_idx),
        vec![ILOAD_2, IADD, ISTORE_2, ALOAD_1, INSTANCEOF],
        v(itr_idx),
        vec![ILOAD_2, IADD, ISTORE_2, ALOAD_1, INSTANCEOF],
        v(ra_idx),
        vec![ILOAD_2, IADD, ISTORE_2, ILOAD_2, IRETURN],
    ].concat();
    let checkcast_ok = [
        new_list.clone(),
        vec![CHECKCAST],
        v(list_idx),
        vec![INVOKEINTERFACE],
        v(list_size),
        vec![0, 0, IRETURN],
    ].concat();
    let checkcast_fail = [
        new_list.clone(),
        vec![CHECKCAST],
        v(itr_idx),
        vec![POP, ICONST_0, IRETURN],
    ].concat();
    let empty_dispatch = [
        vec![NEW],
        v(a.class("collections/Empty")),
        vec![DUP, INVOKESPECIAL],
        v(obj_init),
        vec![INVOKEINTERFACE],
        v(list_size),
        vec![0, 0, IRETURN],
    ].concat();
    let oob_get = [
        new_list.clone(),
        vec![SIPUSH],
        v(5),
        vec![INVOKEINTERFACE],
        v(list_get),
        vec![0, 0, IRETURN],
    ].concat();
    let ll_get_first_empty = [
        vec![NEW],
        v(ll_idx),
        vec![DUP, INVOKESPECIAL],
        v(ll_init),
        vec![INVOKEVIRTUAL],
        v(ll_get_first),
        vec![POP, ICONST_0, IRETURN],
    ].concat();
    let cme_next = [
        new_list.clone(),
        vec![ASTORE_1, ALOAD_1, LDC_W],
        v(s_a),
        vec![INVOKEINTERFACE],
        v(list_add),
        vec![1, 0, POP, ALOAD_1, INVOKEINTERFACE],
        v(list_iter),
        vec![0, 0, ASTORE_2, ALOAD_1, LDC_W],
        v(s_b),
        vec![INVOKEINTERFACE],
        v(list_add),
        vec![1, 0, POP, ALOAD_2, INVOKEINTERFACE],
        v(itr_next),
        vec![0, 0, POP, ICONST_0, IRETURN],
    ].concat();
    let ise_double_remove = [
        new_list.clone(),
        vec![ASTORE_1, ALOAD_1, LDC_W],
        v(s_a),
        vec![INVOKEINTERFACE],
        v(list_add),
        vec![1, 0, POP, ALOAD_1, INVOKEINTERFACE],
        v(list_iter),
        vec![0, 0, ASTORE_2, ALOAD_2, INVOKEINTERFACE],
        v(itr_next),
        vec![0, 0, POP, ALOAD_2, INVOKEINTERFACE],
        v(itr_remove),
        vec![0, 0, ALOAD_2, INVOKEINTERFACE],
        v(itr_remove),
        vec![0, 0, POP, ICONST_0, IRETURN],
    ].concat();

    let comparable_string_dispatch = [
        vec![LDC_W],
        v(s_a),
        vec![LDC_W],
        v(s_b),
        vec![INVOKEINTERFACE],
        v(cmp_obj),
        vec![1, 0],
        vec![LDC_W],
        v(s_b),
        vec![LDC_W],
        v(s_a),
        vec![INVOKEINTERFACE],
        v(cmp_obj),
        vec![1, 0],
        vec![ISUB],
        vec![LDC_W],
        v(s_a),
        vec![LDC_W],
        v(s_a),
        vec![INVOKEINTERFACE],
        v(cmp_obj),
        vec![1, 0],
        vec![IADD, IRETURN],
    ]
    .concat();
    let comparable_boxes_instanceof = {
        let byte_value_of = {
            let n = a.name_and_type("valueOf", "(B)Ljava/lang/Byte;");
            a.methodref(byte_idx, n)
        };
        let short_value_of = {
            let n = a.name_and_type("valueOf", "(S)Ljava/lang/Short;");
            a.methodref(short_idx, n)
        };
        let mut wi: Vec<u8> = vec![BIPUSH, 1, INVOKESTATIC];
        wi.extend_from_slice(&v(int_value_of));
        wi.extend_from_slice(&[INSTANCEOF]);
        wi.extend_from_slice(&v(comp_idx));
        let rest: &[(Vec<u8>, u16)] = &[
            (vec![LCONST_1], lng_value_of),
            (vec![DCONST_1], dbl_value_of),
            (vec![FCONST_1], flt_value_of),
            (vec![BIPUSH, 1], byte_value_of),
            (vec![SIPUSH, 0, 1], short_value_of),
            (vec![SIPUSH, 0, 97], char_value_of),
        ];
        for (push_bytes, mref) in rest.iter() {
            wi.extend_from_slice(push_bytes);
            wi.push(INVOKESTATIC);
            wi.extend_from_slice(&v(*mref));
            wi.push(INSTANCEOF);
            wi.extend_from_slice(&v(comp_idx));
            wi.push(IADD);
        }
        wi.push(IRETURN);
        wi
    };
    let comparable_int_dispatch = [
        vec![BIPUSH, 3, INVOKESTATIC],
        v(int_value_of),
        vec![CHECKCAST],
        v(comp_idx),
        vec![BIPUSH, 2, INVOKESTATIC],
        v(int_value_of),
        vec![INVOKEINTERFACE],
        v(cmp_obj),
        vec![1, 0],
        vec![IRETURN],
    ]
    .concat();
    let comparable_char_dispatch = [
        vec![SIPUSH],
        v(97),
        vec![INVOKESTATIC],
        v(char_value_of),
        vec![CHECKCAST],
        v(comp_idx),
        vec![SIPUSH],
        v(98),
        vec![INVOKESTATIC],
        v(char_value_of),
        vec![INVOKEINTERFACE],
        v(cmp_obj),
        vec![1, 0],
        vec![IRETURN],
    ]
    .concat();

    macro_rules! ctor_fill {
        ($cls:expr, $init:expr, $arg:expr, $consume:expr) => {{
            let mut b = vec![NEW];
            b.extend_from_slice(&v($cls));
            b.push(DUP);
            let arg: &[u8] = &$arg;
            let consume: &[u8] = &$consume;
            b.extend_from_slice(arg);
            b.push(INVOKESPECIAL);
            b.extend_from_slice(&v($init));
            b.extend_from_slice(consume);
            b.push(IRETURN);
            b
        }};
    }
    let init_int_fill = ctor_fill!(int_idx, int_init, [BIPUSH, 3], int_int_value);
    let init_long_fill = ctor_fill!(lng_idx, lng_init, wide(LDC2_W, l5), lng_int_value);
    let init_double_fill = ctor_fill!(dbl_idx, dbl_init, wide(LDC2_W, d25), dbl_int_value);
    // `ldc` takes a one-byte pool index, so the float constant must sit below 256.
    let init_float_fill = ctor_fill!(flt_idx, flt_init, [LDC, f15 as u8], flt_int_value);
    let init_byte_fill = ctor_fill!(byte_idx, byte_init, [BIPUSH, 7], byte_int_value);
    let init_short_fill = ctor_fill!(short_idx, short_init, [SIPUSH, 0, 9], short_int_value);
    let init_char_fill = ctor_fill!(char_idx, char_init, [SIPUSH, 0, 99], char_value_m);
    let init_bool_fill = ctor_fill!(bool_idx, bool_init, [ICONST_1], bool_value_m);

    let init_ctor_cmp_probe = [
        vec![NEW],
        v(int_idx),
        vec![DUP, BIPUSH, 3, INVOKESPECIAL],
        v(int_init),
        vec![NEW],
        v(int_idx),
        vec![DUP, BIPUSH, 2, INVOKESPECIAL],
        v(int_init),
        int_cmp_int.clone(),
        vec![IRETURN],
    ]
    .concat();
    let init_local_ctor_cmp = [
        vec![NEW],
        v(int_idx),
        vec![DUP, BIPUSH, 3, INVOKESPECIAL],
        v(int_init),
        vec![ASTORE_1, ALOAD_1],
        vec![NEW],
        v(int_idx),
        vec![DUP, BIPUSH, 2, INVOKESPECIAL],
        v(int_init),
        int_cmp_int,
        vec![IRETURN],
    ]
    .concat();
    let init_bool_cmp = [
        vec![NEW],
        v(bool_idx),
        vec![DUP, ICONST_1, INVOKESPECIAL],
        v(bool_init),
        vec![NEW],
        v(bool_idx),
        vec![DUP, ICONST_0, INVOKESPECIAL],
        v(bool_init),
        bool_cmp_bool,
        vec![IRETURN],
    ]
    .concat();

    let str_instanceof_comparable = [
        vec![LDC_W],
        v(s_a),
        vec![INSTANCEOF],
        v(comp_idx),
        vec![IRETURN],
    ]
    .concat();
    let str_type_lattice = [
        vec![LDC_W],
        v(s_x),
        vec![INSTANCEOF],
        v(obj_idx),
        vec![ISTORE_2],
        vec![LDC_W],
        v(s_x),
        vec![INSTANCEOF],
        v(comparator_idx),
        vec![ILOAD_2, IADD, IRETURN],
    ]
    .concat();
    let str_checkcast_comparable = [
        vec![LDC_W],
        v(s_b),
        vec![CHECKCAST],
        v(comp_idx),
        vec![LDC_W],
        v(s_a),
        vec![INVOKEINTERFACE],
        v(cmp_obj),
        vec![1, 0],
        vec![IRETURN],
    ]
    .concat();
    let str_checkcast_integer_is_cce = [
        vec![LDC_W],
        v(s_x),
        vec![CHECKCAST],
        v(int_idx),
        vec![POP, ICONST_0, IRETURN],
    ]
    .concat();

    let boolean_instanceof_comparable = [
        vec![ICONST_1, INVOKESTATIC],
        v(bool_value_of),
        vec![INSTANCEOF],
        v(comp_idx),
        vec![IRETURN],
    ]
    .concat();
    let bool_cast = || {
        let mut c = vec![CHECKCAST];
        c.extend_from_slice(&v(comp_idx));
        c
    };
    let boolean_compare_bridge = {
        let mut b: Vec<u8> = vec![ICONST_1, INVOKESTATIC];
        b.extend_from_slice(&v(bool_value_of));
        b.extend_from_slice(&bool_cast());
        b.extend_from_slice(&[ICONST_0, INVOKESTATIC]);
        b.extend_from_slice(&v(bool_value_of));
        b.extend_from_slice(&bool_cast());
        b.extend_from_slice(&[INVOKEINTERFACE]);
        b.extend_from_slice(&v(cmp_obj));
        b.extend_from_slice(&[1, 0]);
        b.extend_from_slice(&[ICONST_0, INVOKESTATIC]);
        b.extend_from_slice(&v(bool_value_of));
        b.extend_from_slice(&bool_cast());
        b.extend_from_slice(&[ICONST_1, INVOKESTATIC]);
        b.extend_from_slice(&v(bool_value_of));
        b.extend_from_slice(&bool_cast());
        b.extend_from_slice(&[INVOKEINTERFACE]);
        b.extend_from_slice(&v(cmp_obj));
        b.extend_from_slice(&[1, 0, ISUB]);
        b.extend_from_slice(&[ICONST_1, INVOKESTATIC]);
        b.extend_from_slice(&v(bool_value_of));
        b.extend_from_slice(&bool_cast());
        b.extend_from_slice(&[ICONST_1, INVOKESTATIC]);
        b.extend_from_slice(&v(bool_value_of));
        b.extend_from_slice(&bool_cast());
        b.extend_from_slice(&[INVOKEINTERFACE]);
        b.extend_from_slice(&v(cmp_obj));
        b.extend_from_slice(&[1, 0, IADD, IRETURN]);
        b
    };
    let boolean_cmp_null_is_npe = [
        vec![ICONST_1, INVOKESTATIC],
        v(bool_value_of),
        vec![CHECKCAST],
        v(comp_idx),
        vec![ACONST_NULL, INVOKEINTERFACE],
        v(cmp_obj),
        vec![1, 0, POP, ICONST_0, IRETURN],
    ]
    .concat();
    let boolean_cmp_wrong_is_cce = [
        vec![ICONST_1, INVOKESTATIC],
        v(bool_value_of),
        vec![CHECKCAST],
        v(comp_idx),
        vec![LDC_W],
        v(s_x),
        vec![INVOKEINTERFACE],
        v(cmp_obj),
        vec![1, 0, POP, ICONST_0, IRETURN],
    ]
    .concat();

    let st = 0x0001 | 0x0008;
    let d_i = a.utf8("()I");
    let ms = vec![
        Method::java(st, a.utf8("ifaceAdd"), d_i, 3, 2, iface_add),
        Method::java(st, a.utf8("ifaceInherited"), d_i, 3, 2, iface_inherited),
        Method::java(st, a.utf8("ifaceIterator"), d_i, 3, 3, iface_iterator),
        Method::java(st, a.utf8("typeChecks"), d_i, 3, 3, type_checks),
        Method::java(st, a.utf8("checkcastOk"), d_i, 3, 1, checkcast_ok),
        Method::java(st, a.utf8("checkcastFail"), d_i, 3, 1, checkcast_fail),
        Method::java(st, a.utf8("emptyDispatch"), d_i, 3, 1, empty_dispatch),
        Method::java(st, a.utf8("oobGet"), d_i, 3, 1, oob_get),
        Method::java(
            st,
            a.utf8("llGetFirstEmpty"),
            d_i,
            3,
            1,
            ll_get_first_empty,
        ),
        Method::java(st, a.utf8("cmeNext"), d_i, 3, 3, cme_next),
        Method::java(st, a.utf8("iseDoubleRemove"), d_i, 3, 3, ise_double_remove),
        Method::java(st, a.utf8("comparableStringDispatch"), d_i, 3, 1, comparable_string_dispatch),
        Method::java(
            st,
            a.utf8("comparableBoxesInstanceof"),
            d_i,
            3,
            1,
            comparable_boxes_instanceof,
        ),
        Method::java(st, a.utf8("comparableIntDispatch"), d_i, 3, 1, comparable_int_dispatch),
        Method::java(st, a.utf8("comparableCharDispatch"), d_i, 3, 1, comparable_char_dispatch),
        Method::java(st, a.utf8("initIntFill"), d_i, 3, 1, init_int_fill),
        Method::java(st, a.utf8("initLongFill"), d_i, 3, 1, init_long_fill),
        Method::java(st, a.utf8("initDoubleFill"), d_i, 3, 1, init_double_fill),
        Method::java(st, a.utf8("initFloatFill"), d_i, 3, 1, init_float_fill),
        Method::java(st, a.utf8("initByteFill"), d_i, 3, 1, init_byte_fill),
        Method::java(st, a.utf8("initShortFill"), d_i, 3, 1, init_short_fill),
        Method::java(st, a.utf8("initCharFill"), d_i, 3, 1, init_char_fill),
        Method::java(st, a.utf8("initBoolFill"), d_i, 3, 1, init_bool_fill),
        Method::java(st, a.utf8("initCtorCmpProbe"), d_i, 3, 1, init_ctor_cmp_probe),
        Method::java(st, a.utf8("initLocalCtorCmp"), d_i, 3, 3, init_local_ctor_cmp),
        Method::java(st, a.utf8("initBoolCmp"), d_i, 3, 1, init_bool_cmp),
        Method::java(st, a.utf8("strInstanceofComparable"), d_i, 3, 1, str_instanceof_comparable),
        Method::java(st, a.utf8("strTypeLattice"), d_i, 3, 3, str_type_lattice),
        Method::java(st, a.utf8("strCheckcastComparable"), d_i, 3, 1, str_checkcast_comparable),
        Method::java(st, a.utf8("strCheckcastIntegerIsCce"), d_i, 3, 1, str_checkcast_integer_is_cce),
        Method::java(st, a.utf8("booleanInstanceofComparable"), d_i, 3, 1, boolean_instanceof_comparable),
        Method::java(st, a.utf8("booleanCompareBridge"), d_i, 3, 1, boolean_compare_bridge),
        Method::java(st, a.utf8("booleanCmpNullIsNpe"), d_i, 3, 1, boolean_cmp_null_is_npe),
        Method::java(st, a.utf8("booleanCmpWrongIsCce"), d_i, 3, 1, boolean_cmp_wrong_is_cce),
    ];
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

fn empty_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("collections/Empty");
    let list_idx = a.class("java/util/List");
    a.build_opts(this_idx, Some(obj_idx), 0x0031, &[], &[], &[list_idx], 52)
}

fn ise_msg_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("collections/IseMsg");
    let al_idx = a.class("java/util/ArrayList");
    let list_idx = a.class("java/util/List");
    let itr_idx = a.class("java/util/Iterator");
    let throwable_idx = a.class("java/lang/Throwable");
    let ise_idx = a.class("java/lang/IllegalStateException");
    let v = |x: u16| vec![(x >> 8) as u8, (x & 0xff) as u8];

    let al_init = {
        let n = a.name_and_type("<init>", "()V");
        a.methodref(al_idx, n)
    };
    let list_add = {
        let n = a.name_and_type("add", "(Ljava/lang/Object;)Z");
        a.interface_methodref(list_idx, n)
    };
    let list_iter = {
        let n = a.name_and_type("iterator", "()Ljava/util/Iterator;");
        a.interface_methodref(list_idx, n)
    };
    let itr_next = {
        let n = a.name_and_type("next", "()Ljava/lang/Object;");
        a.interface_methodref(itr_idx, n)
    };
    let itr_remove = {
        let n = a.name_and_type("remove", "()V");
        a.interface_methodref(itr_idx, n)
    };
    let get_msg = {
        let n = a.name_and_type("getMessage", "()Ljava/lang/String;");
        a.methodref(throwable_idx, n)
    };
    let s_a = {
        let u = a.utf8("a");
        a.add_string(u)
    };

    const ASTORE_3: u8 = 0x4e;
    const ALOAD_3: u8 = 0x2d;
    const IFNONNULL: u8 = 0xc7;

    let mut code: Vec<u8> = Vec::new();
    code.push(NEW);
    code.extend(v(al_idx));
    code.push(DUP);
    code.push(INVOKESPECIAL);
    code.extend(v(al_init));
    code.push(ASTORE_1);
    code.push(ALOAD_1);
    code.push(LDC_W);
    code.extend(v(s_a));
    code.push(INVOKEINTERFACE);
    code.extend(v(list_add));
    code.extend_from_slice(&[0, 0]);
    code.push(POP);
    code.push(ALOAD_1);
    code.push(INVOKEINTERFACE);
    code.extend(v(list_iter));
    code.extend_from_slice(&[0, 0]);
    code.push(ASTORE_2);
    code.push(ALOAD_2);
    code.push(INVOKEINTERFACE);
    code.extend(v(itr_next));
    code.extend_from_slice(&[0, 0]);
    code.push(POP);
    code.push(ALOAD_2);
    code.push(INVOKEINTERFACE);
    code.extend(v(itr_remove));
    code.extend_from_slice(&[0, 0]);
    code.push(ALOAD_2);
    code.push(INVOKEINTERFACE);
    code.extend(v(itr_remove));
    code.extend_from_slice(&[0, 0]);
    code.push(ICONST_0);
    code.push(IRETURN);
    code.push(ASTORE_3);
    code.push(ALOAD_3);
    code.push(INVOKEVIRTUAL);
    code.extend(v(get_msg));
    code.push(IFNONNULL);
    code.extend_from_slice(&5i16.to_be_bytes());
    code.push(ICONST_1);
    code.push(IRETURN);
    code.push(ICONST_0);
    code.push(IRETURN);

    let st = 0x0001 | 0x0008;
    let d_i = a.utf8("()I");
    let n_msg = a.utf8("iseMessageNull");
    let method = Method::java(st, n_msg, d_i, 2, 4, code)
        .with_exceptions(&[(38, 44, 46, ise_idx)]);
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &[method])
}

#[test]
fn iface_dispatch_hits_concrete_native() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(i32_row(&mut m, "ifaceAdd"), 1);
}

/// `Collection.size` is declared on a superinterface of `List`, which resolution has to load.
#[test]
fn iface_dispatch_superinterface_method() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(i32_row(&mut m, "ifaceInherited"), 0);
}

#[test]
fn iface_iterator_walk() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(i32_row(&mut m, "ifaceIterator"), 0);
}

#[test]
fn instanceof_hierarchy() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(i32_row(&mut m, "typeChecks"), 3);
}

#[test]
fn checkcast_widening_ok() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(i32_row(&mut m, "checkcastOk"), 0);
}

#[test]
fn checkcast_bad_is_cce() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(
        fault_class(&mut m, "checkcastFail"),
        "java/lang/ClassCastException"
    );
}

/// The method is declared but not implemented: AbstractMethodError, not NoSuchMethodError (JVMS
/// 5.4.6).
#[test]
fn interface_without_impl_is_ame() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(
        fault_class(&mut m, "emptyDispatch"),
        "java/lang/AbstractMethodError"
    );
}

#[test]
fn list_get_oob_taxonomy() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(
        fault_class(&mut m, "oobGet"),
        "java/lang/IndexOutOfBoundsException"
    );
}

#[test]
fn linked_list_empty_get_taxonomy() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(
        fault_class(&mut m, "llGetFirstEmpty"),
        "java/util/NoSuchElementException"
    );
}

#[test]
fn cme_on_mutate_then_next() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(
        fault_class(&mut m, "cmeNext"),
        "java/util/ConcurrentModificationException"
    );
}

#[test]
fn itr_double_remove_is_ise() {
    let mut m = world(vec![
        ("collections/Main", main_bytes()),
        ("collections/Empty", empty_bytes()),
    ]);
    assert_eq!(
        fault_class(&mut m, "iseDoubleRemove"),
        "java/lang/IllegalStateException"
    );
}

/// As in the JDK, `getMessage()` of the iterator's IllegalStateException is null, not empty.
#[test]
fn itr_ise_message_is_null() {
    let mut m = world(vec![("collections/IseMsg", ise_msg_bytes())]);
    let out = m
        .invoke_static("collections/IseMsg", "iseMessageNull", "()I", &[])
        .unwrap_or_else(|e| panic!("iseMessageNull: {e}"));
    match out {
        Some(Value::Int(1)) => {}
        other => panic!("iseMessageNull: getMessage() must be null, got {other:?}"),
    }
}

#[test]
fn comparable_string_dispatch() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "comparableStringDispatch"), -2);
}

#[test]
fn comparable_boxes_instanceof() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "comparableBoxesInstanceof"), 7);
}

#[test]
fn comparable_int_checkcast_dispatch() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "comparableIntDispatch"), 1);
}

#[test]
fn comparable_char_checkcast_dispatch() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "comparableCharDispatch"), -1);
}

#[test]
fn init_new_integer_compareto_probe() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "initCtorCmpProbe"), 1);
}

#[test]
fn init_local_ctor_stack_shape() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "initLocalCtorCmp"), 1);
}

#[test]
fn init_box_ctor_fills_receiver() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "initIntFill"), 3);
    assert_eq!(i32_row(&mut m, "initLongFill"), 5);
    assert_eq!(i32_row(&mut m, "initDoubleFill"), 2);
    assert_eq!(i32_row(&mut m, "initFloatFill"), 1);
    assert_eq!(i32_row(&mut m, "initByteFill"), 7);
    assert_eq!(i32_row(&mut m, "initShortFill"), 9);
    assert_eq!(i32_row(&mut m, "initCharFill"), 99);
    assert_eq!(i32_row(&mut m, "initBoolFill"), 1);
}

#[test]
fn init_new_boolean_compareto() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "initBoolCmp"), 1);
}

#[test]
fn str_instanceof_comparable() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "strInstanceofComparable"), 1);
}

#[test]
fn str_type_lattice_negative_half() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "strTypeLattice"), 1);
}

#[test]
fn str_checkcast_comparable_dispatch() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "strCheckcastComparable"), 1);
}

#[test]
fn str_checkcast_integer_is_cce() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(
        fault_class(&mut m, "strCheckcastIntegerIsCce"),
        "java/lang/ClassCastException"
    );
}

#[test]
fn boolean_instanceof_comparable() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "booleanInstanceofComparable"), 1);
}

#[test]
fn boolean_compare_bridge() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "booleanCompareBridge"), 2);
}

#[test]
fn boolean_cmp_null_is_npe() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(
        fault_class(&mut m, "booleanCmpNullIsNpe"),
        "java/lang/NullPointerException"
    );
}

#[test]
fn boolean_cmp_wrong_kind_is_cce() {
    let mut m = world(vec![("collections/Main", main_bytes())]);
    assert_eq!(
        fault_class(&mut m, "booleanCmpWrongIsCce"),
        "java/lang/ClassCastException"
    );
}





