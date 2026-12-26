//! Parser and writer tests over real class files, compiled by `tests/golden/gen.sh`.

use std::fs;
use std::path::PathBuf;

use bdj_classfile::{parse, write, Error};

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn golden_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(golden_dir())
        .expect("tests/golden exists")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "class"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no golden .class files found");
    files
}

#[test]
fn golden_parse_and_byte_exact_roundtrip() {
    for path in golden_files() {
        let bytes = fs::read(&path).expect("read golden");
        let name = path.file_name().unwrap().to_string_lossy();
        let cf = parse(&bytes).unwrap_or_else(|e| panic!("{name}: parse failed: {e}"));
        assert!(
            (45..=52).contains(&cf.major_version()),
            "{name}: major {} outside 45..=52",
            cf.major_version()
        );
        let out = write(&cf);
        assert_eq!(out, bytes, "{name}: writer did not reproduce input bytes");
    }
}

#[test]
fn golden_model_roundtrip() {
    for path in golden_files() {
        let bytes = fs::read(&path).expect("read golden");
        let name = path.file_name().unwrap().to_string_lossy();
        let a = parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let b = parse(&write(&a)).unwrap_or_else(|e| panic!("{name}: re-parse {e}"));
        assert_eq!(a, b, "{name}: model differs after round-trip");
    }
}

#[test]
fn golden_feature_coverage() {
    let read = |name: &str| {
        let bytes = fs::read(golden_dir().join(name)).expect(name);
        parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"))
    };

    let fields = read("Fields.class");
    let long_const = fields.constant_pool().iter().find(|(_, c)| {
        matches!(c, bdj_classfile::Constant::Long(_))
    });
    assert!(long_const.is_some(), "no Long constant in Fields");
    let f = fields.field("LONG_CONST").expect("LONG_CONST field");
    assert!(matches!(
        f.attributes()[0].value(),
        bdj_classfile::AttributeValue::ConstantValue { .. }
    ));
    assert_eq!(*f.field_type(), bdj_classfile::descriptor::Type::Long);

    let cf = read("ControlFlow.class");
    let m = cf.method("tryCatch", "()I").expect("tryCatch");
    let code = m
        .attributes()
        .iter()
        .find_map(|a| match a.value() {
            bdj_classfile::AttributeValue::Code(c) => Some(c),
            _ => None,
        })
        .expect("Code attribute");
    assert!(
        !code.exception_table().is_empty(),
        "tryCatch has no exception table"
    );
    assert!(code
        .attributes()
        .iter()
        .any(|a| matches!(a.value(), bdj_classfile::AttributeValue::StackMapTable(_))));

    let cf = read("Exceptions.class");
    let m = cf.method("throwsDeclared", "(I)V").expect("throwsDeclared");
    assert!(m.attributes().iter().any(|a| matches!(
        a.value(),
        bdj_classfile::AttributeValue::Exceptions(_)
    )));

    let anon = read("Outer$1.class");
    assert_eq!(anon.interfaces(), &[anon.constant_pool().iter().find_map(|(i, c)| {
        match c {
            bdj_classfile::Constant::Class { name_index }
                if anon.constant_pool().utf8(*name_index) == Some("java/lang/Runnable") =>
                Some(i),
            _ => None,
        }
    }).expect("Runnable interface")]);

    let cf = read("Gen.class");
    assert!(cf.attributes().iter().any(|a| matches!(
        a.value(),
        bdj_classfile::AttributeValue::Signature { .. }
    )));
    let m = cf.method("convert", "(Ljava/util/List;)Ljava/util/List;").expect("convert");
    assert!(m.attributes().iter().any(|a| matches!(
        a.value(),
        bdj_classfile::AttributeValue::Signature { .. }
    )));

    let cf = read("Lambdas.class");
    assert!(cf.methods().iter().any(|m| m.attributes().iter().any(|a| {
        matches!(a.value(), bdj_classfile::AttributeValue::Code(code) if
            code.attributes().iter().any(|inner| matches!(
                inner.value(),
                bdj_classfile::AttributeValue::StackMapTable(_)
            ))
        )
    })));
    let mut calls = 0;
    for (_, c) in cf.constant_pool().iter() {
        if let bdj_classfile::Constant::InvokeDynamic { name_and_type_index, .. } = c {
            assert!(cf.constant_pool().name_and_type_name(*name_and_type_index).is_some(), "{c:?}");
            calls += 1;
        }
    }
    assert!(calls > 1, "Lambdas has no InvokeDynamic constants");

    let cf = read("Outer.class");
    assert!(cf.attributes().iter().any(|a| matches!(
        a.value(),
        bdj_classfile::AttributeValue::InnerClasses(_)
    )));
    let nested = read("Outer$StaticNested.class");
    assert!(nested
        .constant_pool()
        .class_name(nested.this_class())
        .is_some_and(|n| n == "Outer$StaticNested"));

    let sw = read("EnumSwitch$1.class");
    assert!(sw.constant_pool().iter().any(|(_, c)| {
        matches!(c, bdj_classfile::Constant::Utf8(s) if s.contains("$SwitchMap"))
    }));

    let cf = read("Annotated.class");
    assert!(cf.attributes().iter().any(|a| matches!(
        a.value(),
        bdj_classfile::AttributeValue::RuntimeVisibleAnnotations(_)
    )));
    let marker = read("Marker.class");
    assert!(marker.methods().iter().any(|m| m
        .attributes()
        .iter()
        .any(|a| matches!(
            a.value(),
            bdj_classfile::AttributeValue::AnnotationDefault { .. }
        ))));
    let m = cf.method("m", "(Ljava/lang/String;)V").expect("m");
    assert!(m.attributes().iter().any(|a| matches!(
        a.value(),
        bdj_classfile::AttributeValue::MethodParameters(_)
    )));

    let cf = read("TypeAnno.class");
    assert!(cf.methods().iter().any(|m| m
        .attributes()
        .iter()
        .any(|a| matches!(
            a.value(),
            bdj_classfile::AttributeValue::RuntimeVisibleTypeAnnotations(_)
        ))));
}

