//! `Throwable`, `Class` objects and exception messages, from hand-built bytecode.

mod common;

use bdj_vm::{JavaFault, Machine, MapClassLoader, Value, VmError};
use common::{
    exception_stub_classes, jdk_stub_classes, object_class_bytes, read_fixture, Assembler, FIXTURES, Method,
};

fn world(extra: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    // The corelib `Object`, not the test stub: the natives need the real hierarchy roots.
    loader.insert("java/lang/Object", object_class_bytes());
    for (name, bytes) in jdk_stub_classes() {
        loader.insert(name, bytes);
    }
    for (name, bytes) in exception_stub_classes() {
        loader.insert(name, bytes);
    }
    loader.insert("throwy/NativeHost", native_host_bytes());
    for (name, file) in FIXTURES {
        loader.insert(name, read_fixture(file));
    }
    // Corelib last, so its classes replace the test stubs.
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    let mut m = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut m);
    m.add_host_classes(extra);
    m
}

fn row(m: &mut Machine, method: &str) -> i32 {
    let out = m
        .invoke_static("throwy/Main", method, "()I", &[])
        .unwrap_or_else(|e| panic!("{method}: {e}"));
    match out {
        Some(Value::Int(i)) => i,
        other => panic!("{method}: expected an int, got {other:?}"),
    }
}

fn ovr_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("throwy/Ovr");
    let obj_idx = a.class("java/lang/Object");
    let super_init = { let n = a.name_and_type("<init>", "()V"); a.methodref(obj_idx, n) };
    let n_init = a.utf8("<init>");
    let d_void = a.utf8("()V");
    let init = Method::java(
        0x0001, n_init, d_void, 1, 1,
        vec![0x2a, 0xb7, (super_init >> 8) as u8, (super_init & 0xff) as u8, 0xb1],
    );
    let s_ovr = { let u = a.utf8("ovr"); a.add_string(u) };
    let ts = vec![
        0x13, (s_ovr >> 8) as u8, (s_ovr & 0xff) as u8, // ldc "ovr"
        0xb0, // areturn
    ];
    let n_ts = a.utf8("toString");
    let d_str = a.utf8("()Ljava/lang/String;");
    let to_string = Method::java(0x0001, n_ts, d_str, 1, 1, ts);
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &[init, to_string])
}

fn rec_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("throwy/Rec");
    let obj_idx = a.class("java/lang/Object");
    let super_init = { let n = a.name_and_type("<init>", "()V"); a.methodref(obj_idx, n) };
    let n_init = a.utf8("<init>");
    let d_void = a.utf8("()V");
    let init = Method::java(
        0x0001, n_init, d_void, 1, 1,
        vec![0x2a, 0xb7, (super_init >> 8) as u8, (super_init & 0xff) as u8, 0xb1],
    );
    let self_ts = { let n = a.name_and_type("toString", "()Ljava/lang/String;"); a.methodref(this_idx, n) };
    let s_empty = { let u = a.utf8(""); a.add_string(u) };
    let ts = vec![
        0x2a, // aload_0
        0xb6, (self_ts >> 8) as u8, (self_ts & 0xff) as u8, // invokevirtual Rec.toString
        0x57, // pop
        0x13, (s_empty >> 8) as u8, (s_empty & 0xff) as u8, // ldc ""
        0xb0, // areturn
    ];
    let n_ts = a.utf8("toString");
    let d_str = a.utf8("()Ljava/lang/String;");
    let to_string = Method::java(0x0001, n_ts, d_str, 2, 1, ts);
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &[init, to_string])
}

fn my_exc_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("throwy/MyExc");
    let rte_idx = a.class("java/lang/RuntimeException");
    let super_empty = { let n = a.name_and_type("<init>", "()V"); a.methodref(rte_idx, n) };
    let n_init = a.utf8("<init>");
    let d_void = a.utf8("()V");
    let init0 = Method::java(
        0x0001, n_init, d_void, 1, 1,
        vec![0x2a, 0xb7, (super_empty >> 8) as u8, (super_empty & 0xff) as u8, 0xb1],
    );
    let super_msg = { let n = a.name_and_type("<init>", "(Ljava/lang/String;)V"); a.methodref(rte_idx, n) };
    let d_msg = a.utf8("(Ljava/lang/String;)V");
    let init1 = Method::java(
        0x0001, n_init, d_msg, 2, 2,
        vec![0x2a, 0x2b, 0xb7, (super_msg >> 8) as u8, (super_msg & 0xff) as u8, 0xb1],
    );
    a.build(this_idx, Some(rte_idx), 0x0031, &[], &[init0, init1])
}

