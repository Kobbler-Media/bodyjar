//! Parser tests over hand-built class files, for cases that real compiler output does not cover.

use bdj_classfile::{parse, write, Error};

fn u2(v: u16) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

fn u4(v: u32) -> Vec<u8> {
    v.to_be_bytes().to_vec()
}

fn utf8(raw: &[u8]) -> Vec<u8> {
    let mut v = vec![1u8];
    v.extend_from_slice(&u2(raw.len() as u16));
    v.extend_from_slice(raw);
    v
}

fn attribute(name_index: u16, payload: &[u8]) -> Vec<u8> {
    let mut v = u2(name_index);
    v.extend_from_slice(&u4(payload.len() as u32));
    v.extend_from_slice(payload);
    v
}

/// A version 52 class with the given constant pool, methods and class attributes.
fn class_file(pool: &[Vec<u8>], methods: &[Vec<u8>], class_attrs: &[Vec<u8>]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
    b.extend_from_slice(&[0x00, 0x00, 0x00, 0x34]); // minor 0, major 52
    b.extend_from_slice(&u2(1 + pool.len() as u16));
    for e in pool {
        b.extend_from_slice(e);
    }
    b.extend_from_slice(&u2(0x0021)); // access_flags: public
    b.extend_from_slice(&u2(0)); // this_class (not checked by the parser)
    b.extend_from_slice(&u2(0)); // super_class
    b.extend_from_slice(&u2(0)); // interfaces_count
    b.extend_from_slice(&u2(0)); // fields_count
    b.extend_from_slice(&u2(methods.len() as u16));
    for m in methods {
        b.extend_from_slice(m);
    }
    b.extend_from_slice(&u2(class_attrs.len() as u16));
    for a in class_attrs {
        b.extend_from_slice(a);
    }
    b
}

/// An annotation whose value is `depth` nested arrays around one byte constant.
fn deep_annotation_payload(depth: usize) -> Vec<u8> {
    let mut payload = u2(1); // num_annotations
    payload.extend_from_slice(&u2(1)); // annotation type_name_index
    payload.extend_from_slice(&u2(1)); // num_element_values
    payload.extend_from_slice(&u2(1)); // element_name_index
    for _ in 0..depth {
        payload.push(b'[');
        payload.extend_from_slice(&u2(1));
    }
    payload.push(b'B');
    payload.extend_from_slice(&u2(1));
    payload
}

#[test]
fn annotation_nesting_is_depth_limited() {
    let pool = [utf8(b"RuntimeVisibleAnnotations")];

    // N arrays around a constant are N + 1 levels of values.
    let ok = class_file(&pool, &[], &[attribute(1, &deep_annotation_payload(31))]);
    assert!(parse(&ok).is_ok(), "32 levels must parse");

    let over = class_file(&pool, &[], &[attribute(1, &deep_annotation_payload(32))]);
    assert_eq!(
        parse(&over),
        Err(Error::Structural {
            what: "annotation element_value nesting depth"
        }),
        "33 levels must be rejected"
    );

    let huge = class_file(&pool, &[], &[attribute(1, &deep_annotation_payload(10_000))]);
    assert!(
        parse(&huge).is_err(),
        "depth 10000 must error, not crash the process"
    );
}

#[test]
fn known_attribute_under_consumption_falls_back_to_unknown() {
    let name = utf8(b"LineNumberTable");
    // One entry and one stray byte.
    let mut payload = u2(1);
    payload.extend_from_slice(&u2(2)); // start_pc
    payload.extend_from_slice(&u2(7)); // line_number
    payload.push(0xFF);

    let bytes = class_file(&[name], &[], &[attribute(1, &payload)]);
    let cf = parse(&bytes).expect("under-consumption must not fail the parse");
    assert_eq!(cf.attributes().len(), 1);
    match cf.attributes()[0].value() {
        bdj_classfile::AttributeValue::Unknown(raw) => {
            assert_eq!(raw, &payload, "raw payload must be preserved");
        }
        other => panic!("expected Unknown fallback, got {other:?}"),
    }
    assert_eq!(cf.attributes()[0].name_index(), 1);
    assert_eq!(write(&cf), bytes, "round-trip must be byte-exact");
}

#[test]
fn modified_utf8_decodes_and_round_trips() {
    // "a\0b"
    let nul_entry = utf8(&[b'a', 0xC0, 0x80, b'b']);
    // U+1F600
    let emoji_entry = utf8(&[0xED, 0xA0, 0xBD, 0xED, 0xB8, 0x80]);

    let bytes = class_file(&[nul_entry, emoji_entry], &[], &[]);
    let cf = parse(&bytes).expect("modified UTF-8 must parse");
    assert_eq!(cf.constant_pool().utf8(1), Some("a\0b"));
    assert_eq!(cf.constant_pool().utf8(2), Some("\u{1F600}"));

    let out = write(&cf);
    assert_eq!(out, bytes, "modified UTF-8 must round-trip byte-for-byte");
    let cf2 = parse(&out).expect("re-parse");
    assert_eq!(cf.constant_pool(), cf2.constant_pool());
}

#[test]
fn surrogates_without_a_partner_are_kept() {
    let cases: [(&[u8], &[u16]); 4] = [
        (&[0xED, 0xA0, 0x89], &[0xD809]),
        (&[0xED, 0xB8, 0x80, b'a'], &[0xDE00, 0x61]),
        (&[0xED, 0xA0, 0xBD, 0xC0, 0x80], &[0xD83D, 0]),
        (&[0xED, 0xB8, 0x80, 0xED, 0xA0, 0xBD, 0xC3, 0xA9], &[0xDE00, 0xD83D, 0xE9]),
    ];
    for (raw, units) in cases {
        let bytes = class_file(&[utf8(raw)], &[], &[]);
        let cf = parse(&bytes).unwrap();
        assert_eq!((cf.constant_pool().utf16(1).as_deref(), cf.constant_pool().utf8(1)), (Some(units), None));
        assert_eq!(write(&cf), bytes);
    }
}

