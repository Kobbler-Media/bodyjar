//! The `java.util` map family, `BitSet` and a few utilities reached from hand-built bytecode.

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
        .invoke_static("maps/Main", method, "()I", &[])
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    match out {
        Some(Value::Int(i)) => i,
        other => panic!("{method}: expected an int, got {other:?}"),
    }
}

/// Runs a `maps/Main` method that must fault and returns the exception's internal class name.
fn fault_class(m: &mut Machine, method: &str) -> String {
    let err = m
        .invoke_static("maps/Main", method, "()I", &[])
        .err()
        .unwrap_or_else(|| panic!("{method}: expected a fault"));
    let f = match err {
        bdj_vm::VmError::Java(f) => f,
        bdj_vm::VmError::Thrown(t) => return t.class_name.to_string(),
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
const ACONST_NULL: u8 = 0x01;
const ICONST_0: u8 = 0x03;
const ASTORE_0: u8 = 0x4b;
const ASTORE_1: u8 = 0x4c;
const ASTORE_2: u8 = 0x4d;
const ALOAD_0: u8 = 0x2a;
const ALOAD_1: u8 = 0x2b;
const ALOAD_2: u8 = 0x2c;
const BIPUSH: u8 = 0x10;
const LDC: u8 = 0x12;
const LDC_W: u8 = 0x13;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKESTATIC: u8 = 0xb8;
const INVOKEINTERFACE: u8 = 0xb9;
const CHECKCAST: u8 = 0xc0;
const ISUB: u8 = 0x64;
const ICONST_1: u8 = 0x04;
const ISTORE_3: u8 = 0x3e;
const ILOAD_3: u8 = 0x1d;
const ISHL: u8 = 0x78;
const IOR: u8 = 0x80;
const SIPUSH: u8 = 0x11;
const ICONST_2: u8 = 0x05;
const ICONST_3: u8 = 0x06;
const ICONST_4: u8 = 0x07;
const ILOAD_2: u8 = 0x1c;
const ISTORE_2: u8 = 0x3d;
const ASTORE_3: u8 = 0x4e;
const ALOAD_3: u8 = 0x2d;
const IXOR: u8 = 0x82; // this VM's table groups bitwise ops by operation
const INEG: u8 = 0x74;
const USHR: u8 = 0x7c;

fn invokeinterface(_a: &mut Assembler, m: u16) -> Vec<u8> {
    let mut v = vec![INVOKEINTERFACE];
    v.extend_from_slice(&m.to_be_bytes());
    v.extend_from_slice(&[1, 0]);
    v
}

fn ldc1(x: u16) -> Vec<u8> {
    if x < 256 {
        vec![LDC, x as u8]
    } else {
        let mut v = vec![LDC_W];
        v.extend_from_slice(&x.to_be_bytes());
        v
    }
}

fn ldc2(x: u16, y: u16) -> Vec<u8> {
    let mut v = ldc1(x);
    v.extend(ldc1(y));
    v
}

fn invokespecial(_a: &mut Assembler, m: u16) -> Vec<u8> {
    let mut v = vec![INVOKESPECIAL];
    v.extend_from_slice(&m.to_be_bytes());
    v
}

fn new_init(a: &mut Assembler, class_idx: u16, init_idx: u16) -> Vec<u8> {
    let mut v = vec![NEW];
    v.extend_from_slice(&class_idx.to_be_bytes());
    v.push(DUP);
    v.extend(invokespecial(a, init_idx));
    v
}

fn checkcast(_a: &mut Assembler, class_idx: u16) -> Vec<u8> {
    let mut v = vec![CHECKCAST];
    v.extend_from_slice(&class_idx.to_be_bytes());
    v
}

fn main_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("maps/Main");
    let hm_idx = a.class("java/util/HashMap");
    let ht_idx = a.class("java/util/Hashtable");
    let set_idx = a.class("java/util/Set");
    let itr_idx = a.class("java/util/Iterator");
    let entry_idx = a.class("java/util/Map$Entry");
    let str_idx = a.class("java/lang/String");
    let enum_idx = a.class("java/util/Enumeration");
    let bs_idx = a.class("java/util/BitSet");
    let stk_idx = a.class("java/util/StringTokenizer");
    let coll_idx = a.class("java/util/Collections");
    let al_idx = a.class("java/util/ArrayList");
    let hs_idx = a.class("java/util/HashSet");
    let list_idx = a.class("java/util/List");
    let s_x = {
        let u = a.utf8("x");
        a.add_string(u)
    };
    let s_y = {
        let u = a.utf8("y");
        a.add_string(u)
    };

    let hm_init = {
        let n = a.name_and_type("<init>", "()V");
        a.methodref(hm_idx, n)
    };
    let ht_init = {
        let n = a.name_and_type("<init>", "()V");
        a.methodref(ht_idx, n)
    };
    let s_k = {
        let u = a.utf8("k");
        a.add_string(u)
    };
    let s_v = {
        let u = a.utf8("v");
        a.add_string(u)
    };
    let s_1 = {
        let u = a.utf8("1");
        a.add_string(u)
    };
    let s_2 = {
        let u = a.utf8("2");
        a.add_string(u)
    };
    let s_b = {
        let u = a.utf8("b");
        a.add_string(u)
    };

    let hm_put = {
        let n = a.name_and_type("put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;");
        a.methodref(hm_idx, n)
    };
    let hm_key_set = {
        let n = a.name_and_type("keySet", "()Ljava/util/Set;");
        a.methodref(hm_idx, n)
    };
    let hm_entry_set = {
        let n = a.name_and_type("entrySet", "()Ljava/util/Set;");
        a.methodref(hm_idx, n)
    };
    let ht_put = {
        let n = a.name_and_type("put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;");
        a.methodref(ht_idx, n)
    };
    let ht_keys = {
        let n = a.name_and_type("keys", "()Ljava/util/Enumeration;");
        a.methodref(ht_idx, n)
    };
    let set_iter = {
        let n = a.name_and_type("iterator", "()Ljava/util/Iterator;");
        a.interface_methodref(set_idx, n)
    };
    let al_init = {
        let n = a.name_and_type("<init>", "()V");
        a.methodref(al_idx, n)
    };
    let hs_init = {
        let n = a.name_and_type("<init>", "()V");
        a.methodref(hs_idx, n)
    };
    let list_add = {
        let n = a.name_and_type("add", "(Ljava/lang/Object;)Z");
        a.interface_methodref(list_idx, n)
    };
    let set_add = {
        let n = a.name_and_type("add", "(Ljava/lang/Object;)Z");
        a.interface_methodref(set_idx, n)
    };
    let list_size = {
        let n = a.name_and_type("size", "()I");
        a.interface_methodref(list_idx, n)
    };
    let list_add_all = {
        let n = a.name_and_type("addAll", "(Ljava/util/Collection;)Z");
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
    let entry_get_key = {
        let n = a.name_and_type("getKey", "()Ljava/lang/Object;");
        a.interface_methodref(entry_idx, n)
    };
    let entry_set_val_m = {
        // `setValue` returns the old value, as javac emits it.
        let n = a.name_and_type("setValue", "(Ljava/lang/Object;)Ljava/lang/Object;");
        a.interface_methodref(entry_idx, n)
    };
    let str_equals = {
        let n = a.name_and_type("equals", "(Ljava/lang/Object;)Z");
        a.methodref(str_idx, n)
    };
    let enum_more = {
        let n = a.name_and_type("hasMoreElements", "()Z");
        a.interface_methodref(enum_idx, n)
    };
    let enum_next = {
        let n = a.name_and_type("nextElement", "()Ljava/lang/Object;");
        a.interface_methodref(enum_idx, n)
    };
    let bs_get = {
        let n = a.name_and_type("get", "(I)Z");
        a.methodref(bs_idx, n)
    };
    let bs_init = {
        let n = a.name_and_type("<init>", "()V");
        a.methodref(bs_idx, n)
    };
    let bs_set_i = {
        let n = a.name_and_type("set", "(I)V");
        a.methodref(bs_idx, n)
    };
    let bs_clear_i = {
        let n = a.name_and_type("clear", "(I)V");
        a.methodref(bs_idx, n)
    };
    let bs_or = {
        let n = a.name_and_type("or", "(Ljava/util/BitSet;)V");
        a.methodref(bs_idx, n)
    };
    let bs_and_not = {
        let n = a.name_and_type("andNot", "(Ljava/util/BitSet;)V");
        a.methodref(bs_idx, n)
    };
    let bs_card = {
        let n = a.name_and_type("cardinality", "()I");
        a.methodref(bs_idx, n)
    };
    let bs_size_m = {
        let n = a.name_and_type("size", "()I");
        a.methodref(bs_idx, n)
    };
    let stk_init = {
        let n = a.name_and_type("<init>", "(Ljava/lang/String;)V");
        a.methodref(stk_idx, n)
    };
    let coll_sort = {
        let n = a.name_and_type("sort", "(Ljava/util/List;)V");
        a.methodref(coll_idx, n)
    };
    let d_i = a.utf8("()I");
    let st = 0x0001 | 0x0008 | 0x0010; // public static

    // entryDispatch: 1 if `getKey` through `Map$Entry` gives "k".
    let mut entry_dispatch = new_init(&mut a, hm_idx, hm_init);
    entry_dispatch.push(ASTORE_0);
    entry_dispatch.push(ALOAD_0);
    entry_dispatch.extend(ldc2(s_k, s_v));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&hm_put.to_be_bytes());
        entry_dispatch.extend(c);
    }
    entry_dispatch.push(POP);
    entry_dispatch.push(ALOAD_0);
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&hm_entry_set.to_be_bytes());
        entry_dispatch.extend(c);
    }
    entry_dispatch.push(ASTORE_1);
    entry_dispatch.push(ALOAD_1);
    entry_dispatch.extend(invokeinterface(&mut a, set_iter));
    entry_dispatch.push(ASTORE_2);
    entry_dispatch.push(ALOAD_2);
    entry_dispatch.extend(invokeinterface(&mut a, itr_next));
    entry_dispatch.extend(checkcast(&mut a, entry_idx));
    entry_dispatch.extend(invokeinterface(&mut a, entry_get_key));
    entry_dispatch.extend(checkcast(&mut a, str_idx));
    entry_dispatch.extend(ldc1(s_k));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&str_equals.to_be_bytes());
        entry_dispatch.extend(c);
    }
    entry_dispatch.push(IRETURN);

    // entrySetValue: `setValue` through `Map$Entry` must change the map.
    let mut entry_set_value = new_init(&mut a, hm_idx, hm_init);
    entry_set_value.push(ASTORE_0);
    entry_set_value.push(ALOAD_0);
    entry_set_value.extend(ldc2(s_k, s_v));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&hm_put.to_be_bytes());
        entry_set_value.extend(c);
    }
    entry_set_value.push(POP);
    entry_set_value.push(ALOAD_0);
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&hm_entry_set.to_be_bytes());
        entry_set_value.extend(c);
    }
    entry_set_value.push(ASTORE_1);
    entry_set_value.push(ALOAD_1);
    entry_set_value.extend(invokeinterface(&mut a, set_iter));
    entry_set_value.push(ASTORE_2);
    entry_set_value.push(ALOAD_2);
    entry_set_value.extend(invokeinterface(&mut a, itr_next));
    entry_set_value.extend(checkcast(&mut a, entry_idx));
    entry_set_value.extend(ldc1(s_2));
    entry_set_value.extend(invokeinterface(&mut a, entry_set_val_m));
    entry_set_value.push(POP); // the old value (JDK 27's return)
    entry_set_value.push(ALOAD_0);
    {
        let n = a.name_and_type("get", "(Ljava/lang/Object;)Ljava/lang/Object;");
        let g = a.methodref(hm_idx, n);
        let mut c = ldc1(s_k);
        c.push(INVOKEVIRTUAL);
        c.extend_from_slice(&g.to_be_bytes());
        entry_set_value.extend(c);
    }
    entry_set_value.extend(checkcast(&mut a, str_idx));
    entry_set_value.extend(ldc1(s_2));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&str_equals.to_be_bytes());
        entry_set_value.extend(c);
    }
    entry_set_value.push(IRETURN);

    // viewCme: adding a key during iteration.
    let mut view_cme = new_init(&mut a, hm_idx, hm_init);
    view_cme.push(ASTORE_0);
    view_cme.push(ALOAD_0);
    view_cme.extend(ldc2(s_k, s_v));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&hm_put.to_be_bytes());
        view_cme.extend(c);
    }
    view_cme.push(POP);
    view_cme.push(ALOAD_0);
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&hm_key_set.to_be_bytes());
        view_cme.extend(c);
    }
    view_cme.push(ASTORE_1);
    view_cme.push(ALOAD_1);
    view_cme.extend(invokeinterface(&mut a, set_iter));
    view_cme.push(ASTORE_2);
    view_cme.push(ALOAD_2);
    view_cme.extend(invokeinterface(&mut a, itr_next));
    view_cme.push(POP);
    view_cme.push(ALOAD_0);
    view_cme.extend(ldc2(s_b, s_2));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&hm_put.to_be_bytes());
        view_cme.extend(c);
    }
    view_cme.push(POP);
    view_cme.push(ALOAD_2);
    view_cme.extend(invokeinterface(&mut a, itr_has_next));
    view_cme.push(POP);
    view_cme.push(ALOAD_2);
    view_cme.extend(invokeinterface(&mut a, itr_next));
    view_cme.push(POP);
    view_cme.push(ICONST_0);
    view_cme.push(IRETURN);

    // htNullKey: a null key.
    let mut ht_null = new_init(&mut a, ht_idx, ht_init);
    ht_null.push(ACONST_NULL);
    ht_null.extend(ldc1(s_v));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&ht_put.to_be_bytes());
        ht_null.extend(c);
    }
    ht_null.push(POP);
    ht_null.push(ICONST_0);
    ht_null.push(IRETURN);

    // htEnumWalk: keys() gives "2" first, then "1".
    let mut ht_enum_walk = new_init(&mut a, ht_idx, ht_init);
    ht_enum_walk.push(ASTORE_0);
    ht_enum_walk.push(ALOAD_0);
    ht_enum_walk.extend(ldc2(s_1, s_v));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&ht_put.to_be_bytes());
        ht_enum_walk.extend(c);
    }
    ht_enum_walk.push(POP);
    ht_enum_walk.push(ALOAD_0);
    ht_enum_walk.extend(ldc2(s_2, s_1));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&ht_put.to_be_bytes());
        ht_enum_walk.extend(c);
    }
    ht_enum_walk.push(POP);
    ht_enum_walk.push(ALOAD_0);
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&ht_keys.to_be_bytes());
        ht_enum_walk.extend(c);
    }
    ht_enum_walk.push(ASTORE_1);
    ht_enum_walk.push(ALOAD_1);
    ht_enum_walk.extend(invokeinterface(&mut a, enum_more));
    ht_enum_walk.push(POP);
    ht_enum_walk.push(ALOAD_1);
    ht_enum_walk.extend(invokeinterface(&mut a, enum_next));
    ht_enum_walk.extend(checkcast(&mut a, str_idx));
    ht_enum_walk.extend(ldc1(s_2));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&str_equals.to_be_bytes());
        ht_enum_walk.extend(c);
    }
    ht_enum_walk.push(IRETURN);

    // htEnumExhausted: a third nextElement.
    let mut ht_enum_ex = new_init(&mut a, ht_idx, ht_init);
    ht_enum_ex.push(ASTORE_0);
    ht_enum_ex.push(ALOAD_0);
    ht_enum_ex.extend(ldc2(s_1, s_v));
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&ht_put.to_be_bytes());
        ht_enum_ex.extend(c);
    }
    ht_enum_ex.push(POP);
    ht_enum_ex.push(ALOAD_0);
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&ht_keys.to_be_bytes());
        ht_enum_ex.extend(c);
    }
    ht_enum_ex.push(ASTORE_1);
    ht_enum_ex.push(ALOAD_1);
    ht_enum_ex.extend(invokeinterface(&mut a, enum_next));
    ht_enum_ex.push(POP);
    ht_enum_ex.push(ALOAD_1);
    ht_enum_ex.extend(invokeinterface(&mut a, enum_next));
    ht_enum_ex.push(POP);
    ht_enum_ex.push(ICONST_0);
    ht_enum_ex.push(IRETURN);

    // bitsGetNeg: BitSet.get(-1).
    let mut bits_neg = new_init(&mut a, bs_idx, bs_init);
    bits_neg.push(BIPUSH);
    bits_neg.push(0xff); // -1
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&bs_get.to_be_bytes());
        bits_neg.extend(c);
    }
    bits_neg.push(POP);
    bits_neg.push(ICONST_0);
    bits_neg.push(IRETURN);

    // stkNull: new StringTokenizer(null).
    let mut stk_null = vec![NEW];
    stk_null.extend_from_slice(&stk_idx.to_be_bytes());
    stk_null.push(DUP);
    stk_null.push(ACONST_NULL);
    stk_null.extend(invokespecial(&mut a, stk_init));
    stk_null.push(POP);
    stk_null.push(ICONST_0);
    stk_null.push(IRETURN);

    // collSortNull: Collections.sort(null).
    let mut sort_null = vec![ACONST_NULL];
    sort_null.push(INVOKESTATIC);
    sort_null.extend_from_slice(&coll_sort.to_be_bytes());
    sort_null.push(ICONST_0);
    sort_null.push(IRETURN);

    // addAllDispatch: `List.addAll(hashSet)` through `invokeinterface`. 1 if the list is then
    // [x, x, y] and the call returned true.
    let mut add_all_dispatch = new_init(&mut a, al_idx, al_init);
    add_all_dispatch.push(ASTORE_1);
    add_all_dispatch.push(ALOAD_1);
    add_all_dispatch.extend(ldc1(s_x));
    add_all_dispatch.extend(invokeinterface(&mut a, list_add));
    add_all_dispatch.push(POP);
    add_all_dispatch.extend(new_init(&mut a, hs_idx, hs_init));
    add_all_dispatch.push(ASTORE_2);
    add_all_dispatch.push(ALOAD_2);
    add_all_dispatch.extend(ldc1(s_x));
    add_all_dispatch.extend(invokeinterface(&mut a, set_add));
    add_all_dispatch.push(POP);
    add_all_dispatch.push(ALOAD_2);
    add_all_dispatch.extend(ldc1(s_y));
    add_all_dispatch.extend(invokeinterface(&mut a, set_add));
    add_all_dispatch.push(POP);
    add_all_dispatch.push(ALOAD_1);
    add_all_dispatch.push(ALOAD_2);
    add_all_dispatch.extend(invokeinterface(&mut a, list_add_all));
    add_all_dispatch.push(ISTORE_3);
    add_all_dispatch.push(ALOAD_1);
    add_all_dispatch.extend(invokeinterface(&mut a, list_size));
    add_all_dispatch.push(BIPUSH);
    add_all_dispatch.push(3);
    add_all_dispatch.push(ISUB);
    add_all_dispatch.push(ICONST_1);
    add_all_dispatch.push(ISHL);
    add_all_dispatch.push(ILOAD_3);
    add_all_dispatch.push(IOR);
    add_all_dispatch.push(IRETURN);

    // Each BitSet method ORs its mismatches into `v` and returns 1 if `v` is 0, without branches.
    let set_bit = |recv: u8, bit: i32, mref: u16| -> Vec<u8> {
        let mut c = vec![recv];
        if (-128..128).contains(&bit) {
            c.push(BIPUSH);
            c.push(bit as u8);
        } else {
            c.push(SIPUSH);
            c.extend_from_slice(&(bit as i16).to_be_bytes());
        }
        c.push(INVOKEVIRTUAL);
        c.extend_from_slice(&mref.to_be_bytes());
        c
    };
    let inv_i = |mref: u16| -> Vec<u8> {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&mref.to_be_bytes());
        c
    };
    let zret = || vec![DUP, INEG, IOR, BIPUSH, 31, USHR, ICONST_1, IXOR, IRETURN];

    // {0,3,100}.or({3,4}), an argument with fewer words: {0,3,4,100}, size 128.
    let mut bits_or_smaller = new_init(&mut a, bs_idx, bs_init);
    bits_or_smaller.push(ASTORE_0);
    bits_or_smaller.extend(new_init(&mut a, bs_idx, bs_init));
    bits_or_smaller.push(ASTORE_1);
    bits_or_smaller.extend(set_bit(ALOAD_0, 0, bs_set_i));
    bits_or_smaller.extend(set_bit(ALOAD_0, 3, bs_set_i));
    bits_or_smaller.extend(set_bit(ALOAD_0, 100, bs_set_i));
    bits_or_smaller.extend(set_bit(ALOAD_1, 3, bs_set_i));
    bits_or_smaller.extend(set_bit(ALOAD_1, 4, bs_set_i));
    bits_or_smaller.push(ALOAD_0);
    bits_or_smaller.push(ALOAD_1);
    bits_or_smaller.push(INVOKEVIRTUAL);
    bits_or_smaller.extend_from_slice(&bs_or.to_be_bytes());
    bits_or_smaller.push(ALOAD_0);
    bits_or_smaller.extend(inv_i(bs_card));
    bits_or_smaller.push(ISTORE_3);
    bits_or_smaller.push(ALOAD_0);
    bits_or_smaller.extend(inv_i(bs_size_m));
    bits_or_smaller.push(SIPUSH);
    bits_or_smaller.extend_from_slice(&128i16.to_be_bytes());
    bits_or_smaller.push(ISUB);
    bits_or_smaller.push(ISTORE_2);
    bits_or_smaller.push(ILOAD_3);
    bits_or_smaller.push(ICONST_4);
    bits_or_smaller.push(IXOR);
    bits_or_smaller.push(ILOAD_2);
    bits_or_smaller.push(IOR);
    bits_or_smaller.extend(zret());

    // The argument's array is longer than its words in use: {0,64,150} stays, size 256.
    let mut bits_or_grow = new_init(&mut a, bs_idx, bs_init);
    bits_or_grow.push(ASTORE_0);
    bits_or_grow.extend(new_init(&mut a, bs_idx, bs_init));
    bits_or_grow.push(ASTORE_1);
    bits_or_grow.extend(set_bit(ALOAD_0, 0, bs_set_i));
    bits_or_grow.extend(set_bit(ALOAD_0, 64, bs_set_i));
    bits_or_grow.extend(set_bit(ALOAD_0, 150, bs_set_i));
    bits_or_grow.extend(set_bit(ALOAD_1, 0, bs_set_i));
    bits_or_grow.extend(set_bit(ALOAD_1, 64, bs_set_i));
    bits_or_grow.extend(set_bit(ALOAD_1, 64, bs_clear_i));
    bits_or_grow.push(ALOAD_0);
    bits_or_grow.push(ALOAD_1);
    bits_or_grow.push(INVOKEVIRTUAL);
    bits_or_grow.extend_from_slice(&bs_or.to_be_bytes());
    bits_or_grow.push(ALOAD_0);
    bits_or_grow.extend(inv_i(bs_card));
    bits_or_grow.push(ISTORE_3);
    bits_or_grow.push(ALOAD_0);
    bits_or_grow.extend(inv_i(bs_size_m));
    bits_or_grow.push(SIPUSH);
    bits_or_grow.extend_from_slice(&256i16.to_be_bytes());
    bits_or_grow.push(ISUB);
    bits_or_grow.push(ISTORE_2);
    bits_or_grow.push(ILOAD_3);
    bits_or_grow.push(ICONST_3);
    bits_or_grow.push(IXOR);
    bits_or_grow.push(ILOAD_2);
    bits_or_grow.push(IOR);
    bits_or_grow.push(ALOAD_1);
    bits_or_grow.push(ICONST_0);
    bits_or_grow.extend(inv_i(bs_get));
    bits_or_grow.push(ICONST_1);
    bits_or_grow.push(IXOR);
    bits_or_grow.push(IOR);
    bits_or_grow.extend(zret());

    // {1,80,200}.andNot({80}) gives {1,200}; {1}.andNot({80,200}) gives {1}.
    let mut bits_and_not = new_init(&mut a, bs_idx, bs_init);
    bits_and_not.push(ASTORE_0); // p
    bits_and_not.extend(new_init(&mut a, bs_idx, bs_init));
    bits_and_not.push(ASTORE_1); // q
    bits_and_not.extend(set_bit(ALOAD_0, 1, bs_set_i));
    bits_and_not.extend(set_bit(ALOAD_0, 80, bs_set_i));
    bits_and_not.extend(set_bit(ALOAD_0, 200, bs_set_i));
    bits_and_not.extend(set_bit(ALOAD_1, 80, bs_set_i));
    bits_and_not.push(ALOAD_0);
    bits_and_not.push(ALOAD_1);
    bits_and_not.push(INVOKEVIRTUAL);
    bits_and_not.extend_from_slice(&bs_and_not.to_be_bytes());
    bits_and_not.extend(new_init(&mut a, bs_idx, bs_init));
    bits_and_not.push(ASTORE_2); // m
    bits_and_not.extend(new_init(&mut a, bs_idx, bs_init));
    bits_and_not.push(ASTORE_3); // n
    bits_and_not.extend(set_bit(ALOAD_2, 1, bs_set_i));
    bits_and_not.extend(set_bit(ALOAD_3, 80, bs_set_i));
    bits_and_not.extend(set_bit(ALOAD_3, 200, bs_set_i));
    bits_and_not.push(ALOAD_2);
    bits_and_not.push(ALOAD_3);
    bits_and_not.push(INVOKEVIRTUAL);
    bits_and_not.extend_from_slice(&bs_and_not.to_be_bytes());
    // Locals 0..3 all hold BitSets, so the results stay on the stack.
    bits_and_not.push(ALOAD_0);
    bits_and_not.extend(inv_i(bs_card));
    bits_and_not.push(ICONST_2);
    bits_and_not.push(IXOR);
    bits_and_not.push(ALOAD_0);
    bits_and_not.extend(inv_i(bs_size_m));
    bits_and_not.push(SIPUSH);
    bits_and_not.extend_from_slice(&256i16.to_be_bytes());
    bits_and_not.push(ISUB);
    bits_and_not.push(IOR);
    bits_and_not.push(DUP);
    bits_and_not.push(INEG);
    bits_and_not.push(IOR);
    bits_and_not.push(BIPUSH);
    bits_and_not.push(31);
    bits_and_not.push(USHR);
    bits_and_not.push(ICONST_1);
    bits_and_not.push(IXOR);
    bits_and_not.push(ICONST_1);
    bits_and_not.push(ISHL);
    // v2 = (m.size - 64) | (m.get(1) ^ 1) | m.get(80), 0 on match.
    bits_and_not.push(ALOAD_2);
    bits_and_not.extend(inv_i(bs_size_m));
    bits_and_not.push(BIPUSH);
    bits_and_not.push(64);
    bits_and_not.push(ISUB);
    bits_and_not.push(ALOAD_2);
    bits_and_not.push(ICONST_1);
    bits_and_not.extend(inv_i(bs_get));
    bits_and_not.push(ICONST_1);
    bits_and_not.push(IXOR);
    bits_and_not.push(IOR);
    bits_and_not.push(ALOAD_2);
    bits_and_not.push(BIPUSH);
    bits_and_not.push(80);
    bits_and_not.extend(inv_i(bs_get));
    bits_and_not.push(IOR);
    bits_and_not.push(DUP);
    bits_and_not.push(INEG);
    bits_and_not.push(IOR);
    bits_and_not.push(BIPUSH);
    bits_and_not.push(31);
    bits_and_not.push(USHR);
    bits_and_not.push(ICONST_1);
    bits_and_not.push(IXOR);
    bits_and_not.push(IOR);
    bits_and_not.push(IRETURN);

    let ms = vec![
        Method::java(st, a.utf8("entryDispatch"), d_i, 4, 4, entry_dispatch),
        Method::java(st, a.utf8("addAllDispatch"), d_i, 4, 4, add_all_dispatch),
        Method::java(st, a.utf8("entrySetValue"), d_i, 4, 4, entry_set_value),
        Method::java(st, a.utf8("viewCme"), d_i, 4, 4, view_cme),
        Method::java(st, a.utf8("htNullKey"), d_i, 3, 2, ht_null),
        Method::java(st, a.utf8("htEnumWalk"), d_i, 3, 3, ht_enum_walk),
        Method::java(st, a.utf8("htEnumExhausted"), d_i, 3, 3, ht_enum_ex),
        Method::java(st, a.utf8("bitsGetNeg"), d_i, 2, 1, bits_neg),
        Method::java(st, a.utf8("bitsOrSmaller"), d_i, 3, 4, bits_or_smaller),
        Method::java(st, a.utf8("bitsOrGrowClear"), d_i, 3, 4, bits_or_grow),
        Method::java(st, a.utf8("bitsAndNot"), d_i, 4, 4, bits_and_not),
        Method::java(st, a.utf8("stkNull"), d_i, 2, 1, stk_null),
        Method::java(st, a.utf8("collSortNull"), d_i, 1, 1, sort_null),
    ];
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

