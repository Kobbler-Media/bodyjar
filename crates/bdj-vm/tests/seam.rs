//! `NativeCtx`, string interning and `StringBuilder` chains, from hand-built bytecode.

mod common;

use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, MapClassLoader, Value, VmError};
use common::{Assembler, Method};

/// Stored natives must stay `Send + Sync`.
#[allow(dead_code)]
fn registry_stays_send_sync() {
    fn assert<T: Send + Sync>() {}
    assert::<bdj_vm::NativeRegistry>();
    assert::<bdj_vm::NativeFn>();
}

fn seam_machine(class: &str, bytes: Vec<u8>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    for (name, core) in bdj_corelib::classes() {
        loader.insert(name, core);
    }
    loader.insert(class, bytes);
    let mut machine = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut machine);
    machine
}

fn string_of(m: &mut Machine, v: &Value) -> String {
    match v {
        Value::Ref(obj) => {
            let units = m.str_units_of(*obj).expect("string content");
            bdj_vm::objects::str_from_utf16(&units)
        }
        other => panic!("expected a string reference, got {other:?}"),
    }
}

fn int_of(v: Option<&Value>) -> i32 {
    match v {
        Some(Value::Int(i)) => *i,
        other => panic!("expected int, got {other:?}"),
    }
}

#[test]
fn seam_context_class_access() {
    let mut a = Assembler::new();
    let this_idx = a.class("seam/Native");
    let obj_idx = a.class("java/lang/Object");
    let ms: Vec<Method> = [("loadOk", "()I"), ("loadMissing", "()I")]
        .iter()
        .map(|(name, desc)| {
            let n = a.utf8(name);
            let d = a.utf8(desc);
            Method::native(0x0001 | 0x0008 | 0x0100, n, d)
        })
        .collect();
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);

    let mut machine = seam_machine("seam/Native", bytes);
    machine.register_native("seam/Native", "loadOk", "()I", |_args, ctx| {
        ctx.load_class("java/lang/Object")?;
        Ok(Some(Value::Int(1)))
    });
    machine.register_native("seam/Native", "loadMissing", "()I", |_args, ctx| {
        ctx.load_class("seam/Nope")?;
        Ok(Some(Value::Int(1)))
    });

    let out = machine
        .invoke_static("seam/Native", "loadOk", "()I", &[])
        .expect("loadOk");
    assert_eq!(int_of(out.as_ref()), 1);
    let err = machine
        .invoke_static("seam/Native", "loadMissing", "()I", &[])
        .expect_err("missing class must fault");
    assert!(
        matches!(
            &err,
            VmError::Java(JavaFault::NoClassDefFoundError { name }) if name == "seam/Nope"
        ),
        "{err:?}"
    );
}

#[test]
fn seam_misuse_faults_cleanly() {
    let mut a = Assembler::new();
    let this_idx = a.class("seam/Bad");
    let obj_idx = a.class("java/lang/Object");
    let n = a.utf8("sum");
    let d = a.utf8("(II)I");
    let ms = vec![Method::native(0x0001 | 0x0008 | 0x0100, n, d)];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);

    let mut machine = seam_machine("seam/Bad", bytes);
    machine.register_native("seam/Bad", "sum", "(II)I", |args, _ctx| {
        let int_arg = |i: usize| -> Result<i32, JavaFault> {
            match args.get(i) {
                Some(Value::Int(v)) => Ok(*v),
                _ => Err(JavaFault::IncompatibleClassChangeError {
                    what: "seam probe: expected int".into(),
                }),
            }
        };
        Ok(Some(Value::Int(int_arg(0)? + int_arg(1)?)))
    });

    // `invoke_static` does not type check host arguments, so the native gets the null.
    let err = machine
        .invoke_static("seam/Bad", "sum", "(II)I", &[Value::Ref(JRef::NULL), Value::Int(1)])
        .expect_err("wrong kind must fault");
    assert!(
        matches!(err, VmError::Java(JavaFault::IncompatibleClassChangeError { .. })),
        "{err:?}"
    );
    let out = machine
        .invoke_static("seam/Bad", "sum", "(II)I", &[Value::Int(2), Value::Int(3)])
        .expect("sum");
    assert_eq!(int_of(out.as_ref()), 5);
}