fn native_host_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("throwy/NativeHost");
    let obj_idx = a.class("java/lang/Object");
    let ms: Vec<Method> = vec![Method::native(
        0x0001 | 0x0008 | 0x0100,
        a.utf8("boom"),
        a.utf8("()V"),
    )];
    a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms)
}

/// `throwy/Main`, one static `()I` method per case.
#[allow(clippy::vec_init_then_push)] // rows are appended in blocks below
fn main_with_tables() -> Vec<u8> {
    let mut a = Assembler::new();
    let obj_idx = a.class("java/lang/Object");
    let this_idx = a.class("throwy/Main");
    let str_idx = a.class("java/lang/String");
    let throwable_idx = a.class("java/lang/Throwable");
    let cls_idx = a.class("java/lang/Class");
    let aioobe_idx = a.class("java/lang/ArrayIndexOutOfBoundsException");
    let ae_idx = a.class("java/lang/ArithmeticException");
    let rte_idx = a.class("java/lang/RuntimeException");
    let sioobe_idx = a.class("java/lang/StringIndexOutOfBoundsException");
    let ise_idx = a.class("java/lang/IllegalStateException");
    let myexc_idx = a.class("throwy/MyExc");
    let rec_idx = a.class("throwy/Rec");
    let ovr_idx = a.class("throwy/Ovr");
    let native_host = a.class("throwy/NativeHost");

    let get_len = { let n = a.name_and_type("length", "()I"); a.methodref(str_idx, n) };
    let get_msg = { let n = a.name_and_type("getMessage", "()Ljava/lang/String;"); a.methodref(throwable_idx, n) };
    let to_string_m = { let n = a.name_and_type("toString", "()Ljava/lang/String;"); a.methodref(throwable_idx, n) };
    let get_class = { let n = a.name_and_type("getClass", "()Ljava/lang/Class;"); a.methodref(obj_idx, n) };
    let get_name = { let n = a.name_and_type("getName", "()Ljava/lang/String;"); a.methodref(cls_idx, n) };
    let value_of_obj = { let n = a.name_and_type("valueOf", "(Ljava/lang/Object;)Ljava/lang/String;"); a.methodref(str_idx, n) };
    let boom = { let n = a.name_and_type("boom", "()V"); a.methodref(native_host, n) };
    let init_ovr = { let n = a.name_and_type("<init>", "()V"); a.methodref(ovr_idx, n) };
    let init_rte = { let n = a.name_and_type("<init>", "(Ljava/lang/String;)V"); a.methodref(rte_idx, n) };
    let init_my_msg = { let n = a.name_and_type("<init>", "(Ljava/lang/String;)V"); a.methodref(myexc_idx, n) };
    let init_rec = { let n = a.name_and_type("<init>", "()V"); a.methodref(rec_idx, n) };
    let init_str_cci = { let n = a.name_and_type("<init>", "([CII)V"); a.methodref(str_idx, n) };
    let substring_ii = { let n = a.name_and_type("substring", "(II)Ljava/lang/String;"); a.methodref(str_idx, n) };
    let init_cause_m = { let n = a.name_and_type("initCause", "(Ljava/lang/Throwable;)Ljava/lang/Throwable;"); a.methodref(throwable_idx, n) };
    let get_cause_m = { let n = a.name_and_type("getCause", "()Ljava/lang/Throwable;"); a.methodref(throwable_idx, n) };

    let s_x = { let u = a.utf8("x"); a.add_string(u) };
    let s_m = { let u = a.utf8("m"); a.add_string(u) };
    let s_empty = { let u = a.utf8(""); a.add_string(u) };
    let s_ab = { let u = a.utf8("ab"); a.add_string(u) };
    let s_y = { let u = a.utf8("y"); a.add_string(u) };
    let ldc_string_class = a.class("java/lang/String");

    let v = |x: u16| vec![(x >> 8) as u8, (x & 0xff) as u8];
    // Names are added to the pool first, since nested `a.utf8` calls would borrow `a` twice.
    let d_i = a.utf8("()I");
    let n_von = a.utf8("valueOfNull");
    let n_voo = a.utf8("valueOfOverride");
    let n_lcg = a.utf8("ldcClassGetName");
    let n_ci = a.utf8("classIdentity");
    let n_agc = a.utf8("arrayGetClass");
    let n_cic = a.utf8("classIsClass");
    let n_ma = a.utf8("materializedAioobe");
    let n_mtn = a.utf8("materializedThroughNative");
    let n_ems = a.utf8("emptyMessageToString");
    let n_sm = a.utf8("subclassMessage");
    let n_sc = a.utf8("subclassCatch");
    let n_cts = a.utf8("cyclicToString");
    let n_cro = a.utf8("ctorCharRangeOverflow");
    let n_sro = a.utf8("substringRangeOverflowNoCatch");
    let n_mic = a.utf8("materializedInitCause");
    let n_mit = a.utf8("materializedInitCauseTwice");
    let mut methods: Vec<Method> = Vec::new();

    // valueOfNull()I: String.valueOf((Object) null).length() == 4.
    methods.push(Method::java(
        0x0009,
        n_von,
        d_i,
        2,
        0,
        [vec![0x01], vec![0xb8], v(value_of_obj), vec![0xb6], v(get_len), vec![0xac]].concat(),
    ));

    // valueOfOverride()I: dispatches through a user toString.
    methods.push(Method::java(
        0x0009,
        n_voo,
        d_i,
        2,
        0,
        [
            vec![0xbb], v(ovr_idx),
            vec![0x59],
            vec![0xb7], v(init_ovr),
            vec![0xb8], v(value_of_obj),
            vec![0xb6], v(get_len),
            vec![0xac],
        ]
        .concat(),
    ));

    // ldcClassGetName()I: ldc of a class constant + getName().
    // length() == 16 ("java.lang.String").
    methods.push(Method::java(
        0x0009,
        n_lcg,
        d_i,
        1,
        0,
        [
            vec![0x13], v(ldc_string_class),
            vec![0xb6], v(get_name),
            vec![0xb6], v(get_len),
            vec![0xac],
        ]
        .concat(),
    ));

    // classIdentity()I: ("x".getClass() == String.class).
    methods.push(Method::java(
        0x0009,
        n_ci,
        d_i,
        2,
        0,
        [
            vec![0x13], v(s_x),
            vec![0xb6], v(get_class),
            vec![0x13], v(ldc_string_class),
            vec![0xa6, 0x00, 0x03], // if_acmpne +3 (target: iconst_0)
            vec![0x10, 0x01, 0xac], // iconst_1; ireturn
            vec![0x03, 0xac], // iconst_0; ireturn
        ]
        .concat(),
    ));

    // arrayGetClass()I: new int[3].getClass().getName().length() == 2
    // ("[I").
    methods.push(Method::java(
        0x0009,
        n_agc,
        d_i,
        2,
        0,
        [
            vec![0x10, 0x03, 0xbc, 0x0a], // bipush 3; newarray int
            vec![0xb6], v(get_class),
            vec![0xb6], v(get_name),
            vec![0xb6], v(get_len),
            vec![0xac],
        ]
        .concat(),
    ));

    // classIsClass()I: `instanceof` and `checkcast` of a class object against `Class`.
    methods.push(Method::java(
        0x0009,
        n_cic,
        d_i,
        2,
        0,
        [
            vec![0x13], v(ldc_string_class),
            vec![0xc1], v(cls_idx), // instanceof Class
            vec![0x99, 0x00, 0x05], // ifeq +5 (target: iconst_0; ireturn)
            vec![0x10, 0x01], // iconst_1
            vec![0x13], v(ldc_string_class),
            vec![0xc0], v(cls_idx), // checkcast Class
            vec![0x57], // pop
            vec![0xac], // ireturn
            vec![0x03, 0xac], // iconst_0; ireturn
        ]
        .concat(),
    ));

    // materializedAioobe()I: a VM-raised AIOOBE carries the JDK message, length 34.
    methods.push(
        Method::java(
            0x0009,
            n_ma,
            d_i,
            3,
            2,
            [
                vec![0x10, 0x02, 0xbc, 0x0a, 0x4c, 0x2b, 0x10, 0x07, 0x2e],
                // bipush 2; newarray int; astore_1; aload_1; bipush 7;
                //   iaload (faults at pc 8)
                vec![0x57, 0x57, 0x03, 0xac], // pop; pop; iconst_0; ireturn (unreachable)
                vec![0x4c, 0x2b], // handler at 13: astore_1; aload_1
                vec![0xb6], v(get_msg),
                vec![0xb6], v(get_len),
                vec![0xac],
            ]
            .concat(),
        )
        .with_exceptions(&[(0, 9, 13, aioobe_idx)]),
    );

    // materializedThroughNative()I: a native's ArithmeticException carries "/ by zero", length 9.
    methods.push(
        Method::java(
            0x0009,
            n_mtn,
            d_i,
            2,
            2,
            [
                vec![0xb8], v(boom), // invokestatic NativeHost.boom()V
                vec![0x10, 0x01, 0xac], // iconst_1; ireturn (unreachable)
                vec![0x4c, 0x2b], // handler at 6: astore_1; aload_1
                vec![0xb6], v(get_msg),
                vec![0xb6], v(get_len),
                vec![0xac],
            ]
            .concat(),
        )
        .with_exceptions(&[(0, 3, 6, ae_idx)]),
    );

    // emptyMessageToString()I: `toString` depends on the message being set, not empty, so this is
    // "java.lang.RuntimeException: ".
    methods.push(Method::java(
        0x0009,
        n_ems,
        d_i,
        2,
        0,
        [
            vec![0xbb], v(rte_idx),
            vec![0x59],
            vec![0x13], v(s_empty),
            vec![0xb7], v(init_rte),
            vec![0xb6], v(to_string_m),
            vec![0xb6], v(get_len),
            vec![0xac],
        ]
        .concat(),
    ));

    // subclassMessage()I: a subclass message reaches the inherited `Throwable` field.
    methods.push(Method::java(
        0x0009,
        n_sm,
        d_i,
        2,
        0,
        [
            vec![0xbb], v(myexc_idx),
            vec![0x59],
            vec![0x13], v(s_m),
            vec![0xb7], v(init_my_msg),
            vec![0xb6], v(get_msg),
            vec![0xb6], v(get_len),
            vec![0xac],
        ]
        .concat(),
    ));

    // subclassCatch()I: a user subclass is caught as `RuntimeException` with its message.
    methods.push(
        Method::java(
            0x0009,
            n_sc,
            d_i,
            2,
            2,
            [
                vec![0xbb], v(myexc_idx),
                vec![0x59],
                vec![0x13], v(s_m),
                vec![0xb7], v(init_my_msg),
                vec![0xbf], // athrow (pc 10)
                vec![0x03, 0xac], // iconst_0; ireturn (unreachable)
                vec![0x4c, 0x2b], // handler at 13: astore_1; aload_1
                vec![0xb6], v(get_msg),
                vec![0xb6], v(get_len),
                vec![0xac],
            ]
            .concat(),
        )
        .with_exceptions(&[(0, 11, 13, rte_idx)]),
    );

    // cyclicToString()I: `valueOf(Rec)` must fault with StackOverflowError.
    methods.push(Method::java(
        0x0009,
        n_cts,
        d_i,
        2,
        0,
        [
            vec![0xbb], v(rec_idx),
            vec![0x59],
            vec![0xb7], v(init_rec),
            vec![0xb8], v(value_of_obj),
            vec![0x57, 0x10, 0x01, 0xac], // pop; iconst_1; ireturn (unreachable)
        ]
        .concat(),
    ));

    // ctorCharRangeOverflow()I: `new String(char[2], MAX_VALUE-1, 5)` must fault without
    // overflowing `offset + count`.
    methods.push(
        Method::java(
            0x0009,
            n_cro,
            d_i,
            4,
            2,
            [
                vec![0xbb], v(str_idx), // new String (uninitialized receiver)
                vec![0x59], // dup
                vec![0x04, 0x10, 0x1f, 0x78, 0x05, 0x64], // (1 << 31) - 2 == MAX_VALUE-1
                vec![0x4c], // astore_1 (offset)
                vec![0x10, 0x02, 0xbc, 0x05], // bipush 2; newarray char
                vec![0x4b], // astore_0 (array)
                vec![0x2a, 0x2b, 0x08], // aload_0; aload_1; iconst_5 (count)
                vec![0xb7], v(init_str_cci), // invokespecial String.<init>([CII)V
                vec![0x57, 0x03, 0xac], // pop; iconst_0; ireturn (unreachable)
                vec![0x4c, 0x2b], // handler at 25: astore_1; aload_1
                vec![0xb6], v(get_msg),
                vec![0xb6], v(get_len),
                vec![0xac],
            ]
            .concat(),
        )
        .with_exceptions(&[(0, 22, 25, sioobe_idx)]),
    );

    // substringRangeOverflow()I: `"ab".substring(MAX_VALUE-1, MAX_VALUE)`.
    methods.push(
        Method::java(
            0x0009,
            n_sro,
            d_i,
            4,
            1,
            [
                vec![0x13], v(s_ab), // ldc "ab"
                vec![0x04, 0x10, 0x1f, 0x78, 0x05, 0x64], // begin = MAX_VALUE-1
                vec![0x04, 0x10, 0x1f, 0x78, 0x05, 0x64, 0x04, 0x60], // end = MAX_VALUE
                vec![0xb6], v(substring_ii),
                vec![0x57, 0x03, 0xac], // pop; iconst_0; ireturn (unreachable)
                vec![0x4b, 0x2a], // handler at 23: astore_0; aload_0
                vec![0xb6], v(get_msg),
                vec![0xb6], v(get_len),
                vec![0xac],
            ]
            .concat(),
        )
        .with_exceptions(&[(0, 20, 23, sioobe_idx)]),
    );

    // materializedInitCause()I: a VM-raised fault has no cause yet, so `initCause` succeeds and
    // `getCause` returns it.
    methods.push(
        Method::java(
            0x0009,
            n_mic,
            d_i,
            4,
            2,
            [
                vec![0x10, 0x02, 0xbc, 0x0a, 0x4b, 0x2a, 0x10, 0x07, 0x2e],
                // bipush 2; newarray int; astore_0; aload_0; bipush 7;
                //   iaload (faults at pc 8)
                vec![0x57, 0x03, 0xac], // pop; iconst_0; ireturn (unreachable)
                vec![0x4b], // handler at 12: astore_0 (t)
                vec![0xbb], v(rte_idx), // new RuntimeException("x"), the cause
                vec![0x59],
                vec![0x13], v(s_x),
                vec![0xb7], v(init_rte),
                vec![0x4c], // astore_1
                vec![0x2a, 0x2b], // aload_0; aload_1
                vec![0xb6], v(init_cause_m),
                vec![0x57], // pop (the receiver)
                vec![0x2a], // aload_0
                vec![0xb6], v(get_cause_m),
                vec![0x2b], // aload_1
                vec![0xa6, 0x00, 0x03], // if_acmpne +3 (target: pc 41)
                vec![0x10, 0x01, 0xac], // iconst_1; ireturn
                vec![0x03, 0xac], // iconst_0; ireturn
            ]
            .concat(),
        )
        .with_exceptions(&[(0, 11, 12, throwable_idx)]),
    );

    // materializedInitCauseTwice()I: a second `initCause` throws IllegalStateException. Returns 2.
    methods.push(
        Method::java(
            0x0009,
            n_mit,
            d_i,
            4,
            2,
            [
                vec![0x10, 0x02, 0xbc, 0x0a, 0x4b, 0x2a, 0x10, 0x07, 0x2e],
                // same fault at pc 8
                vec![0x57, 0x03, 0xac], // pop; iconst_0; ireturn (unreachable)
                vec![0x4b], // handler at 12: astore_0 (t)
                vec![0xbb], v(rte_idx), // cause = new RuntimeException("y")
                vec![0x59],
                vec![0x13], v(s_y),
                vec![0xb7], v(init_rte),
                vec![0x4c], // astore_1
                vec![0x2a, 0x2b], // first initCause: succeeds
                vec![0xb6], v(init_cause_m),
                vec![0x57], // pop
                vec![0x2a], // aload_0
                vec![0xbb], v(rte_idx), // another RuntimeException("y")
                vec![0x59],
                vec![0x13], v(s_y),
                vec![0xb7], v(init_rte),
                vec![0xb6], v(init_cause_m), // faults ISE at pc 41
                vec![0x10, 0x00, 0xac], // iconst_0; ireturn (unreachable)
                vec![0x10, 0x02, 0xac], // ISE handler at 47: iconst_2; ireturn
            ]
            .concat(),
        )
        .with_exceptions(&[(0, 11, 12, throwable_idx), (30, 44, 47, ise_idx)]),
    );

    a.build(this_idx, Some(obj_idx), 0x0031, &[], &methods)
}