fn plain_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("maps/Plain");
    let init = {
        let n = a.name_and_type("<init>", "()V");
        let m = a.methodref(obj_idx, n);
        let mut c = vec![NEW];
        c.extend_from_slice(&obj_idx.to_be_bytes());
        c.push(DUP);
        c.extend(invokespecial(&mut a, m));
        c.push(0xb1); // return
        c
    };
    let name = a.utf8("<init>");
    let desc = a.utf8("()V");
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &[Method::java(0x0001, name, desc, 1, 1, init)])
}

/// A `HashMap` method called on a `maps/Plain` receiver.
fn hostile_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("maps/Hostile");
    let plain_idx = a.class("maps/Plain");
    let hm_idx = a.class("java/util/HashMap");
    let plain_init = {
        let n = a.name_and_type("<init>", "()V");
        a.methodref(plain_idx, n)
    };
    let hm_put = {
        let n = a.name_and_type("put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;");
        a.methodref(hm_idx, n)
    };
    let d_i = a.utf8("()I");
    let mut put_plain = vec![NEW];
    put_plain.extend_from_slice(&plain_idx.to_be_bytes());
    put_plain.push(DUP);
    put_plain.extend(invokespecial(&mut a, plain_init));
    put_plain.push(ASTORE_0);
    put_plain.push(ALOAD_0);
    {
        let u = a.utf8("k");
        let s = a.add_string(u);
        put_plain.extend(ldc1(s));
    }
    put_plain.push(ACONST_NULL);
    {
        let mut c = vec![INVOKEVIRTUAL];
        c.extend_from_slice(&hm_put.to_be_bytes());
        put_plain.extend(c);
    }
    put_plain.push(POP);
    put_plain.push(ICONST_0);
    put_plain.push(IRETURN);
    let name = a.utf8("putOnPlain");
    a.build(
        this_idx,
        Some(obj_idx),
        0x0031,
        &[],
        &[Method::java(0x0001 | 0x0008, name, d_i, 3, 2, put_plain)],
    )
}