/// Two `ldc`s of one constant give the same object, `new String("ab")` does not.
#[test]
fn interning_identity_and_instanceof() {
    let mut a = Assembler::new();
    let this_idx = a.class("seam/Str");
    let obj_idx = a.class("java/lang/Object");
    let str_idx = a.class("java/lang/String");
    let s_ab = a.utf8("ab");
    let ldc_ab = a.add_string(s_ab);

    let identity: Vec<u8> = [
        0x12, ldc_ab as u8, // ldc "ab"
        0x4c, // astore_1
        0x12, ldc_ab as u8, // ldc "ab"
        0x4d, // astore_2
        0x2b, // aload_1
        0x2c, // aload_2
        0xa6, 0x00, 0x05, // if_acmpne +5, to iconst_0
        0x04, // iconst_1
        0xac, // ireturn
        0x03, // iconst_0
        0xac, // ireturn
    ]
    .to_vec();

    let n_init_str = a.name_and_type("<init>", "(Ljava/lang/String;)V");
    let mr_init_str = a.methodref(str_idx, n_init_str);
    let new_identity: Vec<u8> = [
        0xbb,
        (str_idx >> 8) as u8,
        (str_idx & 0xff) as u8, // new java/lang/String
        0x59, // dup
        0x12, ldc_ab as u8, // ldc "ab"
        0xb7,
        (mr_init_str >> 8) as u8,
        (mr_init_str & 0xff) as u8, // invokespecial <init>(Ljava/lang/String;)V
        0x12, ldc_ab as u8, // ldc "ab"
        0xa6, 0x00, 0x05, // if_acmpne +5, to iconst_1
        0x03, // iconst_0
        0xac, // ireturn
        0x04, // iconst_1
        0xac, // ireturn
    ]
    .to_vec();

    let instanceof_str: Vec<u8> = [
        0x12, ldc_ab as u8, // ldc "ab"
        0xc1,
        (str_idx >> 8) as u8,
        (str_idx & 0xff) as u8, // instanceof java/lang/String
        0x99, 0x00, 0x05, // ifeq +5, to iconst_0
        0x04, // iconst_1
        0xac, // ireturn
        0x03, // iconst_0
        0xac, // ireturn
    ]
    .to_vec();
    let instanceof_obj: Vec<u8> = [
        0x12, ldc_ab as u8, // ldc "ab"
        0xc1,
        (obj_idx >> 8) as u8,
        (obj_idx & 0xff) as u8, // instanceof java/lang/Object
        0x99, 0x00, 0x05, // ifeq +5, to iconst_0
        0x04, // iconst_1
        0xac, // ireturn
        0x03, // iconst_0
        0xac, // ireturn
    ]
    .to_vec();

    let ms: Vec<Method> = [
        ("ldcIdentity", identity),
        ("newStringIdentity", new_identity),
        ("instanceofString", instanceof_str),
        ("instanceofObject", instanceof_obj),
    ]
    .iter()
    .map(|(name, code)| {
        let n = a.utf8(name);
        let d = a.utf8("()Z");
        Method::java(0x0009, n, d, 3, 3, code.clone())
    })
    .collect();
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);

    let mut machine = seam_machine("seam/Str", bytes);
    let call = |m: &mut Machine, name: &str| {
        int_of(
            m.invoke_static("seam/Str", name, "()Z", &[])
                .unwrap_or_else(|e| panic!("{name}: {e}"))
                .as_ref(),
        )
    };
    assert_eq!(call(&mut machine, "ldcIdentity"), 1, "ldc must intern");
    // Here 1 means the two strings differ.
    assert_eq!(
        call(&mut machine, "newStringIdentity"),
        1,
        "new String must not be the interned object"
    );
    assert_eq!(call(&mut machine, "instanceofString"), 1);
    assert_eq!(call(&mut machine, "instanceofObject"), 1);
}

