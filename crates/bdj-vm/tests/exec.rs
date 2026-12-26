//! Replays every row of `expected.txt`, produced by running the fixtures on a real JDK
//! (`tests/fixtures/gen.sh`), through the interpreter.

mod common;

use std::collections::BTreeSet;

use bdj_classfile::descriptor::MemberDescriptor;
use bdj_classfile::{MethodDescriptor, Type};
use bdj_vm::register_demo_natives;
use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, Value, VmError};
use common::{dummy_obj, expected_table, fixture_machine, int_array, STRING_ROW_METHODS};

/// In a fault row the result is the simple name of the exception the JVM threw.
const FAULT_NAMES: &[&str] = &[
    "NullPointerException",
    "ClassCastException",
    "ArrayStoreException",
    "ArrayIndexOutOfBoundsException",
    "StringIndexOutOfBoundsException",
    "NegativeArraySizeException",
    "IndexOutOfBoundsException",
    "NoSuchElementException",
    "ConcurrentModificationException",
    "IllegalStateException",
    "IllegalArgumentException",
    "UnsupportedOperationException",
    "IOException",
    "FileNotFoundException",
    "EOFException",
    "UTFDataFormatException",
    "Exc",
    "RtExc",
    "CloseExc",
];

fn fault_simple_name(e: &VmError) -> Option<String> {
    match e {
        VmError::Thrown(t) => Some(t.simple_name().to_string()),
        VmError::Java(f) => f
            .java_class()
            .map(|c| c.rsplit('/').next().unwrap_or(c).to_string()),
        _ => None,
    }
}

