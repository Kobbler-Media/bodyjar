//! Classes with little behaviour must answer what the reference answers or throw, never something
//! plausible but wrong. The reference is the JDK for `java.*` and libbluray's Java tree for the
//! rest.

use std::sync::Arc;

use bdj_platform::harness::Harness;
use bdj_vm::mem::JRef;
use bdj_vm::resolve::ClassEntry;
use bdj_vm::{JavaFault, Value, VmError};

fn world() -> Harness {
    Harness::new(vec![])
}

fn entry(h: &mut Harness, name: &str) -> Arc<ClassEntry> {
    h.machine
        .load_class(name)
        .unwrap_or_else(|e| panic!("load {name}: {e}"))
}

/// An instance whose constructor has not run.
fn alloc(h: &mut Harness, class: &str) -> JRef {
    let e = entry(h, class);
    let l = h
        .machine
        .instance_layout(&e)
        .unwrap_or_else(|e| panic!("layout {class}: {e}"));
    h.machine
        .alloc_instance_obj(&e, &l)
        .unwrap_or_else(|e| panic!("alloc {class}: {e}"))
}

fn s(h: &mut Harness, text: &str) -> Value {
    Value::Ref(h.machine.new_string_obj(text).expect("string object"))
}

fn ref_of(v: Value) -> JRef {
    match v {
        Value::Ref(r) => r,
        other => panic!("expected a reference, got {other:?}"),
    }
}

fn string_result(h: &mut Harness, obj: JRef, name: &str, desc: &str) -> Option<String> {
    let v = h
        .machine
        .call_method(obj, name, desc, &[])
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    match v {
        Value::Ref(r) if !r.is_null() => {
            let units = h.machine.str_units_of(r).expect("string content");
            Some(bdj_vm::objects::str_from_utf16(&units))
        }
        _ => None,
    }
}

fn str_of(h: &Harness, v: Value) -> Option<String> {
    match v {
        Value::Ref(r) if !r.is_null() => {
            let units = h.machine.str_units_of(r).expect("string content");
            Some(bdj_vm::objects::str_from_utf16(&units))
        }
        _ => None,
    }
}

/// Runs a constructor. `call_method` reports a clean return from a void method as an error, which
/// is success here.
fn ctor(h: &mut Harness, obj: JRef, desc: &str, args: &[Value]) -> Result<(), VmError> {
    match h.machine.call_method(obj, "<init>", desc, args) {
        Ok(_) => Ok(()),
        Err(VmError::Java(JavaFault::IncompatibleClassChangeError { ref what }))
            if what.ends_with("returned void") => Ok(()),
        Err(e) => Err(e),
    }
}

fn fault_of<T>(r: &Result<T, VmError>) -> Option<&str> {
    match r {
        Err(VmError::Java(f)) => f.java_class(),
        Err(VmError::Thrown(t)) => Some(&t.class_name),
        Err(_) => Some("?"),
        Ok(_) => None,
    }
}

// The expected values come from `Stk.java` in tests/fixtures/stub-fidelity, run on JDK 27.

/// `(label, input, delimiters, tokens)`; no delimiters selects the one-argument constructor.
const STK_WALKS: &[(&str, Option<&str>, Option<&str>, &str)] = &[
    ("default-multi", Some("a bb\tccc\ndddd"), None, "[a][bb][ccc][dddd]"),
    ("pad", Some("  a  b  "), None, "[a][b]"),
    ("empty-str", Some(""), None, "<none>"),
    ("custom", Some("a-b_c"), Some("-_"), "[a][b][c]"),
    ("space-not-delims", Some("a b"), Some(","), "[a b]"),
    ("empty-delim", Some("a,b"), Some(""), "[a,b]"),
    ("consecutive", Some("a,,bb"), Some(","), "[a][bb]"),
    ("trailing", Some("a,"), Some(","), "[a]"),
    ("leading", Some(",a"), Some(","), "[a]"),
    ("all-delims", Some(",,,"), Some(","), "<none>"),
];

