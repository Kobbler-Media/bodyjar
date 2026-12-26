//! The core library against answers recorded from JDK 27, some of them read from
//! `probe-results.txt` in `bdj-vm`'s fixtures.

use bdj_vm::MapClassLoader;

#[test]
fn float_format_corpus_f32() {
    use bdj_corelib::floatfmt::float_to_string;
    let cases: &[(f32, &str)] = &[
        (1.0, "1.0"),
        (0.1, "0.1"),
        (1.0 / 3.0, "0.33333334"),
        (0.0, "0.0"),
        (-0.0, "-0.0"),
        (f32::NAN, "NaN"),
        (f32::INFINITY, "Infinity"),
        (f32::NEG_INFINITY, "-Infinity"),
        (f32::from_bits(1), "1.4E-45"),
        (f32::from_bits(0x7f7fffff), "3.4028235E38"),
        (f32::from_bits(0x80000001), "-1.4E-45"),
        (0.001, "0.001"),
        (0.0001, "1.0E-4"),
        (1.0e7, "1.0E7"),
        (12345678.0, "1.2345678E7"),
        (123456.0, "123456.0"),
        (123456.0 * 10.0, "1234560.0"),
        (100.0, "100.0"),
        (1.0e-10, "1.0E-10"),
        (12345.0e16, "1.2345E20"),
        (-0.5, "-0.5"),
    ];
    for (input, want) in cases {
        assert_eq!(&float_to_string(*input), want, "Float.toString({input})");
    }
}

#[test]
fn float_format_corpus_f64() {
    use bdj_corelib::floatfmt::double_to_string;
    let cases: &[(f64, &str)] = &[
        (1.0, "1.0"),
        (0.1, "0.1"),
        (1.0 / 3.0, "0.3333333333333333"),
        (0.0, "0.0"),
        (-0.0, "-0.0"),
        (f64::NAN, "NaN"),
        (f64::INFINITY, "Infinity"),
        (f64::from_bits(1), "4.9E-324"),
        (f64::MAX, "1.7976931348623157E308"),
        (0.001, "0.001"),
        (0.0001, "1.0E-4"),
        (1.0e7, "1.0E7"),
        (123456789012345.0, "1.23456789012345E14"),
        (100.0, "100.0"),
        (1.0e-10, "1.0E-10"),
        (12345.0e16, "1.2345E20"),
        (-0.5, "-0.5"),
    ];
    for (input, want) in cases {
        assert_eq!(&double_to_string(*input), want, "Double.toString({input})");
    }
}

#[test]
fn classes_parse_and_only_bodiless_methods_lack_code() {
    for (name, bytes) in bdj_corelib::classes() {
        let cf = bdj_classfile::parse(&bytes)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(cf.major_version(), 52, "{name}: major version");
        let pool = cf.constant_pool();
        for m in cf.methods() {
            let flags = m.access_flags();
            let bodiless = flags & (bdj_classfile::AccessFlags::NATIVE
                | bdj_classfile::AccessFlags::ABSTRACT) != 0;
            let has_code = m
                .attributes()
                .iter()
                .any(|a| pool.utf8(a.name_index()) == Some("Code"));
            let mname = pool.utf8(m.name_index()).unwrap_or("?");
            assert_eq!(has_code, !bodiless, "{name}.{mname}");
        }
    }
    let names: Vec<&str> = bdj_corelib::classes().into_iter().map(|(n, _)| n).collect();
    assert!(names.contains(&"java/lang/String"));
    assert!(names.contains(&"java/lang/StringBuilder"));
    assert!(names.contains(&"java/lang/StringBuffer"));
}

#[test]
fn wrap_prefers_corelib_then_host() {
    let mut host = MapClassLoader::new();
    host.insert("app/Main", vec![0xCA, 0xFE, 0xBA, 0xBE]);
    host.insert("java/lang/String", vec![0xCA, 0xFE, 0xBA, 0xBE]);
    let loader = bdj_corelib::wrap(Box::new(host));
    let core_string = bdj_corelib::classes()
        .into_iter()
        .find(|(n, _)| *n == "java/lang/String")
        .map(|(_, b)| b)
        .unwrap();
    assert_eq!(loader.find_class("java/lang/String").unwrap(), core_string);
    assert_eq!(loader.find_class("app/Main").unwrap(), vec![0xCA, 0xFE, 0xBA, 0xBE]);
    assert!(loader.find_class("no/Such").is_none());
}

#[test]
fn new_machine_installs() {
    let machine = bdj_corelib::new_machine(Box::new(MapClassLoader::new()));
    assert!(machine.native_count() > 30, "registry too small");
}
#[test]
fn case_tables_match_jdk27_probe_corpus() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../bdj-vm/tests/fixtures/jdk/probe-results.txt"
    );
    let text = std::fs::read_to_string(path)
        .expect("jdk/probe-results.txt (run fixtures/jdk/gen.sh)");
    let table_rows = [
        ("case#upperasciiUpper", true),
        ("case#lowerasciiUpper", false),
        ("case#upperasciiLower", true),
        ("case#lowerasciiLower", false),
        ("case#upperlatin1", true),
        ("case#lowerlatin1", false),
        ("case#upperlatinExtA", true),
        ("case#lowerlatinExtA", false),
        ("case#uppergreek", true),
        ("case#lowergreek", false),
        ("case#uppercyrillicA", true),
        ("case#lowercyrillicA", false),
        ("case#uppercyrillicB", true),
        ("case#lowercyrillicB", false),
        ("case#uppercyrillicC", true),
        ("case#lowercyrillicC", false),
        ("case#uppercyrillicD", true),
        ("case#lowercyrillicD", false),
        ("case#upperSpecials", true),
        ("case#lowerSpecials", false),
    ];
    let mut pairs = 0usize;
    for line in text.lines() {
        for &(label, upper) in &table_rows {
            let prefix = format!("jdk/{label} = ");
            if let Some(rest) = line.strip_prefix(&prefix) {
                for pair in rest.split(' ') {
                    let (sin, sout) = pair.split_once(':').expect("IN:OUT pair");
                    let (c, out) = (
                        u32::from_str_radix(sin, 16).unwrap() as u16,
                        u32::from_str_radix(sout, 16).unwrap() as u16,
                    );
                    let got = if upper {
                        bdj_corelib::case::simple_upper(c)
                    } else {
                        bdj_corelib::case::simple_lower(c)
                    };
                    assert_eq!(got, out, "row {label}: {:04X}", c);
                    pairs += 1;
                }
            }
        }
    }
    assert!(pairs > 800, "corpus too small — probe file stale? ({pairs} pairs)");
    assert_eq!(bdj_corelib::case::simple_upper(0x0531), 0x0531); // Armenian
    assert_eq!(bdj_corelib::case::simple_lower(0x1D49), 0x1D49); // modifier letter
    assert_eq!(bdj_corelib::case::simple_upper(0x4E00), 0x4E00); // CJK
    assert_eq!(bdj_corelib::case::simple_upper(0x00DF), 0x00DF); // ß stays
    assert_eq!(bdj_corelib::case::simple_lower(0x0130), 0x0069); // İ to i
}

#[test]
fn throwable_hierarchy_matches_jdk27_probe() {
    use bdj_classfile::AccessFlags;
    let classes: std::collections::BTreeMap<String, bdj_classfile::ClassFile> = bdj_corelib::classes()
        .into_iter()
        .filter(|(n, _)| n.starts_with("java/lang/") || n.starts_with("java/io/"))
        .map(|(n, b)| (n.to_string(), bdj_classfile::parse(&b).unwrap()))
        .collect();

    let expected_super: &[(&str, &str)] = &[
        ("java.lang.Throwable", "java.lang.Object"),
        ("java.lang.Error", "java.lang.Throwable"),
        ("java.lang.VirtualMachineError", "java.lang.Error"),
        ("java.lang.StackOverflowError", "java.lang.VirtualMachineError"),
        ("java.lang.OutOfMemoryError", "java.lang.VirtualMachineError"),
        ("java.lang.LinkageError", "java.lang.Error"),
        ("java.lang.ClassFormatError", "java.lang.LinkageError"),
        ("java.lang.Exception", "java.lang.Throwable"),
        ("java.lang.RuntimeException", "java.lang.Exception"),
        (
            "java.lang.IndexOutOfBoundsException",
            "java.lang.RuntimeException",
        ),
        (
            "java.lang.StringIndexOutOfBoundsException",
            "java.lang.IndexOutOfBoundsException",
        ),
        (
            "java.lang.ArrayIndexOutOfBoundsException",
            "java.lang.IndexOutOfBoundsException",
        ),
        (
            "java.lang.NegativeArraySizeException",
            "java.lang.RuntimeException",
        ),
        ("java.lang.ArithmeticException", "java.lang.RuntimeException"),
        ("java.lang.NullPointerException", "java.lang.RuntimeException"),
        ("java.lang.ClassCastException", "java.lang.RuntimeException"),
        (
            "java.lang.IllegalArgumentException",
            "java.lang.RuntimeException",
        ),
        (
            "java.lang.NumberFormatException",
            "java.lang.IllegalArgumentException",
        ),
        (
            "java.lang.IllegalStateException",
            "java.lang.RuntimeException",
        ),
        (
            "java.lang.UnsupportedOperationException",
            "java.lang.RuntimeException",
        ),
        ("java.lang.ArrayStoreException", "java.lang.RuntimeException"),
        ("java.io.IOException", "java.lang.Exception"),
    ];
    let dotted = |internal: &str| internal.replace('/', ".");
    for (sub, sup) in expected_super {
        let internal = sub.replace('.', "/");
        let cf = classes
            .get(&internal)
            .unwrap_or_else(|| panic!("{sub} is not emitted"));
        assert_eq!(
            cf.super_class_name().map(dotted).as_deref(),
            Some(*sup),
            "{sub}'s superclass"
        );
    }

    let throwable = classes.get("java/lang/Throwable").unwrap();
    assert!(
        throwable
            .interface_names()
            .iter()
            .any(|i| i.as_deref() == Some("java/io/Serializable")),
        "Throwable must declare Serializable"
    );
    assert!(throwable.field("message").is_some(), "Throwable.message");
    assert!(throwable.field("cause").is_some(), "Throwable.cause");
    assert!(
        classes
            .get("java/lang/VirtualMachineError")
            .unwrap()
            .access_flags()
            .contains(AccessFlags::ABSTRACT),
        "VirtualMachineError must be abstract"
    );
    assert!(
        !classes
            .get("java/lang/IndexOutOfBoundsException")
            .unwrap()
            .access_flags()
            .contains(AccessFlags::ABSTRACT),
        "IndexOutOfBoundsException must be concrete"
    );
    let branch = ["java/lang/Throwable", "java/lang/Exception", "java/lang/RuntimeException"];
    for name in branch {
        let cf = classes.get(name).unwrap();
        for d in ["()V", "(Ljava/lang/String;)V", "(Ljava/lang/Throwable;)V", "(Ljava/lang/String;Ljava/lang/Throwable;)V"] {
            assert!(cf.method("<init>", d).is_some(), "{name}<init>{d}");
        }
    }
    for name in [
        "java/lang/ArithmeticException",
        "java/lang/ArrayIndexOutOfBoundsException",
    ] {
        let cf = classes.get(name).unwrap();
        assert!(cf.method("<init>", "()V").is_some(), "{name}<init>()V");
        assert!(
            cf.method("<init>", "(Ljava/lang/String;)V").is_some(),
            "{name}<init>(String)V"
        );
    }
}