#[test]
fn value_of_null() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "valueOfNull"), 4);
}

#[test]
fn value_of_overrides_receiver() {
    let mut m = world(vec![
        ("throwy/Main", main_with_tables()),
        ("throwy/Ovr", ovr_bytes()),
    ]);
    assert_eq!(row(&mut m, "valueOfOverride"), 3);
}

#[test]
fn ldc_class_constant() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "ldcClassGetName"), 16);
}

#[test]
fn class_object_identity() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "classIdentity"), 1);
}

#[test]
fn array_class_object() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "arrayGetClass"), 2);
}

#[test]
fn class_object_type_checks() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "classIsClass"), 1);
}

#[test]
fn materialized_fault_carries_message() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "materializedAioobe"), 34);
}

#[test]
fn materialized_native_fault() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    m.register_native("throwy/NativeHost", "boom", "()V", |_args, _ctx| {
            Err(JavaFault::ArithmeticByZero)
        });
    assert_eq!(row(&mut m, "materializedThroughNative"), 9);
}

/// `toString` adds ": " for an empty message too: 28 characters.
#[test]
fn empty_message_to_string() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "emptyMessageToString"), 28);
}

#[test]
fn subclass_message_flows() {
    let mut m = world(vec![
        ("throwy/Main", main_with_tables()),
        ("throwy/MyExc", my_exc_bytes()),
    ]);
    assert_eq!(row(&mut m, "subclassMessage"), 1);
}