fn desc_of(class: &str, method: &str) -> &'static str {
    match (class, method) {
        ("exec/Io", "baiSurface") => "()I",
        ("exec/Io", "baoSurface") => "()I",
        ("exec/Io", "srSurface") => "()I",
        ("exec/Io", "dataSurface") => "()I",
        ("exec/Io", "dataUtfBits") => "()I",
        ("exec/Io", "bisSurface") => "()I",
        ("exec/Io", "bisCompact") => "()I",
        ("exec/Jar", "jarSurface") => "()I",
        ("exec/Jar", "faultJarMissing") => "()I",
        ("exec/Io", "bosSurface") => "()I",
        ("exec/Io", "psSurface") => "()I",
        ("exec/Io", "pwSurface") => "()I",
        ("exec/Io", "filterSurface") => "()I",
        ("exec/Io", "fileSurface") => "()I",
        ("exec/Io", "excSurface") => "()I",
        ("exec/Io", "serialMarker") => "()I",
        ("exec/Io", "faultDataEof") => "()I",
        ("exec/Io", "faultSrClosed") => "()I",
        ("exec/Io", "faultUtfMalformed") => "()I",
        ("exec/Io", "faultFisMissing") => "()I",
        ("exec/Colls", "alSurface") => "()I",
        ("exec/Colls", "llSurface") => "()I",
        ("exec/Colls", "vecSurface") => "()I",
        ("exec/Colls", "itrWalk") => "()I",
        ("exec/Colls", "cmeBits") => "()I",
        ("exec/Colls", "arraysSortBits") => "()I",
        ("exec/Colls", "sortStabilityBits") => "()I",
        ("exec/Colls", "binarySearchBits") => "()I",
        ("exec/Colls", "arraysCopyFillBits") => "()I",
        ("exec/Colls", "nestedShape") => "()I",
        ("exec/Colls", "typeChecks") => "()I",
        ("exec/Colls", "faultGetOob") => "()I",
        ("exec/Colls", "faultLlEmptyFirst") => "()I",
        ("exec/Colls", "faultCme") => "()I",
        ("exec/Colls", "faultIseDoubleRemove") => "()I",
        ("exec/Colls", "faultCastToIterator") => "()I",
        ("exec/Colls", "faultNegCapacity") => "()I",
        ("exec/Colls", "faultItrExhausted") => "()I",
        ("exec/Maps", "hmOrder") => "()I",
        ("exec/Maps", "htOrder") => "()I",
        ("exec/Maps", "mapBasics") => "()I",
        ("exec/Maps", "htBasics") => "()I",
        ("exec/Maps", "equalsContracts") => "()I",
        ("exec/Maps", "setSurface") => "()I",
        ("exec/Maps", "entryOps") => "()I",
        ("exec/Maps", "viewOps") => "()I",
        ("exec/Maps", "collStatics") => "()I",
        ("exec/Maps", "bits") => "()I",
        ("exec/Maps", "dateBits") => "()I",
        ("exec/Maps", "stkBits") => "()I",
        ("exec/Maps", "propsBits") => "()I",
        ("exec/Maps", "lattice") => "()I",
        ("exec/Maps", "dedupSort") => "()I",
        ("exec/Maps", "faultHtNullKey") => "()I",
        ("exec/Maps", "faultViewAdd") => "()I",
        ("exec/Maps", "faultMapCme") => "()I",
        ("exec/Maps", "faultEnumExhausted") => "()I",
        ("exec/Maps", "faultStkExhausted") => "()I",
        ("exec/Calc", "mulAdd") => "(III)I",
        ("exec/Calc", "divRem") => "(II)I",
        ("exec/Calc", "divRemLong") => "(JJ)J",
        ("exec/Calc", "floatBits") => "(FF)I",
        ("exec/Calc", "doubleBits") => "(DD)J",
        ("exec/Calc", "cmpEdges") => "(II)I",
        ("exec/Calc", "conversions") => "(IJFD)I",
        ("exec/Calc", "cvtSat") => "(FD)I",
        ("exec/Calc", "shifts") => "(II)I",
        ("exec/Flow", "fib") => "(I)J",
        ("exec/Flow", "sumsq") => "(I)J",
        ("exec/Flow", "sortHash") => "([I)I",
        ("exec/Flow", "denseSwitch") => "(I)I",
        ("exec/Flow", "sparseSwitch") => "(I)I",
        ("exec/Flow", "fallthrough") => "(I)I",
        ("exec/Flow", "labeled") => "(I)I",
        ("exec/Flow", "loops") => "(I)I",
        ("exec/Flow", "wideForms") => "(I)I",
        ("exec/Flow", "wideLocals") => "(I)I",
        ("exec/Flow", "gotos") => "(I)I",
        ("exec/Flow", "nullPaths") => "(Ljava/lang/Object;[I)I",
        ("exec/Super", "superView") => "()I",
        ("exec/SubA", "aView") => "()I",
        ("exec/SubB", "bView") => "()I",
        ("exec/Hier", "virtualDispatch") => "()I",
        ("exec/Hier", "covariant") => "()I",
        ("exec/Hier", "ifaceDispatch") => "()I",
        ("exec/Hier", "fields") => "()I",
        ("exec/Hier", "typeChecks") => "()I",
        ("exec/Hier", "arrayStoreOk") => "()I",
        ("exec/Hier", "faultNullReceiver") => "()I",
        ("exec/Hier", "faultBadCast") => "()I",
        ("exec/Hier", "faultBadStore") => "()I",
        ("exec/Hier", "faultOobRead") => "()I",
        ("exec/Hier", "faultNegArray") => "()I",
        ("exec/Hide", "hideDefaults") => "()I",
        ("exec/Hide", "hideThisSuper") => "()I",
        ("exec/Hide", "hideTwoLevel") => "()I",
        ("exec/Arr", "mna") => "()I",
        ("exec/Arr", "instanceofMatrix") => "()I",
        ("exec/Arr", "castOk") => "()I",
        ("exec/Arr", "faultCastPrimDimToRefDim") => "()I",
        ("exec/Arr", "faultCastRefDimToPrimDim") => "()I",
        ("exec/Arr", "faultCastPrimToArray") => "()I",
        ("exec/NativeStub", "addII") => "(II)I",
        ("exec/NativeStub", "addFF") => "(FF)F",
        ("exec/NativeStub", "bitsToFloat") => "(I)I",
        ("exec/NativeStub", "roundtripLongs") => "(JJ)J",
        ("exec/Try", "basic") => "()I",
        ("exec/Try", "hierarchy") => "(I)I",
        ("exec/Try", "nested") => "(I)I",
        ("exec/Try", "multiCatch") => "(I)I",
        ("exec/Try", "multiCatchNoMatch") => "()I",
        ("exec/Try", "finallyDup") => "(I)I",
        ("exec/Try", "finallyDupThrow") => "()I",
        ("exec/Try", "finallyThrowNormal") => "()I",
        ("exec/Try", "finallyThrowBody") => "()I",
        ("exec/Try", "tryResource") => "(I)I",
        ("exec/Try", "chain") => "(I)I",
        ("exec/Try", "rethrow") => "()I",
        ("exec/Try", "athrowNull") => "(I)I",
        ("exec/Try", "catchThrowable") => "()I",
        ("exec/Try", "uncaught") => "()I",
        ("exec/Try", "mirrorNativeThrow") => "()I",
        ("exec/Try", "traceProbe") => "()I",
        ("exec/Strings", "lengthProbe") => "()I",
        ("exec/Strings", "charProbe") => "()I",
        ("exec/Strings", "substringProbe") => "()I",
        ("exec/Strings", "equalsProbe") => "()I",
        ("exec/Strings", "identityProbe") => "()I",
        ("exec/Strings", "internProbe") => "()I",
        ("exec/Strings", "hashProbe") => "()I",
        ("exec/Strings", "indexProbe") => "()I",
        ("exec/Strings", "searchProbe") => "()I",
        ("exec/Strings", "compareProbe") => "()I",
        ("exec/Strings", "caseProbe") => "()I",
        ("exec/Strings", "emptyProbe") => "()I",
        ("exec/Strings", "valueOfProbe") => "()I",
        ("exec/Strings", "concatShapeProbe") => "()I",
        ("exec/Strings", "sbChainProbe") => "()I",
        ("exec/Strings", "sbBufferProbe") => "()I",
        ("exec/Strings", "charsProbe") => "()I",
        ("exec/Strings", "faultProbe") => "()I",
        ("exec/Throwy", "hierarchy") => "()I",
        ("exec/Throwy", "messageShape") => "()I",
        ("exec/Throwy", "materializedArray") => "()I",
        ("exec/Throwy", "materializedSubstring") => "()I",
        ("exec/Throwy", "materializedCtor") => "()I",
        ("exec/Throwy", "materializedArith") => "()I",
        ("exec/Throwy", "classIdentity") => "()I",
        ("exec/Throwy", "className") => "()I",
        ("exec/Throwy", "classFlags") => "()I",
        ("exec/Throwy", "forNameShape") => "()I",
        ("exec/Throwy", "valueOfShape") => "()I",
        ("exec/Throwy", "caseMapped") => "()I",
        ("exec/Throwy", "causeShape") => "()I",
        ("exec/Throwy", "initCauseRules") => "()I",
        ("exec/Lang", "cacheIdentity") => "()I",
        ("exec/Lang", "parseRoundTrip") => "()I",
        ("exec/Lang", "charTables") => "()I",
        ("exec/Lang", "mathIntEdges") => "()I",
        ("exec/Lang", "mathRoundEdges") => "()I",
        ("exec/Lang", "valueOfUnbox") => "()I",
        ("exec/Lang", "arraycopyOverlap") => "()I",
        ("exec/Lang", "getPropertyProbe") => "()I",
        ("exec/Lang", "ieeeRem") => "()D",
        ("exec/Lang", "hypot") => "()D",
        ("exec/Lang", "sqrtEdge") => "()D",
        ("exec/Lang", "exactArithFaults") => "()I",
        ("exec/Lang", "faultShapes") => "()I",
        ("bench/Bench", "loop") => "(II)J",
        other => panic!("no descriptor registered for {other:?}"),
    }
}