use bdj_vm::mem::JRef;
use bdj_vm::{Machine, Value, VmError};

fn probe_machine() -> Machine {
    let mut loader = MapClassLoader::new();
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    let mut m = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut m);
    m
}

fn i32_of(m: &mut Machine, class: &str, method: &str, desc: &str, args: &[Value]) -> i32 {
    match m.invoke_static(class, method, desc, args) {
        Ok(Some(Value::Int(i))) => i,
        Ok(other) => panic!("{class}.{method}: expected int-shaped, got {other:?}"),
        Err(e) => panic!("{class}.{method}: {e}"),
    }
}

fn i64_of(m: &mut Machine, class: &str, method: &str, desc: &str, args: &[Value]) -> i64 {
    match m.invoke_static(class, method, desc, args) {
        Ok(Some(Value::Long(l))) => l,
        Ok(other) => panic!("{class}.{method}: expected long, got {other:?}"),
        Err(e) => panic!("{class}.{method}: {e}"),
    }
}

fn f32_of(m: &mut Machine, class: &str, method: &str, desc: &str, args: &[Value]) -> f32 {
    match m.invoke_static(class, method, desc, args) {
        Ok(Some(Value::Float(f))) => f,
        Ok(other) => panic!("{class}.{method}: expected float, got {other:?}"),
        Err(e) => panic!("{class}.{method}: {e}"),
    }
}

fn f64_of(m: &mut Machine, class: &str, method: &str, desc: &str, args: &[Value]) -> f64 {
    match m.invoke_static(class, method, desc, args) {
        Ok(Some(Value::Double(d))) => d,
        Ok(other) => panic!("{class}.{method}: expected double, got {other:?}"),
        Err(e) => panic!("{class}.{method}: {e}"),
    }
}

fn str_of(m: &mut Machine, class: &str, method: &str, desc: &str, args: &[Value]) -> String {
    match m.invoke_static(class, method, desc, args) {
        Ok(Some(Value::Ref(obj))) => {
            let units = m.str_units_of(obj).expect("string content");
            bdj_vm::objects::str_from_utf16(&units)
        }
        Ok(other) => panic!("{class}.{method}: expected String, got {other:?}"),
        Err(e) => panic!("{class}.{method}: {e}"),
    }
}

/// `SimpleName: message`, as the recorded answers spell it.
fn fault_of(m: &mut Machine, class: &str, method: &str, desc: &str, args: &[Value]) -> String {
    match m.invoke_static(class, method, desc, args) {
        Err(VmError::Java(f)) => {
            let cls = f
                .java_class()
                .map(|c| c.rsplit('/').next().unwrap_or(c))
                .unwrap_or("?");
            let msg = f.java_message().unwrap_or_else(|| "null".to_string());
            format!("{cls}: {msg}")
        }
        Ok(v) => panic!("{class}.{method}: expected a fault, got {v:?}"),
        Err(e) => panic!("{class}.{method}: unexpected error shape {e:?}"),
    }
}

fn jstr(m: &mut Machine, s: &str) -> Value {
    Value::Ref(m.new_string_obj(s).expect("string alloc"))
}

/// NaN bits are canonicalized: Java leaves the pattern open and CPUs differ.
fn db(d: f64) -> i64 {
    if d.is_nan() { f64::NAN.to_bits() as i64 } else { d.to_bits() as i64 }
}
fn fbits(f: f32) -> i32 {
    f.to_bits() as i32
}

fn set_prim(m: &mut Machine, obj: JRef, i: i32, v: &Value) {
    let raw = match v {
        Value::Int(i) => i64::from(*i),
        Value::Long(l) => *l,
        Value::Float(f) => f.to_bits() as i64,
        Value::Double(d) => *d as i64,
        other => panic!("set_prim: {other:?}"),
    };
    m.set_prim_word(obj, i, raw).expect("in-bounds store");
}

fn boxed_same(m: &mut Machine, class: &str, desc: &str, a: Value, b: Value) -> bool {
    let ra = m.invoke_static(class, "valueOf", desc, &[a]).expect("valueOf #1");
    let rb = m.invoke_static(class, "valueOf", desc, &[b]).expect("valueOf #2");
    match (ra, rb) {
        (Some(Value::Ref(oa)), Some(Value::Ref(ob))) => oa == ob,
        _ => false,
    }
}

#[test]
#[allow(non_snake_case)]
fn wrap_parse_corpus_matches_jdk27() {
    let mut m = probe_machine();
    let (I, L, B, S, D, F) = (
        "java/lang/Integer",
        "java/lang/Long",
        "java/lang/Byte",
        "java/lang/Short",
        "java/lang/Double",
        "java/lang/Float",
    );
    let s1 = "(Ljava/lang/String;)";
    let sr = "(Ljava/lang/String;I)";
    let js1 = jstr(&mut m, "+123");
    assert_eq!(i32_of(&mut m, I, "parseInt", &format!("{s1}I"), &[js1]), 123);
    let js2 = jstr(&mut m, "-123");
    assert_eq!(i32_of(&mut m, I, "parseInt", &format!("{s1}I"), &[js2]), -123);
    let js3 = jstr(&mut m, "007");
    assert_eq!(i32_of(&mut m, I, "parseInt", &format!("{s1}I"), &[js3]), 7);
    let js4 = jstr(&mut m, "2147483647");
    assert_eq!(i32_of(&mut m, I, "parseInt", &format!("{s1}I"), &[js4]), i32::MAX);
    let js5 = jstr(&mut m, "-2147483648");
    assert_eq!(i32_of(&mut m, I, "parseInt", &format!("{s1}I"), &[js5]), i32::MIN);
    let js6 = jstr(&mut m, "-ff");
    assert_eq!(i32_of(&mut m, I, "parseInt", &format!("{sr}I"), &[js6, Value::Int(16)]), -255);
    let js7 = jstr(&mut m, "ff");
    assert_eq!(i32_of(&mut m, I, "parseInt", &format!("{sr}I"), &[js7, Value::Int(16)]), 255);
    let js8 = jstr(&mut m, "zz");
    assert_eq!(i32_of(&mut m, I, "parseInt", &format!("{sr}I"), &[js8, Value::Int(36)]), 1295);
    let js9 = jstr(&mut m, "-101");
    assert_eq!(i32_of(&mut m, I, "parseInt", &format!("{sr}I"), &[js9, Value::Int(2)]), -5);
    let js10 = jstr(&mut m, "9223372036854775807");
    assert_eq!(i64_of(&mut m, L, "parseLong", &format!("{s1}J"), &[js10]), i64::MAX);
    let js11 = jstr(&mut m, "-9223372036854775808");
    assert_eq!(i64_of(&mut m, L, "parseLong", &format!("{s1}J"), &[js11]), i64::MIN);
    let js12 = jstr(&mut m, "127");
    assert_eq!(i32_of(&mut m, B, "parseByte", &format!("{s1}B"), &[js12]), 127);
    let js13 = jstr(&mut m, "-128");
    assert_eq!(i32_of(&mut m, B, "parseByte", &format!("{s1}B"), &[js13]), -128);
    let js14 = jstr(&mut m, "32767");
    assert_eq!(i32_of(&mut m, S, "parseShort", &format!("{s1}S"), &[js14]), 32767);
    let js15 = jstr(&mut m, "-32768");
    assert_eq!(i32_of(&mut m, S, "parseShort", &format!("{s1}S"), &[js15]), -32768);
    let js16 = jstr(&mut m, "2.5");
    assert_eq!(db(f64_of(&mut m, D, "parseDouble", &format!("{s1}D"), &[js16])), db(2.5));
    let js17 = jstr(&mut m, "-0.25");
    assert_eq!(db(f64_of(&mut m, D, "parseDouble", &format!("{s1}D"), &[js17])), db(-0.25));
    let js18 = jstr(&mut m, "1e3");
    assert_eq!(db(f64_of(&mut m, D, "parseDouble", &format!("{s1}D"), &[js18])), db(1000.0));
    let js19 = jstr(&mut m, "Infinity");
    assert!(f64_of(&mut m, D, "parseDouble", &format!("{s1}D"), &[js19]).is_infinite());
    let js20 = jstr(&mut m, "-Infinity");
    assert_eq!(db(f64_of(&mut m, D, "parseDouble", &format!("{s1}D"), &[js20])), db(f64::NEG_INFINITY));
    let js21 = jstr(&mut m, "1.5");
    assert_eq!(fbits(f32_of(&mut m, F, "parseFloat", &format!("{s1}F"), &[js21])), fbits(1.5f32));
    let nfe = |m: &mut Machine, cls: &str, name: &str, desc: &str, arg: Value| {
        fault_of(m, cls, name, desc, &[arg])
    };
    let js22 = jstr(&mut m, "");
    assert_eq!(nfe(&mut m, I, "parseInt", &format!("{s1}I"), js22),
        "NumberFormatException: For input string: \"\"");
    let js23 = jstr(&mut m, "abc");
    assert_eq!(nfe(&mut m, I, "parseInt", &format!("{s1}I"), js23),
        "NumberFormatException: For input string: \"abc\"");
    let js24 = jstr(&mut m, "2147483648");
    assert_eq!(nfe(&mut m, I, "parseInt", &format!("{s1}I"), js24),
        "NumberFormatException: For input string: \"2147483648\"");
    let js25 = jstr(&mut m, "-2147483649");
    assert_eq!(nfe(&mut m, I, "parseInt", &format!("{s1}I"), js25),
        "NumberFormatException: For input string: \"-2147483649\"");
    let js26 = jstr(&mut m, "99999999999");
    assert_eq!(nfe(&mut m, I, "parseInt", &format!("{s1}I"), js26),
        "NumberFormatException: For input string: \"99999999999\"");
    let js27 = jstr(&mut m, " 42");
    assert_eq!(nfe(&mut m, I, "parseInt", &format!("{s1}I"), js27),
        "NumberFormatException: For input string: \" 42\"");
    let js28 = jstr(&mut m, "4_2");
    assert_eq!(nfe(&mut m, I, "parseInt", &format!("{s1}I"), js28),
        "NumberFormatException: For input string: \"4_2\"");
    // The JDK throws this for null, not a `NullPointerException`.
    assert_eq!(nfe(&mut m, I, "parseInt", &format!("{s1}I"), Value::Ref(JRef::NULL)),
        "NumberFormatException: Cannot parse null string");
    let js29 = jstr(&mut m, "gg");
    assert_eq!(fault_of(&mut m, I, "parseInt", &format!("{sr}I"), &[js29, Value::Int(16)]),
        "NumberFormatException: For input string: \"gg\" under radix 16");
    let js30 = jstr(&mut m, "1");
    assert_eq!(fault_of(&mut m, I, "parseInt", &format!("{sr}I"), &[js30, Value::Int(1)]),
        "NumberFormatException: radix 1 less than Character.MIN_RADIX");
    let js31 = jstr(&mut m, "1");
    assert_eq!(fault_of(&mut m, I, "parseInt", &format!("{sr}I"), &[js31, Value::Int(37)]),
        "NumberFormatException: radix 37 greater than Character.MAX_RADIX");
    let js32 = jstr(&mut m, "1");
    assert_eq!(fault_of(&mut m, I, "parseInt", &format!("{sr}I"), &[js32, Value::Int(-2)]),
        "NumberFormatException: radix -2 less than Character.MIN_RADIX");
    let js33 = jstr(&mut m, "128");
    assert_eq!(nfe(&mut m, B, "parseByte", &format!("{s1}B"), js33),
        "NumberFormatException: Value out of range. Value:\"128\" Radix:10");
    let js34 = jstr(&mut m, "32768");
    assert_eq!(nfe(&mut m, S, "parseShort", &format!("{s1}S"), js34),
        "NumberFormatException: Value out of range. Value:\"32768\" Radix:10");
    let js35 = jstr(&mut m, "");
    assert_eq!(nfe(&mut m, D, "parseDouble", &format!("{s1}D"), js35),
        "NumberFormatException: empty String");
    let js36 = jstr(&mut m, "   ");
    assert_eq!(nfe(&mut m, D, "parseDouble", &format!("{s1}D"), js36),
        "NumberFormatException: empty String");
    let js37 = jstr(&mut m, "1.2.3");
    assert_eq!(nfe(&mut m, D, "parseDouble", &format!("{s1}D"), js37),
        "NumberFormatException: multiple points");
    let js38 = jstr(&mut m, "1_000.5");
    assert_eq!(nfe(&mut m, D, "parseDouble", &format!("{s1}D"), js38),
        "NumberFormatException: For input string: \"1_000.5\"");
    let js39 = jstr(&mut m, "");
    assert_eq!(nfe(&mut m, F, "parseFloat", &format!("{s1}F"), js39),
        "NumberFormatException: empty String");
    let js40 = jstr(&mut m, "1.2.3");
    assert_eq!(nfe(&mut m, F, "parseFloat", &format!("{s1}F"), js40),
        "NumberFormatException: multiple points");
}