/// Only the version field is changed; the rest of the file stays Java 8 output.
#[test]
fn synthetic_old_versions_parse() {
    let bytes = fs::read(golden_dir().join("ControlFlow.class")).expect("read golden");
    for major in 45u16..=51 {
        let mut synthetic = bytes.clone();
        synthetic[6..8].copy_from_slice(&major.to_be_bytes());
        let cf = parse(&synthetic)
            .unwrap_or_else(|e| panic!("major {major}: {e}"));
        assert_eq!(cf.major_version(), major);
        assert_eq!(write(&cf), synthetic);
    }
}

#[test]
fn rejects_out_of_range_versions() {
    let bytes = fs::read(golden_dir().join("ControlFlow.class")).expect("read golden");
    for major in [0u16, 44, 53, 60, u16::MAX] {
        let mut synthetic = bytes.clone();
        synthetic[6..8].copy_from_slice(&major.to_be_bytes());
        assert_eq!(
            parse(&synthetic),
            Err(Error::UnsupportedVersion { minor: 0, major }),
            "major {major} should be rejected"
        );
    }
}

#[test]
fn rejects_bad_magic() {
    let mut bytes = fs::read(golden_dir().join("Color.class")).expect("read golden");
    bytes[0] = 0xCB;
    assert_eq!(parse(&bytes), Err(Error::BadMagic));
}

#[test]
fn rejects_truncation() {
    let bytes = fs::read(golden_dir().join("Gen.class")).expect("read golden");
    for cut in [0usize, 1, 4, 7, 8, bytes.len() / 2, bytes.len() - 1] {
        let truncated = &bytes[..cut];
        let _ = parse(truncated); // must not panic
    }
    assert!(parse(&bytes[..8]).is_err());
}

/// Parsing a damaged file, and rewriting it if it parsed, must not panic.
#[test]
fn bitflip_robustness() {
    // A fixed seed, so failures reproduce.
    let mut state = 0x9E3779B97F4A7C15u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };

    let mut flips_total = 0u64;
    for path in golden_files() {
        let base = fs::read(&path).expect("read golden");
        let rounds = (base.len() / 64).max(4);
        for _ in 0..rounds {
            let mut bytes = base.clone();
            for _ in 0..3 {
                let pos = (next() % bytes.len() as u64) as usize;
                let bit = (next() % 8) as u32;
                bytes[pos] ^= 1 << bit;
            }
            flips_total += 3;
            if let Ok(cf) = parse(&bytes) {
                let out = write(&cf);
                let _ = parse(&out);
                let _ = format!("{cf:?}");
            }
        }
        for pos in 0..32.min(base.len()) {
            for bit in 0..8 {
                let mut bytes = base.clone();
                bytes[pos] ^= 1 << bit;
                flips_total += 1;
                if let Ok(cf) = parse(&bytes) {
                    let out = write(&cf);
                    let _ = parse(&out);
                }
            }
        }
    }
    assert!(flips_total > 1000, "expected a meaningful flip corpus");
}