fn args_from_key(m: &mut Machine, desc: &str, tokens: &[String]) -> Vec<Value> {
    let md = match MethodDescriptor::parse(desc).expect("valid descriptor") {
        MemberDescriptor::Method(m) => m,
        MemberDescriptor::Field(_) => panic!("not a method descriptor"),
    };
    if tokens.is_empty() {
        assert_eq!(md.params().len(), 0, "descriptor takes args, key has none");
        return Vec::new();
    }
    assert_eq!(
        tokens.len(),
        md.params().len(),
        "key tokens {tokens:?} vs descriptor {desc}"
    );
    md.params()
        .iter()
        .zip(tokens)
        .map(|(ty, tok)| match ty {
            Type::Int | Type::Short | Type::Byte | Type::Char | Type::Boolean => {
                Value::Int(tok.parse().unwrap_or_else(|e| panic!("{tok:?}: {e}")))
            }
            Type::Long => Value::Long(tok.parse().expect("long token")),
            Type::Float => Value::Float(f32::from_bits(tok.parse::<i32>().expect("float bits") as u32)),
            Type::Double => {
                Value::Double(f64::from_bits(tok.parse::<i64>().expect("double bits") as u64))
            }
            Type::Object { .. } => match tok.as_str() {
                "null" => Value::Ref(JRef::NULL),
                "obj" => dummy_obj(m),
                other => panic!("unexpected object token {other:?}"),
            },
            Type::Array { .. } => {
                if tok == "null" {
                    Value::Ref(JRef::NULL)
                } else {
                    int_array(m, tok)
                }
            }
            Type::Void => panic!("void parameter"),
        })
        .collect()
}