#[test]
fn invalid_utf8_still_rejected() {
    let bad: &[&[u8]] = &[
        &[0xC0, 0x81], // overlong NUL form
        &[0xC0, 0xAF], // overlong '/'
        &[0xC3], // truncated 2-byte sequence
        &[0xE0, 0x80, 0xAF], // overlong 3-byte form
        &[0xE0, 0x9F, 0x41], // bad continuation byte
        &[0xC1, 0x81], // overlong 'A'
        &[0xF0, 0x9F, 0x98, 0x80], // 4-byte strict UTF-8 (forbidden here)
        &[0xF5, 0x80, 0x80, 0x80], // beyond U+10FFFF
        &[0x80], // stray continuation byte
    ];
    for raw in bad {
        let bytes = class_file(&[utf8(raw)], &[], &[]);
        assert_eq!(
            parse(&bytes),
            Err(Error::InvalidUtf8 { index: 1 }),
            "{raw:02X?} must be rejected"
        );
    }
}

#[test]
fn stack_map_frame_types_247_and_251() {
    // Constant pool: 1 is "Code", 2 is "()V", 3 is "StackMapTable".
    let pool = vec![utf8(b"Code"), utf8(b"()V"), utf8(b"StackMapTable")];

    // Frame 247 has a delta and one stack item, frame 251 only a delta.
    let mut smt = u2(2); // number_of_frames
    smt.push(247);
    smt.extend_from_slice(&u2(5)); // offset_delta
    smt.push(1); // verification_type: INTEGER
    smt.push(251);
    smt.extend_from_slice(&u2(3)); // offset_delta

    let mut code = u2(1); // max_stack
    code.extend_from_slice(&u2(1)); // max_locals
    code.extend_from_slice(&u4(0)); // code_length
    code.extend_from_slice(&u2(0)); // exception_table_length
    code.extend_from_slice(&u2(1)); // attributes_count
    code.extend_from_slice(&attribute(3, &smt));

    let mut method = u2(0x0001);
    method.extend_from_slice(&u2(2)); // name_index (any Utf8 works)
    method.extend_from_slice(&u2(2)); // descriptor_index
    method.extend_from_slice(&u2(1));
    method.extend_from_slice(&attribute(1, &code));

    let bytes = class_file(&pool, &[method], &[]);
    let cf = parse(&bytes).expect("synthetic SMT class");
    let m = cf.methods().first().expect("method");
    let code = m
        .attributes()
        .iter()
        .find_map(|a| match a.value() {
            bdj_classfile::AttributeValue::Code(c) => Some(c),
            _ => None,
        })
        .expect("Code attribute");
    let smt = code
        .attributes()
        .iter()
        .find_map(|a| match a.value() {
            bdj_classfile::AttributeValue::StackMapTable(t) => Some(t),
            _ => None,
        })
        .expect("StackMapTable attribute");
    let frames = smt.frames();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0].frame_type(), 247);
    assert_eq!(frames[0].offset_delta(), 5);
    assert!(frames[0].locals().is_empty());
    assert_eq!(frames[0].stack(), &[bdj_classfile::VerificationType::Integer]);
    assert_eq!(frames[1].frame_type(), 251);
    assert_eq!(frames[1].offset_delta(), 3);
    assert!(frames[1].locals().is_empty());
    assert!(frames[1].stack().is_empty());
    assert_eq!(write(&cf), bytes);
}

#[test]
fn exception_table_range_checks() {
    // Constant pool: 1 is "Code", 2 is "()V".
    let pool = vec![utf8(b"Code"), utf8(b"()V")];

    let method_with_row = |start: u16, end: u16, catch_type: u16| {
        let mut code = u2(1); // max_stack
        code.extend_from_slice(&u2(1)); // max_locals
        code.extend_from_slice(&u4(2)); // code_length
        code.extend_from_slice(&[0x2A, 0xB1]); // aload_0, return
        code.extend_from_slice(&u2(1)); // exception_table_length
        code.extend_from_slice(&u2(start));
        code.extend_from_slice(&u2(end));
        code.extend_from_slice(&u2(0)); // handler_pc
        code.extend_from_slice(&u2(catch_type));
        code.extend_from_slice(&u2(0)); // no code attributes
        let attr = attribute(1, &code);
        let mut m = u2(0x0001);
        m.extend_from_slice(&u2(2));
        m.extend_from_slice(&u2(2));
        m.extend_from_slice(&u2(1));
        m.extend_from_slice(&attr);
        m
    };

    let ok = class_file(&pool, &[method_with_row(0, 2, 0)], &[]);
    assert!(parse(&ok).is_ok());

    let bad = class_file(&pool, &[method_with_row(1, 0, 0)], &[]);
    assert!(parse(&bad).is_err(), "start_pc > end_pc must be rejected");

    let bad = class_file(&pool, &[method_with_row(0, 3, 0)], &[]);
    assert!(parse(&bad).is_err(), "end_pc > code_length must be rejected");

    let bad = class_file(&pool, &[method_with_row(0, 2, 99)], &[]);
    assert!(parse(&bad).is_err(), "dangling catch_type must be rejected");
}

#[test]
fn trailing_bytes_are_dropped_by_roundtrip() {
    let bytes = class_file(&[utf8(b"Code")], &[], &[]);
    let mut with_garbage = bytes.clone();
    with_garbage.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
    let cf = parse(&with_garbage).expect("trailing bytes must not fail the parse");
    assert_eq!(write(&cf), bytes, "writer drops trailing bytes");
}