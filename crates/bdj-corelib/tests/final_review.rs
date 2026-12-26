//! Regression tests for the core library and its I/O.

use std::sync::{Arc, Mutex};

use bdj_corelib::emitter::{ClassBuilder, ACCESS_NATIVE, ACCESS_PUBLIC};
use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, MapClassLoader, Machine, MemoryVfs, Value, VmError};

const ARRAYCOPY: &str = "(Ljava/lang/Object;ILjava/lang/Object;II)V";
const BULK_READ: &str = "([BII)I";

fn world(extra: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    for (name, bytes) in extra {
        loader.insert(name, bytes);
    }
    let mut machine = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut machine);
    machine
}

fn instance(m: &mut Machine, class: &str) -> JRef {
    let entry = m.load_class(class).unwrap_or_else(|e| panic!("{class}: {e}"));
    let layout = m.instance_layout(&entry).expect("instance layout");
    m.alloc_instance_obj(&entry, &layout).expect("instance alloc")
}

fn string(m: &mut Machine, value: &str) -> Value {
    Value::Ref(m.new_string_obj(value).expect("String alloc"))
}

fn byte_array(m: &mut Machine, bytes: &[u8]) -> JRef {
    let class = m.class_id("[B");
    let array = bdj_vm::mem::objmodel::alloc_prim_array(
        m.memory_mut(),
        class,
        bytes.len() as i32,
    )
    .expect("byte[] alloc");
    let words: Vec<i64> = bytes
        .iter()
        .map(|b| i64::from(*b as i8))
        .collect();
    m.set_prim_words(array, 0, &words).expect("byte[] init");
    array
}

fn int_array(m: &mut Machine, values: &[i32]) -> JRef {
    let class = m.class_id("[I");
    let array = bdj_vm::mem::objmodel::alloc_prim_array(
        m.memory_mut(),
        class,
        values.len() as i32,
    )
    .expect("int[] alloc");
    let words: Vec<i64> = values.iter().map(|v| i64::from(*v)).collect();
    m.set_prim_words(array, 0, &words).expect("int[] init");
    array
}

fn ref_array(m: &mut Machine, values: &[JRef]) -> JRef {
    let class = m.class_id("[Ljava/lang/Object;");
    let elem = m.class_id("java/lang/Object");
    let array = bdj_vm::mem::objmodel::alloc_ref_array(
        m.memory_mut(),
        class,
        elem,
        values.len() as i32,
    )
    .expect("Object[] alloc");
    for (i, value) in values.iter().enumerate() {
        m.set_ref_slot(array, i as u32, *value).expect("Object[] init");
    }
    array
}

fn call_int(
    m: &mut Machine,
    receiver: JRef,
    name: &str,
    descriptor: &str,
    args: &[Value],
) -> i32 {
    match m.call_method(receiver, name, descriptor, args) {
        Ok(Value::Int(value)) => value,
        other => panic!("{name}{descriptor}: expected int, got {other:?}"),
    }
}

/// `call_method` reports a completed void method as a "returned void" fault.
fn call_void(
    m: &mut Machine,
    receiver: JRef,
    name: &str,
    descriptor: &str,
    args: &[Value],
) -> Result<(), VmError> {
    match m.call_method(receiver, name, descriptor, args) {
        Err(VmError::Java(JavaFault::IncompatibleClassChangeError { what }))
            if what.ends_with("returned void") =>
        {
            Ok(())
        }
        result => result.map(|_| ()),
    }
}

fn thrown_class(error: &VmError) -> String {
    match error {
        VmError::Thrown(t) => t.class_name.clone(),
        VmError::Java(f) => f.java_class().unwrap_or("?").to_string(),
        VmError::Trap(t) => panic!("trap: {t:?}"),
    }
}

fn expect_range_fault<T: std::fmt::Debug>(result: Result<T, VmError>) {
    assert_eq!(thrown_class(&result.unwrap_err()), "java/lang/IndexOutOfBoundsException");
}

fn properties_from_bytes(m: &mut Machine, bytes: &[u8]) -> Result<JRef, VmError> {
    let input_bytes = byte_array(m, bytes);
    let input = instance(m, "java/io/ByteArrayInputStream");
    call_void(m, input, "<init>",
        "([B)V",
        &[Value::Ref(input_bytes)],
    )?;
    let properties = instance(m, "java/util/Properties");
    call_void(m, properties, "<init>", "()V", &[])?;
    call_void(m, properties, "load",
        "(Ljava/io/InputStream;)V",
        &[Value::Ref(input)],
    )?;
    Ok(properties)
}