fn fmt_result(v: &Value) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::Long(l) => l.to_string(),
        Value::Float(f) => (f.to_bits() as i32).to_string(),
        Value::Double(d) => (d.to_bits() as i64).to_string(),
        other => panic!("unexpected result value {other:?}"),
    }
}

fn run_row(machine: &mut Machine, class: &str, method: &str, desc: &str, args: &[Value]) -> String {
    let out = machine
        .invoke_static(class, method, desc, args)
        .unwrap_or_else(|e| panic!("{class}.{method}{desc}: {e}"));
    fmt_result(out.as_ref().expect("method returns a value"))
}

#[test]
fn golden_execution_table() {
    let expected = expected_table();
    let mut machine = fixture_machine();
    register_demo_natives(&mut machine);
    common::register_jdk_stub_natives(&mut machine);
    common::register_try_natives(&mut machine);
    common::install_corelib(&mut machine);
    bdj_corelib::install(&mut machine);
    // Some rows need a file system. The Jar rows read `fixtures/jarbytes/00001.jar`, placed at the
    // same path `Expected.java` uses.
    let vfs = std::sync::Arc::new(bdj_vm::MemoryVfs::new());
    vfs.insert(
        "/tmp/bodyjar-jar-test/00001.jar",
        include_bytes!("fixtures/jarbytes/00001.jar").to_vec(),
    );
    machine.set_vfs(vfs);

    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut rows = 0usize;

    for (key, wants) in &expected {
        let mut parts = key.splitn(2, ' ');
        let head = parts.next().unwrap();
        let argpart = parts.next().unwrap_or("-");
        let (class_file, method) = head.split_once('.').expect("Class.method head");
        let is_init_order = matches!(
            (class_file, method, argpart),
            ("SubA", "aView", "-") | ("Super", "superView", "-") | ("SubB", "bView", "-")
        );
        // `Super.superView` is listed twice on purpose, before and after `SubB.<clinit>`.
        assert!(
            is_init_order || wants.len() == 1,
            "row {key:?} must be unique"
        );
        if is_init_order {
            continue;
        }
        let want = &wants[0];
        match (class_file, method) {
            ("Flow", "sortHash.mutated") => continue,
            ("NativeStub", "callAdd") => continue,
            ("Strings", _) if STRING_ROW_METHODS.contains(&method) => {
                used.insert(key.clone());
                rows += 1;
                continue;
            }
            ("Strings", m) if common::STRING_METHODS.contains(&m) => {
                used.insert(key.clone());
                continue;
            }
            _ => {}
        }
        let class = match class_file {
            "Calc" | "Flow" | "NativeStub" | "Hier" | "Hide" | "Arr" | "Try" | "Strings"
            | "Throwy" | "Lang" | "Colls" | "Maps" | "Io" | "Jar" => format!("exec/{class_file}"),
            "Super" | "SubA" | "SubB" => format!("exec/{class_file}"),
            "Bench" => format!("bench/{class_file}"),
            other => panic!("unknown class {other:?} in row {key:?}"),
        };
        let desc = desc_of(&class, method);
        let tokens: Vec<String> = if argpart == "-" {
            Vec::new()
        } else {
            argpart.split(' ').map(str::to_string).collect()
        };
        let args = args_from_key(&mut machine, desc, &tokens);
        if FAULT_NAMES.contains(&want.as_str()) {
            let err = machine
                .invoke_static(&class, method, desc, &args)
                .expect_err("row {key:?}: expected a fault");
            let got = fault_simple_name(&err)
                .unwrap_or_else(|| panic!("row {key:?}: unmapped fault: {err:?}"));
            assert_eq!(&got, want, "row {key:?}: JVM fault vs interpreter fault");
        } else {
            let got = run_row(&mut machine, &class, method, desc, &args);
            // The sign of a computed NaN is the CPU's choice.
            let both_nan = method == "floatBits"
                && [&got, want].iter().all(|bits| {
                    bits.parse::<i32>().is_ok_and(|b| f32::from_bits(b as u32).is_nan())
                });
            assert!(
                both_nan || got == *want,
                "row {key:?}: JVM said {want}, interpreter said {got}"
            );
        }
        used.insert(key.clone());
        rows += 1;
    }

    // One machine and a fixed call order: each result encodes which `<clinit>`s ran.
    let order: [(&str, &str, &str); 4] = [
        ("exec/SubA", "aView", "()I"),
        ("exec/Super", "superView", "()I"),
        ("exec/SubB", "bView", "()I"),
        ("exec/Super", "superView", "()I"),
    ];
    let mut seq_idx: std::collections::BTreeMap<String, usize> = Default::default();
    for (class, method, desc) in order {
        let class_short = class.rsplit('/').next().unwrap();
        let key = format!("{class_short}.{method} -");
        let vals = expected.get(&key).unwrap_or_else(|| panic!("missing row {key:?}"));
        let i = seq_idx.entry(key.clone()).or_insert(0);
        let want = &vals[*i];
        *i += 1;
        let got = run_row(&mut machine, class, method, desc, &[]);
        assert_eq!(&got, want, "class-init order row {key:?} #{i}");
        used.insert(key);
        rows += 1;
    }

    {
        let key = expected
            .keys()
            .find(|k| k.starts_with("Flow.sortHash.mutated"))
            .expect("mutated row")
            .clone();
        let want_arr = key.split(' ').nth(1).expect("array token").to_string();
        let want_len: i32 = expected[&key][0].parse().expect("length");
        let arr = int_array(&mut machine, &want_arr);
        let _hash = machine
            .invoke_static("exec/Flow", "sortHash", "([I)I", std::slice::from_ref(&arr))
            .expect("sortHash");
        let got_items: Vec<i32> = match arr {
            Value::Ref(obj) => {
                let len = machine.arr_len_of(obj).expect("array len") as usize;
                (0..len)
                    .map(|i| machine.prim_word(obj, i as i32).expect("load") as i32)
                    .collect()
            }
            _ => panic!("not a reference"),
        };
        assert_eq!(got_items.len() as i32, want_len, "sorted length");
        assert!(
            got_items.windows(2).all(|w| w[0] <= w[1]),
            "not sorted: {got_items:?}"
        );
        assert_eq!(
            format!("[{}]", got_items.iter().map(i32::to_string).collect::<Vec<_>>().join(",")),
            want_arr,
            "sorted contents"
        );
        used.insert(key);
        rows += 1;
    }

    for (a, b) in [(3i32, 4i32), (1_000_000_000, 1_000_000_000)] {
        let key = format!("NativeStub.callAdd {a} {b}");
        let want = expected[&key][0].clone();
        let got =
            run_row(&mut machine, "exec/NativeHost", "callAdd", "(II)I", &[Value::Int(a), Value::Int(b)]);
        assert_eq!(got, want, "row {key:?}");
        used.insert(key);
        rows += 1;
    }

    {
        let key = "Try.mirrorNativeThrow -";
        let want = expected[key][0].clone();
        let got = run_row(&mut machine, "exec/TryNative", "nativeThrow", "()I", &[]);
        assert_eq!(got, want, "row {key:?} (native variant)");
    }

    {
        let err = machine
            .invoke_static("exec/Try", "uncaught", "()I", &[])
            .expect_err("uncaught must escape");
        match &err {
            VmError::Thrown(t) => {
                assert_eq!(t.class_name, "exec/Try$Exc", "row {err:?}");
                assert_eq!(t.simple_name(), "Exc");
            }
            other => panic!("uncaught: {other:?}"),
        }
        let got = run_row(&mut machine, "exec/Try", "basic", "()I", &[]);
        assert_eq!(got, "1", "the machine must survive an uncaught exception");
    }

    {
        let err = machine
            .invoke_static("exec/Try", "traceProbe", "()I", &[])
            .expect_err("traceProbe must escape");
        match &err {
            VmError::Thrown(t) => {
                assert_eq!(t.trace.len(), 2, "trace: {:?}", t.trace);
                assert_eq!(t.trace[0].class, "exec/Try");
                assert_eq!(t.trace[0].method, "traceLeaf");
                assert_eq!(t.trace[1].class, "exec/Try");
                assert_eq!(t.trace[1].method, "traceProbe");
            }
            other => panic!("traceProbe: {other:?}"),
        }
    }

    assert!(rows >= 100, "expected ~110 rows, ran {rows}");
    let unused: Vec<&String> = expected.keys().filter(|k| !used.contains(*k)).collect();
    assert!(
        unused.is_empty(),
        "expected.txt rows never exercised: {unused:?}"
    );
}