#[test]
fn string_tokenizer_walks_match_jdk_27() {
    let mut h = world();
    for (label, input, delims, want) in STK_WALKS {
        let input = input.expect("input");
        let obj = alloc(&mut h, "java/util/StringTokenizer");
        let input_v = s(&mut h, input);
        let (desc, args) = match delims {
            Some(d) => {
                let d_v = s(&mut h, d);
                ("(Ljava/lang/String;Ljava/lang/String;)V", vec![input_v, d_v])
            }
            None => ("(Ljava/lang/String;)V", vec![input_v]),
        };
        ctor(&mut h, obj, desc, &args)
            .unwrap_or_else(|e| panic!("{label}: ctor {e}"));
        let mut got = String::new();
        loop {
            let more = h
                .machine
                .call_method(obj, "hasMoreTokens", "()Z", &[])
                .unwrap_or_else(|e| panic!("{label}: hasMoreTokens {e}"));
            if !matches!(more, Value::Int(1)) {
                break;
            }
            let tok = h
                .machine
                .call_method(obj, "nextToken", "()Ljava/lang/String;", &[])
                .unwrap_or_else(|e| panic!("{label}: nextToken {e}"));
            got.push('[');
            got.push_str(&str_of(&h, tok).expect("a token is a String"));
            got.push(']');
        }
        if got.is_empty() {
            got = "<none>".to_string();
        }
        assert_eq!(&got, want, "JDK 27 row `{label}`");
    }
}

#[test]
fn string_tokenizer_null_delims_faults_at_the_walk_not_the_ctor() {
    // The JDK accepts null delimiters in the constructor and throws when they are first used.
    let mut h = world();
    let obj = alloc(&mut h, "java/util/StringTokenizer");
    let input = s(&mut h, "a,b");
    ctor(&mut h, obj, "(Ljava/lang/String;Ljava/lang/String;)V",
        &[input, Value::Ref(JRef::NULL)],
    )
    .unwrap_or_else(|e| panic!("null-delims ctor must not fault: {e}"));
    for (name, desc) in [
        ("hasMoreTokens", "()Z"),
        ("nextToken", "()Ljava/lang/String;"),
        ("countTokens", "()I"),
    ] {
        let r = h.machine.call_method(obj, name, desc, &[]);
        assert_eq!(
            fault_of(&r),
            Some("java/lang/NullPointerException"),
            "{name} on a null delimiter set"
        );
    }
    let r = h.machine.call_method(obj, "hasMoreElements", "()Z", &[]);
    assert_eq!(fault_of(&r), Some("java/lang/NullPointerException"));
}

#[test]
fn string_tokenizer_null_string_faults_at_the_ctor() {
    let mut h = world();
    let obj = alloc(&mut h, "java/util/StringTokenizer");
    let r = h
        .machine
        .call_method(obj, "<init>", "(Ljava/lang/String;)V", &[Value::Ref(JRef::NULL)]);
    assert_eq!(fault_of(&r), Some("java/lang/NullPointerException"));
}

#[test]
fn string_tokenizer_count_tokens_does_not_consume() {
    let mut h = world();
    let obj = alloc(&mut h, "java/util/StringTokenizer");
    let text = s(&mut h, "a b c");
    ctor(&mut h, obj, "(Ljava/lang/String;)V",
        &[text],
    )
    .expect("ctor");
    let count = |h: &mut Harness| match h
        .machine
        .call_method(obj, "countTokens", "()I", &[])
        .unwrap()
    {
        Value::Int(i) => i,
        other => panic!("countTokens: {other:?}"),
    };
    assert_eq!(count(&mut h), 3, "countTokens before any walk");
    assert_eq!(count(&mut h), 3, "countTokens must not consume");
    let more = h
        .machine
        .call_method(obj, "hasMoreTokens", "()Z", &[])
        .unwrap();
    assert!(matches!(more, Value::Int(1)), "hasMoreTokens survives countTokens");
    let tok = h
        .machine
        .call_method(obj, "nextToken", "()Ljava/lang/String;", &[])
        .unwrap();
    let _ = ref_of(tok);
    assert_eq!(count(&mut h), 2, "countTokens after one token");
}