fn property_units(m: &mut Machine, properties: JRef, key: &str) -> Vec<u16> {
    let key_value = string(m, key);
    match m.call_method(
        properties,
        "getProperty",
        "(Ljava/lang/String;)Ljava/lang/String;",
        std::slice::from_ref(&key_value),
    ) {
        Ok(Value::Ref(value)) if !value.is_null() => {
            m.str_units_of(value).expect("property String units")
        }
        other => panic!("getProperty({key_value:?}): expected a value, got {other:?}"),
    }
}

fn property_string(m: &mut Machine, properties: JRef, key: &str) -> String {
    String::from_utf16(&property_units(m, properties, key)).expect("valid property UTF-16")
}

fn arraycopy(
    m: &mut Machine,
    src: JRef,
    src_pos: i32,
    dst: JRef,
    dst_pos: i32,
    len: i32,
) -> Result<Option<Value>, VmError> {
    m.invoke_static(
        "java/lang/System",
        "arraycopy",
        ARRAYCOPY,
        &[
            Value::Ref(src),
            Value::Int(src_pos),
            Value::Ref(dst),
            Value::Int(dst_pos),
            Value::Int(len),
        ],
    )
}

#[test]
fn reference_arraycopy_is_overlap_safe_in_both_directions_and_for_self_copy() {
    let mut m = world(Vec::new());
    let values: Vec<JRef> = ["a", "b", "c", "d", "e"]
        .iter()
        .map(|s| m.new_string_obj(s).expect("String alloc"))
        .collect();
    let names = |m: &mut Machine, array: JRef| {
        (0..5)
            .map(|i| {
                let value = m.ref_slot(array, i).expect("ref slot");
                if value.is_null() {
                    "null".to_string()
                } else {
                    String::from_utf16(&m.str_units_of(value).expect("String units"))
                        .expect("String UTF-16")
                }
            })
            .collect::<Vec<_>>()
    };

    let backward = ref_array(&mut m, &values);
    arraycopy(&mut m, backward, 2, backward, 0, 3).unwrap();
    assert_eq!(names(&mut m, backward), ["c", "d", "e", "d", "e"]);

    let itself = ref_array(&mut m, &values);
    arraycopy(&mut m, itself, 1, itself, 1, 3).unwrap();
    assert_eq!(names(&mut m, itself), ["a", "b", "c", "d", "e"]);

    let forward = ref_array(&mut m, &values);
    arraycopy(&mut m, forward, 0, forward, 2, 3).unwrap();
    assert_eq!(names(&mut m, forward), ["a", "b", "a", "b", "c"]);
}

#[test]
fn properties_repeated_separators_match_the_jdk() {
    let mut m = world(Vec::new());
    let properties = properties_from_bytes(&mut m, b"a==b\nc::d\ne= : = f\n").unwrap();
    assert_eq!(property_string(&mut m, properties, "a"), "=b");
    assert_eq!(property_string(&mut m, properties, "c"), ":d");
    assert_eq!(property_string(&mut m, properties, "e"), ": = f");
}

#[test]
fn properties_continuations_skip_indentation_and_crlf() {
    let mut m = world(Vec::new());
    let properties = properties_from_bytes(
        &mut m,
        b"a=one\\\r\n   two\r\nb=three\\\n\t four\n",
    )
    .unwrap();
    assert_eq!(property_string(&mut m, properties, "a"), "onetwo");
    assert_eq!(property_string(&mut m, properties, "b"), "threefour");
}

#[test]
fn properties_surrogate_escapes_preserve_raw_utf16_units() {
    let mut m = world(Vec::new());
    let properties = properties_from_bytes(
        &mut m,
        b"pair=\\uD83D\\uDE00\nhigh=\\uD83Dx\nlow=\\uDE00x\n",
    )
    .unwrap();
    assert_eq!(property_units(&mut m, properties, "pair"), [0xd83d, 0xde00]);
    assert_eq!(property_units(&mut m, properties, "high"), [0xd83d, b'x' as u16]);
    assert_eq!(property_units(&mut m, properties, "low"), [0xde00, b'x' as u16]);
}