#[test]
fn native_roundtrip_and_missing_native() {
    // The count is the 4 demo natives plus the 8 `Object` natives `Machine::new` registers.
    let expected = expected_table();
    let mut machine = fixture_machine();
    register_demo_natives(&mut machine);
    assert_eq!(machine.native_count(), 12);

    let rows: [(&str, &str, Vec<Value>, &str); 8] = [
        ("addII", "(II)I", vec![Value::Int(3), Value::Int(4)], "NativeStub.addII 3 4"),
        (
            "addII",
            "(II)I",
            vec![Value::Int(i32::MAX), Value::Int(1)],
            "NativeStub.addII 2147483647 1",
        ),
        (
            "addII",
            "(II)I",
            vec![Value::Int(i32::MIN), Value::Int(-1)],
            "NativeStub.addII -2147483648 -1",
        ),
        (
            "addFF",
            "(FF)F",
            vec![
                Value::Float(f32::from_bits(1069547520)),
                Value::Float(f32::from_bits((-1072693248i32) as u32)),
            ],
            "NativeStub.addFF 1069547520 -1072693248",
        ),
        (
            "addFF",
            "(FF)F",
            vec![Value::Float(f32::from_bits(i32::MIN as u32)), Value::Float(0.0)],
            "NativeStub.addFF -2147483648 0",
        ),
        (
            "bitsToFloat",
            "(I)I",
            vec![Value::Int(0x40490fdbu32 as i32)],
            "NativeStub.bitsToFloat 1078530011",
        ),
        (
            "roundtripLongs",
            "(JJ)J",
            vec![Value::Long(3), Value::Long(4)],
            "NativeStub.roundtripLongs 3 4",
        ),
        (
            "roundtripLongs",
            "(JJ)J",
            vec![Value::Long(i64::MIN), Value::Long(5)],
            "NativeStub.roundtripLongs -9223372036854775808 5",
        ),
    ];
    for (name, desc, args, key) in rows {
        let want = expected[key][0].clone();
        let out = machine
            .invoke_static("exec/NativeHost", name, desc, &args)
            .unwrap_or_else(|e| panic!("{name}{desc}: {e}"));
        assert_eq!(fmt_result(out.as_ref().expect("value")), want, "row {key:?}");
    }

    let mut bare = fixture_machine();
    let err = bare
        .invoke_static("exec/NativeHost", "addII", "(II)I", &[Value::Int(1), Value::Int(2)])
        .expect_err("native not registered");
    assert!(
        matches!(err, bdj_vm::VmError::Java(JavaFault::UnsatisfiedLinkError { .. })),
        "{err:?}"
    );
}