#[test]
fn subclass_caught_by_hierarchy() {
    let mut m = world(vec![
        ("throwy/Main", main_with_tables()),
        ("throwy/MyExc", my_exc_bytes()),
    ]);
    assert_eq!(row(&mut m, "subclassCatch"), 1);
}

/// A `toString` that recurses must end in StackOverflowError.
#[test]
fn cyclic_to_string_faults_soe() {
    let mut m = world(vec![
        ("throwy/Main", main_with_tables()),
        ("throwy/Rec", rec_bytes()),
    ]);
    let err = m
        .invoke_static("throwy/Main", "cyclicToString", "()I", &[])
        .expect_err("the cyclic toString must fault");
    assert!(
        matches!(err, VmError::Java(JavaFault::StackOverflowError)),
        "expected a clean StackOverflowError, got {err:?}"
    );
}

#[test]
fn ctor_char_range_overflow_faults_clean() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "ctorCharRangeOverflow"), 61);
}

#[test]
fn substring_range_overflow_faults_clean() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "substringRangeOverflowNoCatch"), 57);
}

#[test]
fn materialized_init_cause_succeeds() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "materializedInitCause"), 1);
}

#[test]
fn materialized_init_cause_twice_is_ise() {
    let mut m = world(vec![("throwy/Main", main_with_tables())]);
    assert_eq!(row(&mut m, "materializedInitCauseTwice"), 2);
}