#[test]
fn properties_malformed_unicode_escapes_fault() {
    for bytes in [
        &b"a=\\u12xz\n"[..],
        &b"a=\\u12\n"[..],
        &b"a=\\uu0041\n"[..],
    ] {
        let mut m = world(Vec::new());
        let error = properties_from_bytes(&mut m, bytes).unwrap_err();
        assert_eq!(thrown_class(&error), "java/lang/IllegalArgumentException");
    }
}

#[derive(Default)]
struct StreamState {
    bytes: Vec<u8>,
    pos: usize,
    single_calls: usize,
    bulk_calls: usize,
}

fn stream_class(name: &'static str, declare_bulk: bool) -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.method(ACCESS_PUBLIC | ACCESS_NATIVE, "<init>", "()V");
    b.method(ACCESS_PUBLIC | ACCESS_NATIVE, "read", "()I");
    if declare_bulk {
        b.method(ACCESS_PUBLIC | ACCESS_NATIVE, "read", BULK_READ);
    }
    b.build(name, Some("java/io/InputStream"), ACCESS_PUBLIC)
}

fn register_stream(
    m: &mut Machine,
    class: &'static str,
    state: Arc<Mutex<StreamState>>,
    bulk_chunk: Option<usize>,
) {
    m.register_native(class, "<init>", "()V", |_, _| Ok(None));
    let single = Arc::clone(&state);
    m.register_native(class, "read", "()I", move |_, _| {
        let mut state = single.lock().unwrap();
        state.single_calls += 1;
        if state.pos >= state.bytes.len() {
            return Ok(Some(Value::Int(-1)));
        }
        let b = state.bytes[state.pos];
        state.pos += 1;
        Ok(Some(Value::Int(b as i32)))
    });
    if let Some(max_chunk) = bulk_chunk {
        let bulk = Arc::clone(&state);
        m.register_native(class, "read", BULK_READ, move |args, ctx| {
            copying_bulk(&bulk, max_chunk, args, ctx)
        });
    }
}

fn copying_bulk(
    state: &Arc<Mutex<StreamState>>,
    max_chunk: usize,
    args: &[Value],
    ctx: &mut bdj_vm::NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    let chunk = match args.get(1) {
        Some(Value::Ref(chunk)) => *chunk,
        other => return Err(JavaFault::IncompatibleClassChangeError { what: format!("bad chunk: {other:?}") }),
    };
    let off = match args.get(2) {
        Some(Value::Int(off)) => *off,
        other => return Err(JavaFault::IncompatibleClassChangeError { what: format!("bad offset: {other:?}") }),
    };
    let len = match args.get(3) {
        Some(Value::Int(len)) => *len,
        other => return Err(JavaFault::IncompatibleClassChangeError { what: format!("bad length: {other:?}") }),
    };
    let mut state = state.lock().unwrap();
    state.bulk_calls += 1;
    let n = (len as usize)
        .min(max_chunk)
        .min(state.bytes.len().saturating_sub(state.pos));
    if n == 0 {
        return Ok(Some(Value::Int(if state.pos >= state.bytes.len() { -1 } else { 0 })));
    }
    let words: Vec<i64> = state.bytes[state.pos..state.pos + n]
        .iter()
        .map(|b| i64::from(*b as i8))
        .collect();
    ctx.machine().set_prim_words(chunk, off, &words)?;
    state.pos += n;
    Ok(Some(Value::Int(n as i32)))
}

fn load_custom_stream(m: &mut Machine, class: &'static str) -> Result<JRef, VmError> {
    let stream = instance(m, class);
    call_void(m, stream, "<init>", "()V", &[])?;
    let properties = instance(m, "java/util/Properties");
    call_void(m, properties, "<init>", "()V", &[])?;
    call_void(m, properties, "load",
        "(Ljava/io/InputStream;)V",
        &[Value::Ref(stream)],
    )?;
    Ok(properties)
}