#[test]
fn string_tokenizer_exhaustion_and_enumeration_aliases_match_jdk_27() {
    let mut h = world();
    let obj = alloc(&mut h, "java/util/StringTokenizer");
    let text = s(&mut h, "a b");
    ctor(&mut h, obj, "(Ljava/lang/String;)V", &[text]).expect("ctor");
    for _ in 0..2 {
        h.machine
            .call_method(obj, "nextToken", "()Ljava/lang/String;", &[])
            .expect("a token");
    }
    let more = h
        .machine
        .call_method(obj, "hasMoreTokens", "()Z", &[])
        .unwrap();
    assert!(matches!(more, Value::Int(0)), "exhausted: {more:?}");
    let count = h
        .machine
        .call_method(obj, "countTokens", "()I", &[])
        .unwrap();
    assert_eq!(count, Value::Int(0), "exhausted: {count:?}");
    let r = h
        .machine
        .call_method(obj, "nextToken", "()Ljava/lang/String;", &[]);
    assert_eq!(
        fault_of(&r),
        Some("java/util/NoSuchElementException"),
        "nextToken past exhaustion"
    );

    let obj2 = alloc(&mut h, "java/util/StringTokenizer");
    let text2 = s(&mut h, "a b");
    ctor(&mut h, obj2, "(Ljava/lang/String;)V", &[text2]).expect("ctor");
    let first = h
        .machine
        .call_method(obj2, "nextElement", "()Ljava/lang/Object;", &[])
        .expect("nextElement");
    assert_eq!(str_of(&h, first).as_deref(), Some("a"), "nextElement");
    let more = h
        .machine
        .call_method(obj2, "hasMoreTokens", "()Z", &[])
        .unwrap();
    assert!(
        matches!(more, Value::Int(1)),
        "nextElement advances the tokenizer's position: {more:?}"
    );
    let second = h
        .machine
        .call_method(obj2, "nextToken", "()Ljava/lang/String;", &[])
        .expect("nextToken");
    assert_eq!(str_of(&h, second).as_deref(), Some("b"));
    let has = h
        .machine
        .call_method(obj2, "hasMoreElements", "()Z", &[])
        .unwrap();
    assert!(
        matches!(has, Value::Int(0)),
        "nextToken advances the Enumeration's view: {has:?}"
    );
    let r = h
        .machine
        .call_method(obj2, "nextElement", "()Ljava/lang/Object;", &[]);
    assert_eq!(
        fault_of(&r),
        Some("java/util/NoSuchElementException"),
        "nextElement past exhaustion"
    );
}

#[test]
fn string_tokenizer_has_no_members_the_jdk_lacks() {
    let mut h = world();
    let obj = alloc(&mut h, "java/util/StringTokenizer");
    for (name, desc) in [
        ("<init>", "(Ljava/lang/Enumeration;)V"),
        ("<init>", "(Ljava/util/Hashtable;)V"),
        ("skipDelimiters", "()I"),
        ("clone", "()Ljava/lang/Object;"),
    ] {
        let r = h.machine.call_method(obj, name, desc, &[Value::Ref(JRef::NULL)]);
        assert!(
            fault_of(&r).is_some(),
            "{name}{desc} must fault, got {:?}",
            r.as_ref().ok()
        );
    }
}

const DVB_EVENTS: &[&str] = &[
    "org/dvb/media/SubtitleAvailableEvent",
    "org/dvb/media/SubtitleNotAvailableEvent",
    "org/dvb/media/SubtitleSelectedEvent",
    "org/dvb/media/SubtitleNotSelectedEvent",
    "org/dvb/media/VideoFormatEvent",
];

#[test]
fn dvb_media_events_carry_their_source() {
    let mut h = world();
    for class in DVB_EVENTS {
        let src = alloc(&mut h, "java/lang/Object");
        let obj = alloc(&mut h, class);
        ctor(&mut h, obj, "(Ljava/lang/Object;)V", &[Value::Ref(src)])
        .unwrap_or_else(|e| panic!("{class}: ctor {e}"));
        let got = h
            .machine
            .call_method(obj, "getSource", "()Ljava/lang/Object;", &[])
            .unwrap_or_else(|e| panic!("{class}.getSource: {e}"));
        assert_eq!(
            ref_of(got), src,
            "{class}.getSource() must answer the source it was built with"
        );
        // `EventObject` rejects a null source.
        let obj2 = alloc(&mut h, class);
        let r = h.machine.call_method(
            obj2,
            "<init>",
            "(Ljava/lang/Object;)V",
            &[Value::Ref(JRef::NULL)],
        );
        assert_eq!(
            fault_of(&r),
            Some("java/lang/IllegalArgumentException"),
            "{class}(null) must fault like EventObject"
        );
    }
}

#[test]
fn video_format_event_is_abstract() {
    let mut h = world();
    assert!(
        entry(&mut h, "org/dvb/media/VideoFormatEvent").is_abstract,
        "VideoFormatEvent must be abstract (the reference's declaration)"
    );
    for class in [
        "org/dvb/media/SubtitleAvailableEvent",
        "org/dvb/media/SubtitleNotAvailableEvent",
        "org/dvb/media/SubtitleSelectedEvent",
        "org/dvb/media/SubtitleNotSelectedEvent",
    ] {
        assert!(
            !entry(&mut h, class).is_abstract,
            "{class} is concrete in the reference"
        );
    }
}