/// The intern table must key on UTF-16 units: a lossy decode would merge lone surrogates with
/// each other and with U+FFFD. Each row uses a fresh machine so order cannot matter.
#[test]
fn intern_unpaired_surrogates_are_distinct() {
    // Pushes `new String(new char[] { unit }).intern()`.
    fn interned_lone_char(str_idx: u16, m_init: u16, m_intern: u16, unit: i16) -> Vec<u8> {
        let mut code = vec![0xbb, (str_idx >> 8) as u8, (str_idx & 0xff) as u8];
        code.push(0x59); // dup
        code.push(0x04); // iconst_1
        code.push(0xbc); // newarray
        code.push(0x05); //   atype char
        code.push(0x59); // dup
        code.push(0x03); // iconst_0
        code.extend(common::s2(0x11, unit)); // sipush unit
        code.push(0x55); // castore
        code.extend(common::u2(0xb7, m_init)); // invokespecial <init>([C)V
        code.extend(common::u2(0xb6, m_intern)); // invokevirtual intern()
        code
    }

    let build_row = |name: &str, body: Vec<u8>| -> (Vec<u8>, (u16, u16, u16, u16)) {
        let mut a = Assembler::new();
        let this_idx = a.class("seam/Surrogates");
        let obj_idx = a.class("java/lang/Object");
        let str_idx = a.class("java/lang/String");
        let n_init = a.name_and_type("<init>", "([C)V");
        let m_init = a.methodref(str_idx, n_init);
        let n_intern = a.name_and_type("intern", "()Ljava/lang/String;");
        let m_intern = a.methodref(str_idx, n_intern);
        let s_fffd = a.utf8("\u{FFFD}");
        let ldc_fffd = a.add_string(s_fffd);

        let mut code = body;
        // if_acmpne +5: equal gives 1, unequal gives 0.
        code.extend(common::u2(0xa6, 5));
        code.push(0x04); // iconst_1
        code.push(0xac); // ireturn
        code.push(0x03); // iconst_0
        code.push(0xac); // ireturn

        let m = Method::java(0x0009, a.utf8(name), a.utf8("()Z"), 8, 3, code);
        let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &[m]);
        (bytes, (str_idx, m_init, m_intern, ldc_fffd))
    };

    let hi: i16 = 0xD800_u16 as i16;
    let lo: i16 = 0xDC00_u16 as i16;
    let fffd: i16 = 0xFFFD_u16 as i16;

    let rows: [(&str, i32); 5] = [
        ("surrogateSplit", 0),
        ("surrogateVsFffdHigh", 0),
        ("surrogateVsFffdLow", 0),
        ("surrogateSameUnit", 1),
        ("fffdContentVsLdc", 1),
    ];

    for (name, want) in rows {
        // The pool indices depend only on construction order, so build once with an empty body to
        // get
        // them.
        let (str_idx, m_init, m_intern, ldc_fffd) = {
            let (_, idx) = build_row(name, Vec::new());
            idx
        };
        let code = match name {
            "surrogateSplit" => {
                let mut code = interned_lone_char(str_idx, m_init, m_intern, hi);
                code.push(0x4c); // astore_1
                code.extend(interned_lone_char(str_idx, m_init, m_intern, lo));
                code.push(0x4d); // astore_2
                code.push(0x2b); // aload_1
                code.push(0x2c); // aload_2
                code
            }
            "surrogateVsFffdHigh" | "surrogateVsFffdLow" => {
                let unit = if name == "surrogateVsFffdHigh" { hi } else { lo };
                let mut code = interned_lone_char(str_idx, m_init, m_intern, unit);
                code.push(0x12);
                code.push((ldc_fffd & 0xff) as u8); // ldc "\uFFFD" (u1 operand)
                code
            }
            "surrogateSameUnit" => {
                let mut code = interned_lone_char(str_idx, m_init, m_intern, hi);
                code.push(0x4c); // astore_1
                code.extend(interned_lone_char(str_idx, m_init, m_intern, hi));
                code.push(0x4d); // astore_2
                code.push(0x2b); // aload_1
                code.push(0x2c); // aload_2
                code
            }
            _ => {
                let mut code = interned_lone_char(str_idx, m_init, m_intern, fffd);
                code.push(0x12);
                code.push((ldc_fffd & 0xff) as u8); // ldc "\uFFFD" (u1 operand)
                code
            }
        };
        let (bytes, _) = build_row(name, code);
        let mut machine = seam_machine("seam/Surrogates", bytes);
        let out = machine
            .invoke_static("seam/Surrogates", name, "()Z", &[])
            .expect(name);
        assert!(
            matches!(out, Some(Value::Int(i)) if i == want),
            "{name}: VM answered {out:?}, the JDK 27 probe row says {want}"
        );
    }
}