#[test]
fn properties_inherited_bulk_read_uses_single_byte_fallback() {
    let class = "test/AbstractBulk";
    let state = Arc::new(Mutex::new(StreamState {
        bytes: b"fallback=value\n".to_vec(),
        ..StreamState::default()
    }));
    let mut m = world(vec![(class, stream_class(class, false))]);
    register_stream(&mut m, class, Arc::clone(&state), None);
    let properties = load_custom_stream(&mut m, class).unwrap();
    assert_eq!(property_string(&mut m, properties, "fallback"), "value");
    let state = state.lock().unwrap();
    assert!(state.single_calls > 0, "{class} did not use read()");
    assert_eq!(state.bulk_calls, 0);
}

#[test]
fn properties_does_not_retry_a_concrete_bulk_read_after_it_throws() {
    for (class, fault) in [
        (
            "test/ThrowsNoSuchMethod",
            JavaFault::NoSuchMethodError {
                owner: "test/ThrowsNoSuchMethod".into(),
                name: "read".into(),
                descriptor: BULK_READ.into(),
            },
        ),
        (
            "test/ThrowsAbstractMethod",
            JavaFault::AbstractMethodError {
                method: "test/ThrowsAbstractMethod.read([BII)I".into(),
            },
        ),
    ] {
        let state = Arc::new(Mutex::new(StreamState {
            bytes: b"a=value\n".to_vec(),
            ..StreamState::default()
        }));
        let mut m = world(vec![(class, stream_class(class, true))]);
        register_stream(&mut m, class, Arc::clone(&state), None);
        let throwing = Arc::clone(&state);
        let thrown = fault.clone();
        m.register_native(class, "read", BULK_READ, move |_, _| {
            throwing.lock().unwrap().bulk_calls += 1;
            // Some input is consumed before the failure.
            throwing.lock().unwrap().pos += 1;
            Err(thrown.clone())
        });
        let error = load_custom_stream(&mut m, class).unwrap_err();
        assert_eq!(Some(thrown_class(&error).as_str()), fault.java_class());
        let state = state.lock().unwrap();
        assert_eq!(state.bulk_calls, 1);
        assert_eq!(state.single_calls, 0, "fallback retried after a consuming failure");
    }
}

#[test]
fn properties_unlinked_concrete_bulk_read_fault_is_not_hidden() {
    let class = "test/UnlinkedBulk";
    let state = Arc::new(Mutex::new(StreamState {
        bytes: b"a=value\n".to_vec(),
        ..StreamState::default()
    }));
    let mut m = world(vec![(class, stream_class(class, true))]);
    register_stream(&mut m, class, Arc::clone(&state), None);
    let error = load_custom_stream(&mut m, class).unwrap_err();
    assert_eq!(thrown_class(&error), "java/lang/UnsatisfiedLinkError");
    assert_eq!(state.lock().unwrap().single_calls, 0);
}

#[test]
fn properties_loads_multiple_bulk_chunks_without_single_byte_fallback() {
    let class = "test/MultiChunk";
    let mut bytes = b"key=".to_vec();
    bytes.extend(std::iter::repeat_n(b'x', 9000));
    bytes.extend_from_slice(b"\nlast=done\n");
    let state = Arc::new(Mutex::new(StreamState {
        bytes,
        ..StreamState::default()
    }));
    let mut m = world(vec![(class, stream_class(class, true))]);
    register_stream(
        &mut m,
        class,
        Arc::clone(&state),
        Some(1024),
    );
    let properties = load_custom_stream(&mut m, class).unwrap();
    assert_eq!(property_units(&mut m, properties, "key").len(), 9000);
    assert_eq!(property_string(&mut m, properties, "last"), "done");
    let state = state.lock().unwrap();
    assert!(state.bulk_calls >= 3, "fixture did not exercise multiple chunks");
    assert_eq!(state.single_calls, 0);
}