#[test]
fn pip_status_event_carries_source_and_availability() {
    let mut h = world();
    for available in [0, 1] {
        let control = alloc(&mut h, "org/bluray/media/PiPControl");
        let obj = alloc(&mut h, "org/bluray/media/PiPStatusEvent");
        ctor(&mut h, obj, "(ZLorg/bluray/media/PiPControl;)V",
            &[Value::Int(available), Value::Ref(control)],
        )
        .expect("PiPStatusEvent ctor");
        let got = h
            .machine
            .call_method(obj, "getSource", "()Ljava/lang/Object;", &[])
            .expect("getSource");
        assert_eq!(ref_of(got), control, "getSource() must answer the PiPControl");
        let flag = h
            .machine
            .call_method(obj, "isPiPAvailable", "()Z", &[])
            .expect("isPiPAvailable");
        assert_eq!(flag, Value::Int(available), "isPiPAvailable()");
    }
}

#[test]
fn not_authorized_exception_matches_the_reference() {
    let mut h = world();
    let no_entitlement = s(&mut h, "no entitlement");
    for (desc, args) in [
        ("()V", vec![]),
        ("(Ljava/lang/String;)V", vec![no_entitlement.clone()]),
    ] {
        let obj = alloc(&mut h, "org/davic/mpeg/NotAuthorizedException");
        ctor(&mut h, obj, desc, &args)
            .unwrap_or_else(|e| panic!("ctor {desc}: {e}"));
        let got = string_result(&mut h, obj, "getMessage", "()Ljava/lang/String;");
        let want = if desc == "()V" { None } else { Some("no entitlement".to_string()) };
        assert_eq!(got, want, "getMessage() after <init>{desc}");
    }
    let obj = alloc(&mut h, "org/davic/mpeg/NotAuthorizedException");
    let ty = h
        .machine
        .call_method(obj, "getType", "()I", &[])
        .expect("getType");
    assert_eq!(
        ty,
        Value::Int(0),
        "getType() must answer the reference's POSSIBLE_UNDER_CONDITIONS"
    );
    for index in [0, 7] {
        let r = h
            .machine
            .call_method(obj, "getReason", "(I)[I", &[Value::Int(index)]);
        match r {
            Ok(Value::Ref(ref r)) => assert!(r.is_null(), "getReason({index}) is null"),
            Ok(other) => panic!("getReason({index}): {other:?}"),
            Err(e) => panic!("getReason({index}) must not fault: {e}"),
        }
    }
}

#[test]
fn exception_ctor_string_keeps_the_message() {
    let family: &[&str] = &[
        "org/davic/mpeg/NotAuthorizedException",
        "org/dvb/user/UnsupportedPreferenceException",
        "org/bluray/media/InvalidAngleException",
        "org/bluray/media/InvalidPlayListException",
        "javax/media/MediaException",
        "javax/media/NoPlayerException",
        "javax/media/IncompatibleSourceException",
        "javax/media/IncompatibleTimeBaseException",
        "javax/media/ClockStoppedException",
        "javax/media/MediaError",
        "javax/media/NotRealizedError",
        "javax/tv/locator/MalformedLocatorException",
        "javax/tv/service/SIException",
        "javax/tv/service/selection/ServiceContextException",
    ];
    for class in family {
        let mut h = world();
        let obj = alloc(&mut h, class);
        let reason = s(&mut h, "the reason");
        let _ = &reason;
        ctor(&mut h, obj, "(Ljava/lang/String;)V", &[reason])
        .unwrap_or_else(|e| panic!("{class}: ctor {e}"));
        assert_eq!(
            string_result(&mut h, obj, "getMessage", "()Ljava/lang/String;").as_deref(),
            Some("the reason"),
            "{class}.getMessage() must answer the reason the reference's `super(reason)` carries"
        );
        let obj2 = alloc(&mut h, class);
        ctor(&mut h, obj2, "()V", &[]).unwrap_or_else(|e| panic!("{class}: empty ctor {e}"));
        assert_eq!(
            string_result(&mut h, obj2, "getMessage", "()Ljava/lang/String;"),
            None,
            "{class}.getMessage() with no reason"
        );
    }
}