/// `new StringBuilder("seed").append(7)` gives "seed7". Bytecode can also write an impossible
/// `count`, since private access is not enforced, and `toString` must fault.
#[test]
fn stringbuilder_chain_and_hostile_state() {
    let mut a = Assembler::new();
    let this_idx = a.class("seam/Sb");
    let obj_idx = a.class("java/lang/Object");
    let sb_idx = a.class("java/lang/StringBuilder");
    let s_seed = a.utf8("seed");
    let ldc_seed = a.add_string(s_seed);

    let n_init_sb = a.name_and_type("<init>", "(Ljava/lang/String;)V");
    let mr_init_sb = a.methodref(sb_idx, n_init_sb);
    let n_append = a.name_and_type("append", "(I)Ljava/lang/StringBuilder;");
    let mr_append = a.methodref(sb_idx, n_append);
    let n_tostring = a.name_and_type("toString", "()Ljava/lang/String;");
    let mr_tostring = a.methodref(sb_idx, n_tostring);
    let n_count = a.name_and_type("count", "I");
    let fr_count = a.fieldref(sb_idx, n_count);

    let chain: Vec<u8> = [
        0xbb,
        (sb_idx >> 8) as u8,
        (sb_idx & 0xff) as u8, // new StringBuilder
        0x59, // dup
        0x12, ldc_seed as u8, // ldc "seed"
        0xb7,
        (mr_init_sb >> 8) as u8,
        (mr_init_sb & 0xff) as u8, // <init>(Ljava/lang/String;)V
        0x10, 0x07, // bipush 7
        0xb6,
        (mr_append >> 8) as u8,
        (mr_append & 0xff) as u8, // append(I)
        0xb6,
        (mr_tostring >> 8) as u8,
        (mr_tostring & 0xff) as u8, // toString()
        0xb0, // areturn
    ]
    .to_vec();

    let n_init0 = a.name_and_type("<init>", "()V");
    let mr_init0 = a.methodref(sb_idx, n_init0);
    let hostile: Vec<u8> = [
        0xbb,
        (sb_idx >> 8) as u8,
        (sb_idx & 0xff) as u8, // new StringBuilder
        0x59, // dup
        0xb7,
        (mr_init0 >> 8) as u8,
        (mr_init0 & 0xff) as u8, // <init>()V
        0x59, // dup (putfield consumes the receiver, so keep a copy)
        0x10, 0x63, // bipush 99
        0xb5,
        (fr_count >> 8) as u8,
        (fr_count & 0xff) as u8, // putfield count
        0xb6,
        (mr_tostring >> 8) as u8,
        (mr_tostring & 0xff) as u8, // toString()
        0xb0, // areturn
    ]
    .to_vec();

    let ms: Vec<Method> = vec![
        Method::java(
            0x0009,
            a.utf8("chain"),
            a.utf8("()Ljava/lang/String;"),
            3,
            1,
            chain,
        ),
        Method::java(
            0x0009,
            a.utf8("hostile"),
            a.utf8("()Ljava/lang/String;"),
            3,
            1,
            hostile,
        ),
    ];
    let bytes = a.build(this_idx, Some(obj_idx), 0x0031, &[], &ms);

    let mut machine = seam_machine("seam/Sb", bytes);
    let out = machine
        .invoke_static("seam/Sb", "chain", "()Ljava/lang/String;", &[])
        .expect("chain");
    assert_eq!(string_of(&mut machine, out.as_ref().expect("value")), "seed7");

    let err = machine
        .invoke_static("seam/Sb", "hostile", "()Ljava/lang/String;", &[])
        .expect_err("hostile count must fault");
    assert!(
        matches!(err, VmError::Java(JavaFault::IncompatibleClassChangeError { .. })),
        "{err:?}"
    );
}