#[test]
fn file_input_stream_checks_extreme_ranges_and_zero_length_eof() {
    let mut m = world(Vec::new());
    let vfs = Arc::new(MemoryVfs::new());
    vfs.insert("/bytes", vec![0x80, 0xff]);
    m.set_vfs(vfs);

    let path = string(&mut m, "/bytes");
    let stream = instance(&mut m, "java/io/FileInputStream");
    call_void(&mut m, stream, "<init>", "(Ljava/lang/String;)V", &[path]).unwrap();
    let dst = byte_array(&mut m, &[0; 4]);
    expect_range_fault(m.call_method(
        stream,
        "read",
        BULK_READ,
        &[Value::Ref(dst), Value::Int(i32::MAX), Value::Int(1)],
    ));

    let eof = instance(&mut m, "java/io/FileInputStream");
    let bytes_path = string(&mut m, "/bytes");
    call_void(&mut m, eof, "<init>", "(Ljava/lang/String;)V", &[bytes_path]).unwrap();
    assert_eq!(call_int(&mut m, eof, "read", "()I", &[]), 0x80);
    assert_eq!(call_int(&mut m, eof, "read", "()I", &[]), 0xff);
    assert_eq!(call_int(&mut m, eof, "read", "()I", &[]), -1);
    let zero = call_int(
        &mut m,
        eof,
        "read",
        BULK_READ,
        &[Value::Ref(dst), Value::Int(0), Value::Int(0)],
    );
    assert_eq!(zero, 0, "zero-length read at EOF must return 0");
}

#[test]
fn random_access_file_reads_unsigned_bytes_and_checks_ranges() {
    let mut m = world(Vec::new());
    let vfs = Arc::new(MemoryVfs::new());
    vfs.insert("/bytes", vec![0x80, 0xff]);
    m.set_vfs(vfs);

    let stream = instance(&mut m, "java/io/RandomAccessFile");
    let bytes_path = string(&mut m, "/bytes");
    let read_mode = string(&mut m, "r");
    call_void(&mut m, stream, "<init>",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        &[bytes_path, read_mode],
    )
    .unwrap();
    assert_eq!(call_int(&mut m, stream, "read", "()I", &[]), 0x80);
    assert_eq!(call_int(&mut m, stream, "read", "()I", &[]), 0xff);
    assert_eq!(call_int(&mut m, stream, "read", "()I", &[]), -1);
    let dst = byte_array(&mut m, &[0; 4]);
    assert_eq!(
        call_int(
            &mut m,
            stream,
            "read",
            BULK_READ,
            &[Value::Ref(dst), Value::Int(0), Value::Int(0)],
        ),
        0
    );

    let extreme = instance(&mut m, "java/io/RandomAccessFile");
    let bytes_path = string(&mut m, "/bytes");
    let read_mode = string(&mut m, "r");
    call_void(&mut m, extreme, "<init>",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        &[bytes_path, read_mode],
    )
    .unwrap();
    expect_range_fault(m.call_method(
        extreme,
        "read",
        BULK_READ,
        &[Value::Ref(dst), Value::Int(i32::MAX), Value::Int(1)],
    ));
}

#[test]
fn data_input_stream_read_fully_checks_extreme_ranges() {
    let mut m = world(Vec::new());
    let input_bytes = byte_array(&mut m, &[1, 2]);
    let input = instance(&mut m, "java/io/ByteArrayInputStream");
    call_void(&mut m, input, "<init>", "([B)V", &[Value::Ref(input_bytes)]).unwrap();
    let data = instance(&mut m, "java/io/DataInputStream");
    call_void(&mut m, data, "<init>", "(Ljava/io/InputStream;)V", &[Value::Ref(input)]).unwrap();
    let dst = byte_array(&mut m, &[0; 4]);
    expect_range_fault(call_void(&mut m, data, "readFully",
        "([BII)V",
        &[Value::Ref(dst), Value::Int(i32::MAX), Value::Int(1)],
    ));

    assert_eq!(call_int(&mut m, data, "readByte", "()B", &[]), 1);
    assert_eq!(call_int(&mut m, data, "readByte", "()B", &[]), 2);
    call_void(&mut m, data, "readFully",
        "([BII)V",
        &[Value::Ref(dst), Value::Int(0), Value::Int(0)],
    )
    .unwrap();
}

#[test]
fn primitive_arraycopy_still_handles_overlap_and_self_copy() {
    let mut m = world(Vec::new());
    let array = int_array(&mut m, &[1, 2, 3, 4, 5]);
    arraycopy(&mut m, array, 0, array, 2, 3).unwrap();
    for (i, want) in [1, 2, 1, 2, 3].iter().enumerate() {
        assert_eq!(m.prim_word(array, i as i32).unwrap() as i32, *want);
    }
    arraycopy(&mut m, array, 1, array, 1, 3).unwrap();
    for (i, want) in [1, 2, 1, 2, 3].iter().enumerate() {
        assert_eq!(m.prim_word(array, i as i32).unwrap() as i32, *want);
    }
}