#[test]
fn preference_read_surface_matches_the_reference() {
    let mut h = world();
    let obj = alloc(&mut h, "org/dvb/user/Preference");
    let name = s(&mut h, "User Name");
    ctor(
        &mut h,
        obj,
        "(Ljava/lang/String;Ljava/lang/String;)V",
        &[name, Value::Ref(JRef::NULL)],
    )
    .expect("Preference ctor");
    assert_eq!(
        string_result(&mut h, obj, "getName", "()Ljava/lang/String;").as_deref(),
        Some("User Name")
    );
    let has = h
        .machine
        .call_method(obj, "hasValue", "()Z", &[])
        .expect("hasValue");
    assert_eq!(has, Value::Int(0));
    let fav = h
        .machine
        .call_method(obj, "getMostFavourite", "()Ljava/lang/String;", &[])
        .expect("getMostFavourite");
    assert!(ref_of(fav).is_null());
    let arr = h
        .machine
        .call_method(obj, "getFavourites", "()[Ljava/lang/String;", &[])
        .expect("getFavourites");
    let arr = ref_of(arr);
    assert_eq!(h.machine.arr_len_of(arr).expect("array length"), 0);
}

#[test]
fn general_preference_validates_its_name() {
    for (name, ok) in [
        ("User Name", true),
        ("User Language", true),
        ("User Language Subtitles", true),
        ("Bogus Name", false),
        ("", false),
    ] {
        let mut h = world();
        let obj = alloc(&mut h, "org/dvb/user/GeneralPreference");
        let name_v = s(&mut h, name);
        let r = ctor(&mut h, obj, "(Ljava/lang/String;)V",
            &[name_v],
        );
        match ok {
            true => {
                r.unwrap_or_else(|e| panic!("{name:?}: {e}"));
                assert_eq!(
                    string_result(&mut h, obj, "getName", "()Ljava/lang/String;").as_deref(),
                    Some(name),
                    "getName()"
                );
            }
            false => {
                assert_eq!(fault_of(&r), Some("java/lang/IllegalArgumentException"), "{name:?}");
            }
        }
    }
}

#[test]
fn properties_answer_null_for_unset_keys_and_reject_null_streams() {
    let mut h = world();
    let obj = alloc(&mut h, "java/util/Properties");
    ctor(&mut h, obj, "()V", &[]).expect("Properties ctor");
    let key = s(&mut h, "nope");
    let got = h
        .machine
        .call_method(
            obj,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            &[key],
        )
        .expect("getProperty");
    assert!(ref_of(got).is_null(), "an unset property is null");
    for (name, desc) in [
        ("load", "(Ljava/io/InputStream;)V"),
        ("store", "(Ljava/io/OutputStream;Ljava/lang/String;)V"),
    ] {
        let args = vec![Value::Ref(JRef::NULL); desc.matches('L').count()];
        let r = h.machine.call_method(obj, name, desc, &args);
        assert_eq!(fault_of(&r), Some("java/lang/NullPointerException"), "{name}{desc}");
    }
}

#[test]
fn unopened_file_descriptor_is_invalid_and_names_do_not_resolve() {
    let mut h = world();
    let fd = alloc(&mut h, "java/io/FileDescriptor");
    ctor(&mut h, fd, "()V", &[]).expect("FileDescriptor ctor");
    assert_eq!(h.machine.call_method(fd, "valid", "()Z", &[]), Ok(Value::Int(0)));
    let r = h.machine.call_method(fd, "sync", "()V", &[]);
    assert_eq!(fault_of(&r), Some("java/io/SyncFailedException"));
    let text = string_result(&mut h, fd, "toString", "()Ljava/lang/String;")
        .expect("inherited Object.toString resolves");
    assert!(
        text.starts_with("java.io.FileDescriptor@"),
        "unexpected FileDescriptor.toString: {text}"
    );
    for (name, desc) in [
        ("getByName", "(Ljava/lang/String;)Ljava/net/InetAddress;"),
        ("getAllByName", "(Ljava/lang/String;)[Ljava/net/InetAddress;"),
    ] {
        let host = s(&mut h, "example.com");
        let r = h
            .machine
            .invoke_static("java/net/InetAddress", name, desc, &[host])
            .map(|o| o.unwrap_or(Value::Ref(JRef::NULL)));
        assert_eq!(fault_of(&r), Some("java/net/UnknownHostException"), "{name}");
    }
}

#[test]
fn exit_is_refused() {
    let mut h = world();
    let r = h
        .machine
        .invoke_static("java/lang/System", "exit", "(I)V", &[Value::Int(0)])
        .map(|o| o.unwrap_or(Value::Ref(JRef::NULL)));
    assert_eq!(fault_of(&r), Some("java/lang/SecurityException"));
}