#[test]
#[allow(non_snake_case)]
fn wrap_surface_corpus_matches_jdk27() {
    let mut m = probe_machine();
    let (I, L, B, S, D, F, BO) = (
        "java/lang/Integer", "java/lang/Long", "java/lang/Byte", "java/lang/Short",
        "java/lang/Double", "java/lang/Float", "java/lang/Boolean",
    );
    let i_desc = "(I)Ljava/lang/Integer;";
    assert!(boxed_same(&mut m, I, i_desc, Value::Int(127), Value::Int(127)), "127 cached");
    assert!(boxed_same(&mut m, I, i_desc, Value::Int(-128), Value::Int(-128)), "-128 cached");
    assert!(!boxed_same(&mut m, I, i_desc, Value::Int(128), Value::Int(128)), "128 not cached");
    assert!(!boxed_same(&mut m, I, i_desc, Value::Int(-129), Value::Int(-129)), "-129 not cached");
    let l_desc = "(J)Ljava/lang/Long;";
    assert!(boxed_same(&mut m, L, l_desc, Value::Long(127), Value::Long(127)), "Long 127 cached");
    assert!(boxed_same(&mut m, L, l_desc, Value::Long(-128), Value::Long(-128)), "Long -128 cached");
    assert!(!boxed_same(&mut m, L, l_desc, Value::Long(128), Value::Long(128)), "Long 128 not cached");
    let c_desc = "(C)Ljava/lang/Character;";
    assert!(boxed_same(&mut m, "java/lang/Character", c_desc, Value::Int(65), Value::Int(65)), "char 65 cached");
    assert!(!boxed_same(&mut m, "java/lang/Character", c_desc, Value::Int(0x100), Value::Int(0x100)), "char 0x100 not cached");
    let b_desc = "(Z)Ljava/lang/Boolean;";
    assert!(boxed_same(&mut m, BO, b_desc, Value::Int(1), Value::Int(1)), "Boolean.TRUE singleton");
    assert!(boxed_same(&mut m, BO, b_desc, Value::Int(0), Value::Int(0)), "Boolean.FALSE singleton");
    assert!(!boxed_same(&mut m, BO, b_desc, Value::Int(1), Value::Int(0)), "TRUE != FALSE");

    assert_eq!(str_of(&mut m, I, "toString", "(I)Ljava/lang/String;", &[Value::Int(255)]), "255");
    assert_eq!(str_of(&mut m, I, "toString", "(II)Ljava/lang/String;", &[Value::Int(-255), Value::Int(16)]), "-ff");
    assert_eq!(str_of(&mut m, I, "toString", "(II)Ljava/lang/String;", &[Value::Int(-5), Value::Int(2)]), "-101");
    assert_eq!(str_of(&mut m, L, "toString", "(J)Ljava/lang/String;", &[Value::Long(i64::MIN)]), "-9223372036854775808");
    assert_eq!(str_of(&mut m, B, "toString", "(B)Ljava/lang/String;", &[Value::Int(-5)]), "-5");
    assert_eq!(str_of(&mut m, S, "toString", "(S)Ljava/lang/String;", &[Value::Int(-5)]), "-5");
    assert_eq!(str_of(&mut m, I, "toBinaryString", "(I)Ljava/lang/String;", &[Value::Int(0)]), "0");
    assert_eq!(str_of(&mut m, I, "toBinaryString", "(I)Ljava/lang/String;", &[Value::Int(5)]), "101");
    assert_eq!(str_of(&mut m, I, "toBinaryString", "(I)Ljava/lang/String;", &[Value::Int(-1)]),
        "11111111111111111111111111111111");
    assert_eq!(str_of(&mut m, I, "toOctalString", "(I)Ljava/lang/String;", &[Value::Int(8)]), "10");
    assert_eq!(str_of(&mut m, I, "toOctalString", "(I)Ljava/lang/String;", &[Value::Int(64)]), "100");
    assert_eq!(str_of(&mut m, I, "toHexString", "(I)Ljava/lang/String;", &[Value::Int(255)]), "ff");
    assert_eq!(str_of(&mut m, I, "toHexString", "(I)Ljava/lang/String;", &[Value::Int(0x1ff)]), "1ff");
    assert_eq!(str_of(&mut m, I, "toHexString", "(I)Ljava/lang/String;", &[Value::Int(0xdeadbeef_u32 as i32)]), "deadbeef");
    assert_eq!(str_of(&mut m, I, "toHexString", "(I)Ljava/lang/String;", &[Value::Int(-1)]), "ffffffff");
    assert_eq!(str_of(&mut m, D, "toString", "(D)Ljava/lang/String;", &[Value::Double(0.5)]), "0.5");
    assert_eq!(str_of(&mut m, D, "toString", "(D)Ljava/lang/String;", &[Value::Double(1.0)]), "1.0");
    assert_eq!(str_of(&mut m, D, "toString", "(D)Ljava/lang/String;", &[Value::Double(f64::NAN)]), "NaN");
    assert_eq!(str_of(&mut m, D, "toString", "(D)Ljava/lang/String;", &[Value::Double(f64::INFINITY)]), "Infinity");
    assert_eq!(str_of(&mut m, F, "toString", "(F)Ljava/lang/String;", &[Value::Float(0.5f32)]), "0.5");
    assert_eq!(str_of(&mut m, BO, "toString", "(Z)Ljava/lang/String;", &[Value::Int(1)]), "true");
    assert_eq!(str_of(&mut m, BO, "toString", "(Z)Ljava/lang/String;", &[Value::Int(0)]), "false");
    assert_eq!(str_of(&mut m, "java/lang/Character", "toString", "(C)Ljava/lang/String;", &[Value::Int('A' as i32)]), "A");

    let js41 = jstr(&mut m, "2147483647");
    assert_eq!(i32_of(&mut m, I, "parseInt", "(Ljava/lang/String;)I", &[js41]), i32::MAX);
    let js42 = jstr(&mut m, "1");
    assert_eq!(i32_of(&mut m, B, "parseByte", "(Ljava/lang/String;)B", &[js42]), 1);

    assert_eq!(i32_of(&mut m, I, "compare", "(II)I", &[Value::Int(i32::MIN), Value::Int(-1)]), -1);
    assert_eq!(i32_of(&mut m, I, "compare", "(II)I", &[Value::Int(5), Value::Int(5)]), 0);
    assert_eq!(i32_of(&mut m, L, "compare", "(JJ)I", &[Value::Long(i64::MIN), Value::Long(-1)]), -1);
    assert_eq!(i32_of(&mut m, D, "compare", "(DD)I", &[Value::Double(0.0), Value::Double(-0.0)]), 1);
    assert_eq!(i32_of(&mut m, D, "compare", "(DD)I", &[Value::Double(f64::NAN), Value::Double(f64::NAN)]), 0);
    assert_eq!(i32_of(&mut m, D, "compare", "(DD)I", &[Value::Double(f64::NAN), Value::Double(-1.0)]), 1);
    assert_eq!(i32_of(&mut m, D, "compare", "(DD)I", &[Value::Double(-1.0), Value::Double(f64::NAN)]), -1);
    assert_eq!(i32_of(&mut m, F, "compare", "(FF)I", &[Value::Float(1.5f32), Value::Float(2.5f32)]), -1);
    assert_eq!(i32_of(&mut m, "java/lang/Character", "compare", "(CC)I", &[Value::Int('a' as i32), Value::Int('B' as i32)]), 31);

    let js43 = jstr(&mut m, "TRUE");
    assert_eq!(i32_of(&mut m, BO, "parseBoolean", "(Ljava/lang/String;)Z", &[js43]), 1);
    let js44 = jstr(&mut m, "true");
    assert_eq!(i32_of(&mut m, BO, "parseBoolean", "(Ljava/lang/String;)Z", &[js44]), 1);
    let js45 = jstr(&mut m, "True");
    assert_eq!(i32_of(&mut m, BO, "parseBoolean", "(Ljava/lang/String;)Z", &[js45]), 1);
    let js46 = jstr(&mut m, "truex");
    assert_eq!(i32_of(&mut m, BO, "parseBoolean", "(Ljava/lang/String;)Z", &[js46]), 0);
    let js47 = jstr(&mut m, "");
    assert_eq!(i32_of(&mut m, BO, "parseBoolean", "(Ljava/lang/String;)Z", &[js47]), 0);
    assert_eq!(i32_of(&mut m, BO, "parseBoolean", "(Ljava/lang/String;)Z", &[Value::Ref(JRef::NULL)]), 0);
}