#[test]
fn map_entry_interface_dispatch() {
    let mut m = world(vec![
        ("maps/Main", main_bytes()),
        ("maps/Plain", plain_bytes()),
        ("maps/Hostile", hostile_bytes()),
    ]);
    assert_eq!(i32_row(&mut m, "entryDispatch"), 1);
    assert_eq!(i32_row(&mut m, "entrySetValue"), 1);
}

#[test]
fn map_view_cme() {
    let mut m = world(vec![("maps/Main", main_bytes())]);
    assert_eq!(
        fault_class(&mut m, "viewCme"),
        "java/util/ConcurrentModificationException"
    );
}

#[test]
fn hashtable_null_key_is_npe() {
    let mut m = world(vec![("maps/Main", main_bytes())]);
    assert_eq!(fault_class(&mut m, "htNullKey"), "java/lang/NullPointerException");
}

/// "2" is in bucket 10 and "1" in bucket 9, and keys() walks the buckets downwards.
#[test]
fn hashtable_enumeration_walk() {
    let mut m = world(vec![("maps/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "htEnumWalk"), 1);
    assert_eq!(
        fault_class(&mut m, "htEnumExhausted"),
        "java/util/NoSuchElementException"
    );
}

#[test]
fn bitset_negative_index_is_ioobe() {
    let mut m = world(vec![("maps/Main", main_bytes())]);
    assert_eq!(
        fault_class(&mut m, "bitsGetNeg"),
        "java/lang/IndexOutOfBoundsException"
    );
}

/// `BitSet.or` must not read the argument past its words in use.
#[test]
fn bitset_or_with_smaller_argument_is_jdk() {
    let mut m = world(vec![("maps/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "bitsOrSmaller"), 1);
    assert_eq!(i32_row(&mut m, "bitsOrGrowClear"), 1);
}

#[test]
fn bitset_and_not_is_jdk() {
    let mut m = world(vec![("maps/Main", main_bytes())]);
    // r = (z1 << 1) | z2, 3 if both match.
    assert_eq!(i32_row(&mut m, "bitsAndNot"), 3);
}

#[test]
fn collection_add_all_dispatch() {
    let mut m = world(vec![("maps/Main", main_bytes())]);
    assert_eq!(i32_row(&mut m, "addAllDispatch"), 1);
}

#[test]
fn utility_nulls_are_npe() {
    let mut m = world(vec![("maps/Main", main_bytes())]);
    assert_eq!(fault_class(&mut m, "stkNull"), "java/lang/NullPointerException");
    assert_eq!(
        fault_class(&mut m, "collSortNull"),
        "java/lang/NullPointerException"
    );
}

#[test]
fn map_native_hostile_receiver_is_icce() {
    let mut m = world(vec![
        ("maps/Main", main_bytes()),
        ("maps/Plain", plain_bytes()),
        ("maps/Hostile", hostile_bytes()),
    ]);
    let err = m
        .invoke_static("maps/Hostile", "putOnPlain", "()I", &[])
        .expect_err("putOnPlain must fault");
    match err {
        bdj_vm::VmError::Java(f) => {
            assert_eq!(
                f.java_class().unwrap_or(""),
                "java/lang/IncompatibleClassChangeError",
                "hostile receiver: {f:?}"
            );
        }
        other => panic!("expected a Java fault, got {other:?}"),
    }
}