#[test]
#[allow(non_snake_case)]
fn char_corpus_matches_jdk27() {
    let mut m = probe_machine();
    let C = "java/lang/Character";
    let bit = |ch: char| ch as i32;
    assert_eq!(i32_of(&mut m, C, "isDigit", "(C)Z", &[Value::Int(bit('5'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isDigit", "(C)Z", &[Value::Int(bit('a'))]), 0);
    assert_eq!(i32_of(&mut m, C, "isDigit", "(C)Z", &[Value::Int(bit(' '))]), 0);
    assert_eq!(i32_of(&mut m, C, "isLetter", "(C)Z", &[Value::Int(bit('q'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isLetter", "(C)Z", &[Value::Int(bit('Z'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isLetter", "(C)Z", &[Value::Int(bit('_'))]), 0);
    assert_eq!(i32_of(&mut m, C, "isLetterOrDigit", "(C)Z", &[Value::Int(bit('-'))]), 0);
    assert_eq!(i32_of(&mut m, C, "isUpperCase", "(C)Z", &[Value::Int(bit('A'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isUpperCase", "(C)Z", &[Value::Int(bit('a'))]), 0);
    assert_eq!(i32_of(&mut m, C, "isLowerCase", "(C)Z", &[Value::Int(bit('a'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isLowerCase", "(C)Z", &[Value::Int(bit('A'))]), 0);
    assert_eq!(i32_of(&mut m, C, "isWhitespace", "(C)Z", &[Value::Int(bit(' '))]), 1);
    assert_eq!(i32_of(&mut m, C, "isWhitespace", "(C)Z", &[Value::Int(bit('\n'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isWhitespace", "(C)Z", &[Value::Int(bit('\t'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isWhitespace", "(C)Z", &[Value::Int(bit('\u{000b}'))]), 1); // vertical tab
    assert_eq!(i32_of(&mut m, C, "isWhitespace", "(C)Z", &[Value::Int(bit('\u{000c}'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isWhitespace", "(C)Z", &[Value::Int(bit('\u{001c}'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isWhitespace", "(C)Z", &[Value::Int(bit('\u{0085}'))]), 0); // next line
    assert_eq!(i32_of(&mut m, C, "isSpaceChar", "(C)Z", &[Value::Int(bit(' '))]), 1);
    assert_eq!(i32_of(&mut m, C, "isSpaceChar", "(C)Z", &[Value::Int(bit('\n'))]), 0);
    assert_eq!(i32_of(&mut m, C, "isSpaceChar", "(C)Z", &[Value::Int(bit('\t'))]), 0);
    assert_eq!(i32_of(&mut m, C, "isISOControl", "(C)Z", &[Value::Int(bit('\u{0000}'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isISOControl", "(C)Z", &[Value::Int(bit('\u{007f}'))]), 1);
    assert_eq!(i32_of(&mut m, C, "isISOControl", "(C)Z", &[Value::Int(bit('a'))]), 0);
    // Surrogates cannot be `char` literals.
    assert_eq!(i32_of(&mut m, C, "isHighSurrogate", "(C)Z", &[Value::Int(0xd800)]), 1);
    assert_eq!(i32_of(&mut m, C, "isLowSurrogate", "(C)Z", &[Value::Int(0xdc00)]), 1);
    assert_eq!(i32_of(&mut m, C, "isHighSurrogate", "(C)Z", &[Value::Int(bit('a'))]), 0);
    assert_eq!(i32_of(&mut m, C, "toUpperCase", "(C)C", &[Value::Int(bit('a'))]), bit('A'));
    assert_eq!(i32_of(&mut m, C, "toUpperCase", "(C)C", &[Value::Int(bit('A'))]), bit('A'));
    assert_eq!(i32_of(&mut m, C, "toLowerCase", "(C)C", &[Value::Int(bit('Z'))]), bit('z'));
    assert_eq!(i32_of(&mut m, C, "toUpperCase", "(C)C", &[Value::Int(bit('7'))]), bit('7'));
    assert_eq!(i32_of(&mut m, C, "toLowerCase", "(C)C", &[Value::Int(bit('\u{00c9}'))]), bit('\u{00e9}'));
    assert_eq!(i32_of(&mut m, C, "toUpperCase", "(C)C", &[Value::Int(bit('\u{0131}'))]), bit('I')); // dotless i
    assert_eq!(i32_of(&mut m, C, "toLowerCase", "(C)C", &[Value::Int(bit('\u{0399}'))]), bit('\u{03b9}')); // iota
    assert_eq!(i32_of(&mut m, C, "getNumericValue", "(C)I", &[Value::Int(bit('7'))]), 7);
    assert_eq!(i32_of(&mut m, C, "getNumericValue", "(C)I", &[Value::Int(bit('f'))]), 15);
    assert_eq!(i32_of(&mut m, C, "getNumericValue", "(C)I", &[Value::Int(bit('E'))]), 14);
    assert_eq!(i32_of(&mut m, C, "getNumericValue", "(C)I", &[Value::Int(bit('x'))]), 33);
    assert_eq!(i32_of(&mut m, C, "getNumericValue", "(C)I", &[Value::Int(bit('-'))]), -1);
    assert_eq!(i32_of(&mut m, C, "digit", "(CI)I", &[Value::Int(bit('a')), Value::Int(16)]), 10);
    assert_eq!(i32_of(&mut m, C, "digit", "(CI)I", &[Value::Int(bit('-')), Value::Int(36)]), -1);
    assert_eq!(i32_of(&mut m, C, "digit", "(CI)I", &[Value::Int(bit('z')), Value::Int(16)]), -1);
    assert_eq!(i32_of(&mut m, C, "digit", "(CI)I", &[Value::Int(bit('0')), Value::Int(10)]), 0);
    assert_eq!(i32_of(&mut m, C, "digit", "(CI)I", &[Value::Int(bit('9')), Value::Int(10)]), 9);
    assert_eq!(i32_of(&mut m, C, "digit", "(CI)I", &[Value::Int(bit('Z')), Value::Int(36)]), 35);
    assert_eq!(i32_of(&mut m, C, "forDigit", "(II)C", &[Value::Int(10), Value::Int(16)]), bit('a'));
    assert_eq!(i32_of(&mut m, C, "forDigit", "(II)C", &[Value::Int(11), Value::Int(16)]), bit('b'));
    assert_eq!(i32_of(&mut m, C, "forDigit", "(II)C", &[Value::Int(9), Value::Int(10)]), bit('9'));
    assert_eq!(i32_of(&mut m, C, "forDigit", "(II)C", &[Value::Int(35), Value::Int(36)]), bit('z'));
    assert_eq!(i32_of(&mut m, C, "forDigit", "(II)C", &[Value::Int(36), Value::Int(10)]), 0);
    assert_eq!(i32_of(&mut m, C, "forDigit", "(II)C", &[Value::Int(-1), Value::Int(10)]), 0);
    assert_eq!(i32_of(&mut m, C, "forDigit", "(II)C", &[Value::Int(0), Value::Int(1)]), 0);
    assert_eq!(i32_of(&mut m, C, "compare", "(CC)I", &[Value::Int(bit('a')), Value::Int(bit('B'))]), 31);
    assert_eq!(i32_of(&mut m, C, "compare", "(CC)I", &[Value::Int(bit('a')), Value::Int(bit('a'))]), 0);
    let _ = &m;
}

#[test]
#[allow(non_snake_case)]
fn math_edges_corpus_matches_jdk27() {
    let mut m = probe_machine();
    let M = "java/lang/Math";
    assert_eq!(i32_of(&mut m, M, "abs", "(I)I", &[Value::Int(i32::MIN)]), i32::MIN);
    assert_eq!(i64_of(&mut m, M, "abs", "(J)J", &[Value::Long(i64::MIN)]), i64::MIN);
    assert_eq!(fbits(f32_of(&mut m, M, "abs", "(F)F", &[Value::Float(-1.5f32)])), fbits(1.5f32));
    assert_eq!(db(f64_of(&mut m, M, "abs", "(D)D", &[Value::Double(-2.5)])), db(2.5));
    assert_eq!(db(f64_of(&mut m, M, "abs", "(D)D", &[Value::Double(-0.0)])), db(0.0));
    assert_eq!(db(f64_of(&mut m, M, "signum", "(D)D", &[Value::Double(-2.5)])), db(-1.0));
    assert_eq!(db(f64_of(&mut m, M, "signum", "(D)D", &[Value::Double(0.0)])), db(0.0));
    assert!(f64_of(&mut m, M, "signum", "(D)D", &[Value::Double(f64::NAN)]).is_nan());
    assert_eq!(db(f64_of(&mut m, M, "signum", "(D)D", &[Value::Double(-0.0)])), db(-0.0));
    assert_eq!(fbits(f32_of(&mut m, M, "signum", "(F)F", &[Value::Float(-1.5f32)])), fbits(-1.0f32));
    assert!(f64_of(&mut m, M, "max", "(DD)D", &[Value::Double(f64::NAN), Value::Double(1.0)]).is_nan());
    assert!(f64_of(&mut m, M, "max", "(DD)D", &[Value::Double(1.0), Value::Double(f64::NAN)]).is_nan());
    assert_eq!(db(f64_of(&mut m, M, "max", "(DD)D", &[Value::Double(0.0), Value::Double(-0.0)])), db(0.0));
    assert_eq!(db(f64_of(&mut m, M, "min", "(DD)D", &[Value::Double(0.0), Value::Double(-0.0)])), db(-0.0));
    assert_eq!(db(f64_of(&mut m, M, "max", "(DD)D", &[Value::Double(f64::NEG_INFINITY), Value::Double(f64::INFINITY)])), db(f64::INFINITY));
    assert_eq!(db(f64_of(&mut m, M, "min", "(DD)D", &[Value::Double(f64::NEG_INFINITY), Value::Double(f64::INFINITY)])), db(f64::NEG_INFINITY));
    assert_eq!(i32_of(&mut m, M, "max", "(II)I", &[Value::Int(i32::MIN), Value::Int(5)]), 5);
    assert_eq!(i64_of(&mut m, M, "max", "(JJ)J", &[Value::Long(-5), Value::Long(i64::MIN)]), -5);
    assert!(f32_of(&mut m, M, "max", "(FF)F", &[Value::Float(1.5f32), Value::Float(f32::NAN)]).is_nan());
    assert!(f32_of(&mut m, M, "min", "(FF)F", &[Value::Float(f32::NAN), Value::Float(-2.5f32)]).is_nan());
    assert_eq!(db(f64_of(&mut m, M, "floor", "(D)D", &[Value::Double(-0.1)])), db(-1.0));
    assert_eq!(db(f64_of(&mut m, M, "floor", "(D)D", &[Value::Double(2.5)])), db(2.0));
    assert_eq!(db(f64_of(&mut m, M, "floor", "(D)D", &[Value::Double(-0.0)])), db(-0.0));
    assert_eq!(db(f64_of(&mut m, M, "ceil", "(D)D", &[Value::Double(0.1)])), db(1.0));
    assert_eq!(db(f64_of(&mut m, M, "ceil", "(D)D", &[Value::Double(-2.5)])), db(-2.0));
    assert_eq!(db(f64_of(&mut m, M, "ceil", "(D)D", &[Value::Double(0.0)])), db(0.0));
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(-0.5)]), 0); // halves round up
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(2.5)]), 3);
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(-2.5)]), -2);
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(f64::INFINITY)]), i64::MAX);
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(f64::NEG_INFINITY)]), i64::MIN);
    assert_eq!(i32_of(&mut m, M, "round", "(F)I", &[Value::Float(-0.5f32)]), 0);
    assert_eq!(i32_of(&mut m, M, "round", "(F)I", &[Value::Float(2.5f32)]), 3);
    assert_eq!(i32_of(&mut m, M, "round", "(F)I", &[Value::Float(f32::NAN)]), 0);
    assert_eq!(i32_of(&mut m, M, "floorDiv", "(II)I", &[Value::Int(-5), Value::Int(2)]), -3);
    assert_eq!(i32_of(&mut m, M, "floorDiv", "(II)I", &[Value::Int(5), Value::Int(-2)]), -3);
    assert_eq!(i32_of(&mut m, M, "floorDiv", "(II)I", &[Value::Int(-5), Value::Int(-2)]), 2);
    assert_eq!(i32_of(&mut m, M, "floorDiv", "(II)I", &[Value::Int(i32::MIN), Value::Int(-1)]), i32::MIN);
    assert_eq!(i32_of(&mut m, M, "floorMod", "(II)I", &[Value::Int(-5), Value::Int(3)]), 1);
    assert_eq!(i32_of(&mut m, M, "floorMod", "(II)I", &[Value::Int(5), Value::Int(-3)]), -1);
    assert_eq!(i32_of(&mut m, M, "floorMod", "(II)I", &[Value::Int(-5), Value::Int(-3)]), -2);
    assert_eq!(i64_of(&mut m, M, "floorDiv", "(JJ)J", &[Value::Long(i64::MIN), Value::Long(-1)]), i64::MIN);
    assert_eq!(i64_of(&mut m, M, "floorMod", "(JJ)J", &[Value::Long(i64::MIN), Value::Long(-1)]), 0);
    let ae = |m: &mut Machine, name: &str, desc: &str, args: &[Value]| fault_of(m, M, name, desc, args);
    assert_eq!(ae(&mut m, "addExact", "(II)I", &[Value::Int(i32::MAX), Value::Int(1)]),
        "ArithmeticException: integer overflow");
    // The result is MIN + 1, which fits.
    assert_eq!(i32_of(&mut m, M, "subtractExact", "(II)I", &[Value::Int(i32::MIN), Value::Int(-1)]), i32::MIN + 1);
    assert_eq!(ae(&mut m, "subtractExact", "(II)I", &[Value::Int(i32::MAX), Value::Int(-1)]),
        "ArithmeticException: integer overflow");
    assert_eq!(ae(&mut m, "multiplyExact", "(II)I", &[Value::Int(100000), Value::Int(100000)]),
        "ArithmeticException: integer overflow");
    assert_eq!(ae(&mut m, "addExact", "(JJ)J", &[Value::Long(i64::MAX), Value::Long(1)]),
        "ArithmeticException: long overflow");
    // The result is MIN + 1, which fits.
    assert_eq!(i64_of(&mut m, M, "subtractExact", "(JJ)J", &[Value::Long(i64::MIN), Value::Long(-1)]), i64::MIN + 1);
    assert_eq!(ae(&mut m, "subtractExact", "(JJ)J", &[Value::Long(i64::MIN), Value::Long(1)]),
        "ArithmeticException: long overflow");
    assert_eq!(ae(&mut m, "multiplyExact", "(JJ)J", &[Value::Long(1 << 32), Value::Long(1 << 32)]),
        "ArithmeticException: long overflow");
    assert_eq!(ae(&mut m, "toIntExact", "(J)I", &[Value::Long(i64::from(i32::MAX) + 1)]),
        "ArithmeticException: integer overflow");
    assert_eq!(i32_of(&mut m, M, "addExact", "(II)I", &[Value::Int(2), Value::Int(3)]), 5);
    assert_eq!(i32_of(&mut m, M, "subtractExact", "(II)I", &[Value::Int(5), Value::Int(3)]), 2);
    assert_eq!(i32_of(&mut m, M, "multiplyExact", "(II)I", &[Value::Int(4), Value::Int(5)]), 20);
    // A tie rounds to the even quotient.
    assert_eq!(db(f64_of(&mut m, M, "IEEEremainder", "(DD)D", &[Value::Double(3.0), Value::Double(2.0)])), db(-1.0));
    assert_eq!(db(f64_of(&mut m, M, "IEEEremainder", "(DD)D", &[Value::Double(-3.0), Value::Double(2.0)])), db(1.0));
    assert_eq!(db(f64_of(&mut m, M, "IEEEremainder", "(DD)D", &[Value::Double(1.0), Value::Double(2.0)])), db(1.0));
    assert_eq!(db(f64_of(&mut m, M, "IEEEremainder", "(DD)D", &[Value::Double(2.5), Value::Double(1.0)])), db(0.5));
    assert_eq!(db(f64_of(&mut m, M, "IEEEremainder", "(DD)D", &[Value::Double(-2.5), Value::Double(1.0)])), db(-0.5));
    assert_eq!(db(f64_of(&mut m, M, "IEEEremainder", "(DD)D", &[Value::Double(0.5), Value::Double(2.0)])), db(0.5));
    assert_eq!(db(f64_of(&mut m, M, "IEEEremainder", "(DD)D", &[Value::Double(4.0), Value::Double(2.0)])), db(0.0));
    // The quotient is past 2^53, where `x - y * rint(x / y)` loses precision.
    assert_eq!(db(f64_of(&mut m, M, "IEEEremainder", "(DD)D", &[Value::Double(1e17), Value::Double(3.0)])), db(1.0));
    assert_eq!(db(f64_of(&mut m, M, "IEEEremainder", "(DD)D", &[Value::Double(1e300), Value::Double(7.0)])), db(1.0));
    assert_eq!(db(f64_of(&mut m, M, "hypot", "(DD)D", &[Value::Double(3.0), Value::Double(4.0)])), db(5.0));
    assert_eq!(db(f64_of(&mut m, M, "hypot", "(DD)D", &[Value::Double(f64::INFINITY), Value::Double(1.0)])), db(f64::INFINITY));
    assert!(f64_of(&mut m, M, "hypot", "(DD)D", &[Value::Double(f64::NAN), Value::Double(0.0)]).is_nan());
    assert_eq!(db(f64_of(&mut m, M, "hypot", "(DD)D", &[Value::Double(0.0), Value::Double(0.0)])), db(0.0));
    assert_eq!(db(f64_of(&mut m, M, "hypot", "(DD)D", &[Value::Double(1e200), Value::Double(1e200)])), db(1e200 * std::f64::consts::SQRT_2));
    assert_eq!(db(f64_of(&mut m, M, "sqrt", "(D)D", &[Value::Double(4.0)])), db(2.0));
    assert!(f64_of(&mut m, M, "sqrt", "(D)D", &[Value::Double(-1.0)]).is_nan());
    assert_eq!(db(f64_of(&mut m, M, "pow", "(DD)D", &[Value::Double(2.0), Value::Double(10.0)])), db(1024.0));
    assert_eq!(db(f64_of(&mut m, M, "pow", "(DD)D", &[Value::Double(-2.0), Value::Double(3.0)])), db(-8.0));
    assert_eq!(db(f64_of(&mut m, M, "pow", "(DD)D", &[Value::Double(0.0), Value::Double(0.0)])), db(1.0));
    assert_eq!(db(f64_of(&mut m, M, "pow", "(DD)D", &[Value::Double(2.0), Value::Double(1024.0)])), db(f64::INFINITY));
}

#[test]
fn math_transcendental_corpus_matches_jdk27() {
    let mut m = probe_machine();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../bdj-vm/tests/fixtures/jdk/probe-results.txt"
    );
    let text = std::fs::read_to_string(path).expect("jdk/probe-results.txt");
    let mut checked = 0usize;
    let mut wrong: Vec<String> = Vec::new();
    for line in text.lines() {
        let rest = match line.strip_prefix("jdk/math#") {
            Some(r) => r,
            None => continue,
        };
        let (label, val) = rest.split_once(" = ").expect("label = value");
        // Only the rows that hold the raw bits of a double.
        let parsed = match val.parse::<i64>() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let got = match label {
            l if l.starts_with("trigSin_") => db(f64_of(&mut m, "java/lang/Math", "sin", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("trigCos_") => db(f64_of(&mut m, "java/lang/Math", "cos", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("trigTan_") => db(f64_of(&mut m, "java/lang/Math", "tan", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("exp_") => db(f64_of(&mut m, "java/lang/Math", "exp", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("log_") => db(f64_of(&mut m, "java/lang/Math", "log", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("log10_") => db(f64_of(&mut m, "java/lang/Math", "log10", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("cbrt_") => db(f64_of(&mut m, "java/lang/Math", "cbrt", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("sqrt_") => db(f64_of(&mut m, "java/lang/Math", "sqrt", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("pow_") => db(f64_of(&mut m, "java/lang/Math", "pow", "(DD)D", &[Value::Double(arg(label)), Value::Double(2.5)])),
            l if l.starts_with("asin_") => db(f64_of(&mut m, "java/lang/Math", "asin", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("acos_") => db(f64_of(&mut m, "java/lang/Math", "acos", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("atan_") => db(f64_of(&mut m, "java/lang/Math", "atan", "(D)D", &[Value::Double(arg(label))])),
            l if l.starts_with("atan2_") => db(f64_of(&mut m, "java/lang/Math", "atan2", "(DD)D", &[Value::Double(arg(label)), Value::Double(2.0)])),
            _ => continue,
        };
        checked += 1;
        let want = db(f64::from_bits(parsed as u64));
        if got.abs_diff(want) > 1 {
            wrong.push(format!("{label}: JDK {parsed} vs VM {got}"));
        }
    }
    // 14 values for 9 functions and 6 for 4. Java allows these functions one ULP of error.
    assert!(checked >= 150, "corpus too small — probe file stale? ({checked} rows)");
    assert!(wrong.is_empty(), "more than one ULP from the JDK: {wrong:?}");
}

/// The argument in a label such as `trigSin_0.5`.
fn arg(label: &str) -> f64 {
    let x = label.split_once('_').map(|(_, x)| x).unwrap_or("0");
    x.parse::<f64>().unwrap_or(0.0)
}

#[test]
#[allow(non_snake_case)]
fn sys_surface_corpus_matches_jdk27() {
    let mut m = probe_machine();
    let S = "java/lang/System";
    let obj_class = m.class_id("java/lang/Object");
    let a = bdj_vm::mem::objmodel::alloc_ref_array(m.memory_mut(), obj_class, 0, 1).expect("ref array");
    let b = bdj_vm::mem::objmodel::alloc_ref_array(m.memory_mut(), obj_class, 0, 1).expect("ref array");
    let va = Value::Ref(a);
    let vb = Value::Ref(b);
    let ia = i32_of(&mut m, S, "identityHashCode", "(Ljava/lang/Object;)I", std::slice::from_ref(&va));
    let ia2 = i32_of(&mut m, S, "identityHashCode", "(Ljava/lang/Object;)I", std::slice::from_ref(&va));
    let ib = i32_of(&mut m, S, "identityHashCode", "(Ljava/lang/Object;)I", std::slice::from_ref(&vb));
    assert_eq!(ia, ia2, "identityHashCode is stable per object");
    assert_ne!(ia, ib, "distinct objects get distinct hashes");
    assert_eq!(i32_of(&mut m, S, "identityHashCode", "(Ljava/lang/Object;)I", &[Value::Ref(JRef::NULL)]), 0, "null hashes to 0");
    let a1 = jstr(&mut m, "no.such.prop");
    match m.invoke_static(S, "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", &[a1]) {
        Ok(Some(Value::Ref(JRef::NULL))) => {}
        other => panic!("unset property should be null, got {other:?}"),
    }
    let set_desc = "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;";
    let a2 = jstr(&mut m, "bodyjar.probe");
    let a3 = jstr(&mut m, "42");
    match m.invoke_static(S, "setProperty", set_desc, &[a2, a3]) {
        Ok(Some(Value::Ref(JRef::NULL))) => {}
        other => panic!("fresh setProperty should return null, got {other:?}"),
    }
    let js48 = jstr(&mut m, "bodyjar.probe");
    assert_eq!(str_of(&mut m, S, "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", &[js48]), "42");
    let js49 = jstr(&mut m, "bodyjar.probe");
    let js50 = jstr(&mut m, "43");
    assert_eq!(str_of(&mut m, S, "setProperty", set_desc, &[js49, js50]), "42");
    let js51 = jstr(&mut m, "bodyjar.probe");
    assert_eq!(str_of(&mut m, S, "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", &[js51]), "43");
    assert_eq!(str_of(&mut m, S, "lineSeparator", "()Ljava/lang/String;", &[]), "\n");
    let js52 = jstr(&mut m, "line.separator");
    assert_eq!(str_of(&mut m, S, "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", &[js52]), "\n");
    let js53 = jstr(&mut m, "file.separator");
    assert_eq!(str_of(&mut m, S, "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", &[js53]), "/");
    let js54 = jstr(&mut m, "path.separator");
    assert_eq!(str_of(&mut m, S, "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", &[js54]), ":");
    let js55 = jstr(&mut m, "java.version");
    assert_eq!(str_of(&mut m, S, "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", &[js55]), "27");
    let js56 = jstr(&mut m, "os.name");
    assert_eq!(str_of(&mut m, S, "getProperty", "(Ljava/lang/String;)Ljava/lang/String;", &[js56]), "Linux");
    let a4 = jstr(&mut m, "BODYJAR_NO_SUCH_VAR_XYZ");
    match m.invoke_static(S, "getenv", "(Ljava/lang/String;)Ljava/lang/String;", &[a4]) {
        Ok(Some(Value::Ref(JRef::NULL))) => {}
        other => panic!("unset env should be null, got {other:?}"),
    }
    assert_eq!(fault_of(&mut m, S, "exit", "(I)V", &[Value::Int(0)]),
        "SecurityException: System.exit is not supported: an xlet must not kill the player");
    let t0 = i64_of(&mut m, S, "currentTimeMillis", "()J", &[]);
    let n0 = i64_of(&mut m, S, "nanoTime", "()J", &[]);
    let t1 = i64_of(&mut m, S, "currentTimeMillis", "()J", &[]);
    let n1 = i64_of(&mut m, S, "nanoTime", "()J", &[]);
    assert!(t1 >= t0, "currentTimeMillis monotonic");
    assert!(t1 > 1_600_000_000_000, "currentTimeMillis plausible");
    assert!(n1 >= n0, "nanoTime monotonic");
}

#[test]
#[allow(non_snake_case)]
fn sys_arraycopy_corpus_matches_jdk27() {
    let mut m = probe_machine();
    let S = "java/lang/System";
    let desc = "(Ljava/lang/Object;ILjava/lang/Object;II)V";
    let int_class = m.class_id("[I");
    let prim = |m: &mut Machine, n: i32| {
        bdj_vm::mem::objmodel::alloc_prim_array(m.memory_mut(), int_class, n).expect("int array")
    };
    let elem = |m: &mut Machine, obj: JRef, i: i32| -> Value {
        Value::Int(m.prim_word(obj, i).expect("load") as i32)
    };
    let call = |m: &mut Machine, src: Value, sp: i32, dst: Value, dp: i32, len: i32| {
        m.invoke_static(S, "arraycopy", desc, &[src, Value::Int(sp), dst, Value::Int(dp), Value::Int(len)])
    };
    let src = prim(&mut m, 5);
    for (i, v) in [1, 2, 3, 4, 5].iter().enumerate() {
        set_prim(&mut m, src, i as i32, &Value::Int(*v));
    }
    let dst = prim(&mut m, 5);
    call(&mut m, Value::Ref(src), 0, Value::Ref(dst), 1, 3).unwrap();
    assert_eq!((elem(&mut m, dst, 1), elem(&mut m, dst, 2), elem(&mut m, dst, 3)), (Value::Int(1), Value::Int(2), Value::Int(3)));
    let ov = prim(&mut m, 5);
    for (i, v) in [1, 2, 3, 4, 5].iter().enumerate() {
        set_prim(&mut m, ov, i as i32, &Value::Int(*v));
    }
    call(&mut m, Value::Ref(ov), 0, Value::Ref(ov), 2, 3).unwrap();
    assert_eq!((elem(&mut m, ov, 0), elem(&mut m, ov, 1), elem(&mut m, ov, 2), elem(&mut m, ov, 3), elem(&mut m, ov, 4)),
        (Value::Int(1), Value::Int(2), Value::Int(1), Value::Int(2), Value::Int(3)));
    let ov2 = prim(&mut m, 5);
    for (i, v) in [1, 2, 3, 4, 5].iter().enumerate() {
        set_prim(&mut m, ov2, i as i32, &Value::Int(*v));
    }
    call(&mut m, Value::Ref(ov2), 2, Value::Ref(ov2), 0, 3).unwrap();
    assert_eq!((elem(&mut m, ov2, 0), elem(&mut m, ov2, 1), elem(&mut m, ov2, 2)), (Value::Int(3), Value::Int(4), Value::Int(5)));
    let f = |m: &mut Machine, src: Value, sp: i32, dst: Value, dp: i32, len: i32| fault_of(m, S, "arraycopy", desc, &[src, Value::Int(sp), dst, Value::Int(dp), Value::Int(len)]);
    let p5 = prim(&mut m, 5);
    let p2 = prim(&mut m, 2);
    let pl = prim(&mut m, 5);
    let long5 = { let c = m.class_id("[J"); bdj_vm::mem::objmodel::alloc_prim_array(m.memory_mut(), c, 5).expect("long array") };
    let _ = pl;
    assert_eq!(f(&mut m, Value::Ref(p2), 0, Value::Ref(p5), 0, 3),
        "ArrayIndexOutOfBoundsException: arraycopy: last source index 3 out of bounds for int[2]");
    assert_eq!(f(&mut m, Value::Ref(p5), 0, Value::Ref(p2), 0, 3),
        "ArrayIndexOutOfBoundsException: arraycopy: last destination index 3 out of bounds for int[2]");
    assert_eq!(f(&mut m, Value::Ref(p5), -1, Value::Ref(p5), 0, 1),
        "ArrayIndexOutOfBoundsException: arraycopy: source index -1 out of bounds for int[5]");
    assert_eq!(f(&mut m, Value::Ref(p5), 0, Value::Ref(p5), -1, 1),
        "ArrayIndexOutOfBoundsException: arraycopy: destination index -1 out of bounds for int[5]");
    assert_eq!(f(&mut m, Value::Ref(p5), 0, Value::Ref(p5), 0, -1),
        "ArrayIndexOutOfBoundsException: arraycopy: length -1 is negative");
    assert_eq!(f(&mut m, Value::Ref(p5), i32::MAX - 2, Value::Ref(p5), 0, 5),
        "ArrayIndexOutOfBoundsException: arraycopy: last source index 2147483650 out of bounds for int[5]");
    assert_eq!(f(&mut m, Value::Ref(p5), 0, Value::Ref(p5), 0, i32::MIN),
        "ArrayIndexOutOfBoundsException: arraycopy: length -2147483648 is negative");
    assert_eq!(f(&mut m, Value::Ref(JRef::NULL), 0, Value::Ref(p5), 0, 0),
        "NullPointerException: null");
    assert_eq!(f(&mut m, Value::Ref(p5), 0, Value::Ref(JRef::NULL), 0, 0),
        "NullPointerException: null");
    assert_eq!(f(&mut m, Value::Ref(p2), 0, Value::Ref(long5), 0, 3),
        "ArrayStoreException: arraycopy: type mismatch: can not copy int[] into long[]");
    call(&mut m, Value::Ref(p5), 5, Value::Ref(p5), 5, 0).unwrap();
    let bs = prim(&mut m, 3);
    for (i, v) in [1, 2, 3].iter().enumerate() {
        set_prim(&mut m, bs, i as i32, &Value::Int(*v));
    }
    let bd = prim(&mut m, 3);
    call(&mut m, Value::Ref(bs), 1, Value::Ref(bd), 0, 2).unwrap();
    assert_eq!((elem(&mut m, bd, 0), elem(&mut m, bd, 1)), (Value::Int(2), Value::Int(3)));
}

#[test]
#[allow(non_snake_case)]
fn fix_corpus_matches_jdk27() {
    let mut m = probe_machine();
    let (I, L, M, D, F) = (
        "java/lang/Integer",
        "java/lang/Long",
        "java/lang/Math",
        "java/lang/Double",
        "java/lang/Float",
    );
    let maxd = |m: &mut Machine, a: f64, b: f64| db(f64_of(m, M, "max", "(DD)D", &[Value::Double(a), Value::Double(b)]));
    let mind = |m: &mut Machine, a: f64, b: f64| db(f64_of(m, M, "min", "(DD)D", &[Value::Double(a), Value::Double(b)]));
    let negz = 0x8000_0000_0000_0000u64 as i64; // -0.0
    assert_eq!(maxd(&mut m, -0.0, -0.0), negz);
    assert_eq!(maxd(&mut m, 0.0, -0.0), 0);
    assert_eq!(maxd(&mut m, -0.0, 0.0), 0);
    assert_eq!(maxd(&mut m, 0.0, 0.0), 0);
    assert_eq!(mind(&mut m, -0.0, -0.0), negz);
    assert_eq!(mind(&mut m, 0.0, -0.0), negz);
    assert_eq!(mind(&mut m, -0.0, 0.0), negz);
    let maxf = |m: &mut Machine, a: f32, b: f32| fbits(f32_of(m, M, "max", "(FF)F", &[Value::Float(a), Value::Float(b)]));
    let minf = |m: &mut Machine, a: f32, b: f32| fbits(f32_of(m, M, "min", "(FF)F", &[Value::Float(a), Value::Float(b)]));
    assert_eq!(maxf(&mut m, -0.0f32, -0.0f32), 0x8000_0000u32 as i32);
    assert_eq!(maxf(&mut m, 0.0f32, -0.0f32), 0);
    assert_eq!(minf(&mut m, -0.0f32, -0.0f32), 0x8000_0000u32 as i32);
    assert_eq!(minf(&mut m, 0.0f32, -0.0f32), 0x8000_0000u32 as i32);

    let tie = 0.49999999999999994f64;
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(tie)]), 0); // floor(x + 0.5) would give 1
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(tie.next_down())]), 0);
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(tie.next_up())]), 1);
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(0.5)]), 1);
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(-0.5)]), 0);
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(4503599627370495.5)]), 4503599627370496);
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(-4503599627370495.5)]), -4503599627370495);
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(-3.0)]), -3);
    assert_eq!(i64_of(&mut m, M, "round", "(D)J", &[Value::Double(3.0)]), 3);
    assert_eq!(i32_of(&mut m, M, "round", "(F)I", &[Value::Float(0.49999997f32)]), 0);
    assert_eq!(i32_of(&mut m, M, "round", "(F)I", &[Value::Float(-0.49999997f32)]), 0);
    assert_eq!(i32_of(&mut m, M, "round", "(F)I", &[Value::Float(0.5f32)]), 1);
    assert_eq!(i32_of(&mut m, M, "round", "(F)I", &[Value::Float(-0.5f32)]), 0);
    assert_eq!(i32_of(&mut m, M, "round", "(F)I", &[Value::Float(2.5f32)]), 3);
    assert_eq!(i32_of(&mut m, M, "round", "(F)I", &[Value::Float(-2.5f32)]), -2);

    let pow = |m: &mut Machine, a: f64, b: f64| db(f64_of(m, M, "pow", "(DD)D", &[Value::Double(a), Value::Double(b)]));
    let nan = 0x7ff8_0000_0000_0000u64 as i64; // NaN
    assert_eq!(pow(&mut m, 1.0, f64::NAN), nan);
    assert_eq!(pow(&mut m, -1.0, f64::NAN), nan);
    assert_eq!(pow(&mut m, f64::NAN, 0.0), db(1.0));
    assert_eq!(pow(&mut m, f64::NAN, 2.0), nan);
    assert_eq!(pow(&mut m, f64::NAN, f64::NAN), nan);
    assert_eq!(pow(&mut m, 2.0, f64::NAN), nan);
    assert_eq!(pow(&mut m, f64::INFINITY, f64::NAN), nan);
    assert_eq!(pow(&mut m, f64::NEG_INFINITY, f64::NAN), nan);
    assert_eq!(pow(&mut m, 0.0, f64::NAN), nan);
    assert_eq!(pow(&mut m, -0.0, f64::NAN), nan);
    assert_eq!(pow(&mut m, 0.0, 0.0), db(1.0));
    assert_eq!(pow(&mut m, -1.0, 0.0), db(1.0));
    assert_eq!(pow(&mut m, 1.0, f64::INFINITY), nan); // C's pow gives 1.0
    assert_eq!(pow(&mut m, 1.0, f64::NEG_INFINITY), nan);
    assert_eq!(pow(&mut m, -1.0, f64::INFINITY), nan);
    assert_eq!(pow(&mut m, -1.0, f64::NEG_INFINITY), nan);
    assert_eq!(pow(&mut m, -1.0, 0.5), nan);
    assert_eq!(pow(&mut m, -2.0, 0.5), nan);
    assert_eq!(pow(&mut m, -0.0, 0.5), 0);

    let pd = |m: &mut Machine, s: &str| {
        let arg = jstr(m, s);
        db(f64_of(m, D, "parseDouble", "(Ljava/lang/String;)D", &[arg]))
    };
    assert_eq!(pd(&mut m, "0x1p-1074"), 1); // the smallest subnormal
    assert_eq!(pd(&mut m, "0x0.0000000000001p-1022"), 1);
    assert_eq!(pd(&mut m, "0x1.0000000000001p-1074"), 1);
    assert_eq!(pd(&mut m, "0x1p-1073"), 2);
    assert_eq!(pd(&mut m, "0x1.8p-1075"), 1); // 0.75 ULP rounds up
    assert_eq!(pd(&mut m, "0x1p-1075"), 0);
    assert_eq!(pd(&mut m, "-0x1p-1075"), negz); // a tie rounds to even and keeps the sign
    assert_eq!(pd(&mut m, "0x1p-1022"), 1i64 << 52); // smallest normal
    assert_eq!(pd(&mut m, "0x0.8p-1022"), 1i64 << 51); // 2^-1023
    assert_eq!(pd(&mut m, "0x1.8p3"), db(12.0));
    assert_eq!(pd(&mut m, "0x1p1024"), 0x7ff0_0000_0000_0000u64 as i64);
    assert_eq!(pd(&mut m, "4.9E-324"), 1);
    assert_eq!(pd(&mut m, "1e-323"), 2);
    assert_eq!(pd(&mut m, "2.4e-323"), 5);
    assert_eq!(pd(&mut m, "1e-324"), 0);
    assert_eq!(pd(&mut m, "2.2250738585072014e-308"), 1i64 << 52);
    let pf = |m: &mut Machine, s: &str| {
        let arg = jstr(m, s);
        fbits(f32_of(m, F, "parseFloat", "(Ljava/lang/String;)F", &[arg]))
    };
    assert_eq!(pf(&mut m, "0x1p-149"), 1);
    assert_eq!(pf(&mut m, "0x1p-126"), 0x80_0000); // smallest normal
    assert_eq!(pf(&mut m, "0x1p-150"), 0);
    assert_eq!(pf(&mut m, "-0x1p-150"), 0x8000_0000u32 as i32); // -0.0
    assert_eq!(pf(&mut m, "1.4e-45"), 1);
    assert_eq!(pf(&mut m, "7e-45"), 5);
    assert_eq!(pf(&mut m, "1e-45"), 1);

    // The JDK accepts any Unicode digit here; the VM takes only ASCII ones.
    let s1 = "(Ljava/lang/String;)";
    let js57 = jstr(&mut m, "４２");
    assert_eq!(
        fault_of(&mut m, I, "parseInt", &format!("{s1}I"), &[js57]),
        "NumberFormatException: For input string: \"４２\""
    );
    let js58 = jstr(&mut m, "１２３");
    assert_eq!(
        fault_of(&mut m, L, "parseLong", &format!("{s1}J"), &[js58]),
        "NumberFormatException: For input string: \"１２３\""
    );
    let js59 = jstr(&mut m, "١٢");
    assert_eq!(
        fault_of(&mut m, I, "parseInt", &format!("{s1}I"), &[js59]),
        "NumberFormatException: For input string: \"١٢\""
    );
}

#[test]
fn hex_scale_hostile_no_panic() {
    use bdj_corelib::floatparse::{parse_double, parse_float, ScanErr};
    let mut inputs: Vec<String> = vec![String::new()];
    inputs.extend(
        [
            "0x1p-9999999999",
            "0x1p9999999999",
            "0x1.0000000000001p-1074",
            "0x0.0000000000001p-1022",
            "-0x1p-1074",
            "0x1p-1073",
            "0x1p-1022",
            "0x1p-1023",
            "0x1p1023",
            "0x1p1024",
            "0x1p1073",
            "0x1p-1",
            "0x7fffffffffffffffffffffffffffffffp0",
        ]
        .iter()
        .map(|&s| s.to_string()),
    );
    inputs.extend(
        ["-1074", "0", "1023", "9999999999", "-9999999999"]
            .iter()
            .map(|&e| format!("0x1.{}p{e}", "a".repeat(4096))),
    );
    inputs.extend((0..200u32).map(|i| format!("0x1p-{}", i * 7)));
    for s in &inputs {
        let _ = parse_double(s);
        let _ = parse_float(s);
    }
    assert_eq!(parse_double("0x1p-1074").unwrap().to_bits(), 1);
    assert_eq!(parse_double("0x1p-9999999999").unwrap(), 0.0);
    assert_eq!(parse_double("0x1p1024").unwrap(), f64::INFINITY);
    assert!(matches!(parse_double("0x1p"), Err(ScanErr::ForInput)));
}

#[test]
fn string_search_string_corpus_matches_jdk27() {
    let mut m = probe_machine();
    let one = "(Ljava/lang/String;)I";
    let two = "(Ljava/lang/String;I)I";
    let int_result = |v: Result<Value, VmError>| match v {
        Ok(Value::Int(i)) => i,
        Ok(other) => panic!("expected int-shaped, got {other:?}"),
        Err(e) => panic!("{e}"),
    };
    let call1 = |m: &mut Machine, r: &str, n: &str| {
        let recv = jstr(m, r);
        let needle = jstr(m, n);
        let Value::Ref(recv) = recv else { panic!("string alloc") };
        int_result(m.call_method(recv, "indexOf", one, &[needle]))
    };
    let call2 = |m: &mut Machine, r: &str, n: &str, from: i32| {
        let recv = jstr(m, r);
        let needle = jstr(m, n);
        let Value::Ref(recv) = recv else { panic!("string alloc") };
        int_result(m.call_method(recv, "indexOf", two, &[needle, Value::Int(from)]))
    };
    let last1 = |m: &mut Machine, r: &str, n: &str| {
        let recv = jstr(m, r);
        let needle = jstr(m, n);
        let Value::Ref(recv) = recv else { panic!("string alloc") };
        int_result(m.call_method(recv, "lastIndexOf", one, &[needle]))
    };
    let last2 = |m: &mut Machine, r: &str, n: &str, from: i32| {
        let recv = jstr(m, r);
        let needle = jstr(m, n);
        let Value::Ref(recv) = recv else { panic!("string alloc") };
        int_result(m.call_method(recv, "lastIndexOf", two, &[needle, Value::Int(from)]))
    };

    assert_eq!(call1(&mut m, "", "null"), -1, "\"\".indexOf(\"null\")");
    assert_eq!(call1(&mut m, "ab", "abc"), -1, "\"ab\".indexOf(\"abc\")");
    assert_eq!(call1(&mut m, "ab", "ab"), 0, "\"ab\".indexOf(\"ab\")");
    assert_eq!(call1(&mut m, "ab", "ac"), -1, "\"ab\".indexOf(\"ac\")");
    assert_eq!(call1(&mut m, "", ""), 0, "\"\".indexOf(\"\")");
    assert_eq!(call1(&mut m, "abc", ""), 0, "\"abc\".indexOf(\"\")");
    assert_eq!(call1(&mut m, "abc", "c"), 2, "\"abc\".indexOf(\"c\")");
    assert_eq!(call1(&mut m, "abc", "b"), 1, "\"abc\".indexOf(\"b\")");

    assert_eq!(call2(&mut m, "abc", "c", 3), -1, "\"abc\".indexOf(\"c\",3)");
    assert_eq!(call2(&mut m, "abc", "c", 4), -1, "\"abc\".indexOf(\"c\",4)");
    assert_eq!(call2(&mut m, "", "a", 0), -1, "\"\".indexOf(\"a\",0)");
    assert_eq!(call2(&mut m, "", "", 5), 0, "\"\".indexOf(\"\",5)");
    assert_eq!(call2(&mut m, "ab", "b", -1), 1, "\"ab\".indexOf(\"b\",-1)");
    assert_eq!(call2(&mut m, "abcd", "cd", 0), 2, "indexOf(cd,0)");
    assert_eq!(call2(&mut m, "abcd", "cd", 1), 2, "indexOf(cd,1)");
    assert_eq!(call2(&mut m, "abcd", "bc", 0), 1, "indexOf(bc,0)");
    assert_eq!(call2(&mut m, "abcd", "bc", 1), 1, "indexOf(bc,1)");
    assert_eq!(call2(&mut m, "abc", "c", 1), 2, "indexOf(c,1)");
    assert_eq!(call2(&mut m, "abcd", "cd", 2), 2, "indexOf(cd,2)");

    assert_eq!(last1(&mut m, "", "null"), -1, "\"\".lastIndexOf(\"null\")");
    assert_eq!(last1(&mut m, "ab", "abc"), -1, "\"ab\".lastIndexOf(\"abc\")");
    assert_eq!(last1(&mut m, "abc", "bcde"), -1, "\"abc\".lastIndexOf(\"bcde\")");
    assert_eq!(call1(&mut m, "abc", "bcde"), -1, "\"abc\".indexOf(\"bcde\")");
    assert_eq!(last2(&mut m, "abc", "bcde", 2), -1, "\"abc\".lastIndexOf(\"bcde\",2)");
    assert_eq!(last2(&mut m, "abc", "bcde", 9), -1, "\"abc\".lastIndexOf(\"bcde\",9)");
    assert_eq!(last1(&mut m, "ab", "ab"), 0, "\"ab\".lastIndexOf(\"ab\")");
    assert_eq!(last1(&mut m, "", ""), 0, "\"\".lastIndexOf(\"\")");
    assert_eq!(last1(&mut m, "abc", ""), 3, "\"abc\".lastIndexOf(\"\")");

    // The match may start at `from` and end after it.
    assert_eq!(last2(&mut m, "abcd", "cd", 2), 2, "\"abcd\".lastIndexOf(\"cd\",2)");
    assert_eq!(last2(&mut m, "abcd", "cd", 3), 2, "\"abcd\".lastIndexOf(\"cd\",3)");
    assert_eq!(last2(&mut m, "abcd", "cd", 4), 2, "\"abcd\".lastIndexOf(\"cd\",4)");
    assert_eq!(last2(&mut m, "abcd", "cd", 1), -1, "\"abcd\".lastIndexOf(\"cd\",1)");
    assert_eq!(last2(&mut m, "abc", "bc", 1), 1, "\"abc\".lastIndexOf(\"bc\",1)");
    assert_eq!(last2(&mut m, "abc", "c", 1), -1, "\"abc\".lastIndexOf(\"c\",1)");
    assert_eq!(last2(&mut m, "abc", "", 5), 3, "\"abc\".lastIndexOf(\"\",5)");
    assert_eq!(last2(&mut m, "abc", "", -1), -1, "\"abc\".lastIndexOf(\"\",-1)");
    assert_eq!(last2(&mut m, "", "a", 5), -1, "\"\".lastIndexOf(\"a\",5)");
}

#[test]
fn boxes_equal_no_string_or_array() {
    let mut m = probe_machine();
    let text = jstr(&mut m, "1");
    let parts = {
        let class = m.class_id("[C");
        Value::Ref(bdj_vm::mem::objmodel::alloc_prim_array(m.memory_mut(), class, 1).unwrap())
    };
    for (class, letter, one) in [
        ("Integer", 'I', Value::Int(1)),
        ("Long", 'J', Value::Long(1)),
        ("Short", 'S', Value::Int(1)),
        ("Byte", 'B', Value::Int(1)),
        ("Character", 'C', Value::Int(49)),
        ("Boolean", 'Z', Value::Int(1)),
        ("Float", 'F', Value::Float(1.0)),
        ("Double", 'D', Value::Double(1.0)),
    ] {
        let class = format!("java/lang/{class}");
        let boxed = m.invoke_static(&class, "valueOf", &format!("({letter})L{class};"), &[one]).unwrap();
        let Some(Value::Ref(boxed)) = boxed else { panic!("{class}.valueOf returned {boxed:?}") };
        for other in [&text, &parts] {
            let equal = m.call_method(boxed, "equals", "(Ljava/lang/Object;)Z", std::slice::from_ref(other));
            assert_eq!(equal.unwrap(), Value::Int(0), "{class}");
        }
    }
}
