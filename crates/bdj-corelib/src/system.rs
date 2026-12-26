//! `java/lang/System`, and the counters of `java/lang/Runtime`.


use bdj_vm::mem::JRef;
use bdj_vm::objects::PrimType;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::emitter::{ClassBuilder, ACCESS_FINAL, ACCESS_NATIVE, ACCESS_PUBLIC, ACCESS_STATIC};

pub const CLASS: &str = "java/lang/System";
/// Keeps the properties, over what the host has set.
const PROPERTIES: &str = "java/lang/SystemExt";

const DESC_ARRAYCOPY: &str = "(Ljava/lang/Object;ILjava/lang/Object;II)V";

/// `(name, descriptor)`; all are static.
const METHODS: &[(&str, &str)] = &[
    ("arraycopy", DESC_ARRAYCOPY),
    ("identityHashCode", "(Ljava/lang/Object;)I"),
    ("currentTimeMillis", "()J"),
    ("nanoTime", "()J"),
    ("lineSeparator", "()Ljava/lang/String;"),
    ("getenv", "(Ljava/lang/String;)Ljava/lang/String;"),
    ("exit", "(I)V"),
    ("gc", "()V"),
    ("runFinalization", "()V"),
];

/// Must match the default page limit of the VM's heap.
const MAX_HEAP: i64 = 256 << 20;

/// Used where the host has set no value. `user.dir` is missing because it follows the xlet.
const DEFAULT_PROPERTIES: &[(&str, &str)] = &[
    ("line.separator", "\n"),
    ("file.separator", "/"),
    ("path.separator", ":"),
    ("java.version", "27"),
    ("os.name", "Linux"),
    ("java.home", "/"),
    ("java.io.tmpdir", "/tmp"),
    ("file.encoding", "UTF-8"),
    ("user.language", "en"),
    ("user.country", "US"),
    ("user.timezone", "GMT"),
];

pub fn class_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    // Null until the class initializer hook in `io` builds them.
    b.field(ACCESS_PUBLIC | ACCESS_STATIC, "out", "Ljava/io/PrintStream;");
    b.field(ACCESS_PUBLIC | ACCESS_STATIC, "err", "Ljava/io/PrintStream;");
    b.field(ACCESS_PUBLIC | ACCESS_STATIC, "in", "Ljava/io/InputStream;");
    for &(name, desc) in METHODS {
        b.method(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_NATIVE, name, desc);
    }
    crate::delegates::declare(&mut b, CLASS);
    b.build(CLASS, Some("java/lang/Object"), ACCESS_PUBLIC | ACCESS_FINAL | 0x0020)
}

pub fn register(reg: &mut NativeRegistry) {
    reg.register(CLASS, "arraycopy", DESC_ARRAYCOPY, arraycopy);
    reg.register(CLASS, "identityHashCode", "(Ljava/lang/Object;)I", identity_hash_code);
    reg.register(CLASS, "currentTimeMillis", "()J", current_time_millis);
    reg.register(CLASS, "nanoTime", "()J", nano_time);
    reg.register(PROPERTIES, "hosted", "(Ljava/lang/String;)Ljava/lang/String;", get_property);
    reg.register(PROPERTIES, "host", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;", set_property);
    reg.register(CLASS, "lineSeparator", "()Ljava/lang/String;", line_separator);
    reg.register(CLASS, "getenv", "(Ljava/lang/String;)Ljava/lang/String;", get_env);
    reg.register(CLASS, "exit", "(I)V", exit);
    reg.register(CLASS, "gc", "()V", collection_hint);
    reg.register(CLASS, "runFinalization", "()V", collection_hint);
    let runtime = "java/lang/Runtime";
    reg.register(runtime, "availableProcessors", "()I", |_, _| {
        let n = std::thread::available_parallelism().map_or(1, |n| n.get());
        Ok(Some(Value::Int(n as i32)))
    });
    reg.register(runtime, "totalMemory", "()J", |_, _| Ok(Some(Value::Long(MAX_HEAP))));
    reg.register(runtime, "maxMemory", "()J", |_, _| Ok(Some(Value::Long(MAX_HEAP))));
    reg.register(runtime, "freeMemory", "()J", |_, ctx| {
        let used = ctx.machine().memory().heap_lock().lock().bytes_in_use();
        Ok(Some(Value::Long((MAX_HEAP - used as i64).max(0))))
    });
}

fn arg_int(args: &[Value], i: usize, what: &str) -> Result<i32, JavaFault> {
    match args.get(i) {
        Some(Value::Int(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: expected an int, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

fn icce(what: String) -> JavaFault {
    JavaFault::IncompatibleClassChangeError { what }
}

fn arg_ref(args: &[Value], i: usize, what: &str) -> Result<JRef, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(obj)) => Ok(*obj),
        Some(other) => Err(icce(format!("{what}: expected a reference, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

fn arg_string(ctx: &mut NativeCtx<'_>, args: &[Value], i: usize, what: &str) -> Result<String, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(obj)) if crate::collections::is_str(ctx, *obj) => {
            Ok(bdj_vm::objects::str_from_utf16(&crate::collections::str_units(ctx, *obj)))
        }
        Some(other) => Err(icce(format!("{what}: expected a String, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

fn str_value(ctx: &mut NativeCtx<'_>, s: &str) -> Result<Value, JavaFault> {
    Ok(Value::Ref(ctx.new_string(s)?))
}

/// The host's value, else the default. `user.dir` falls back to the xlet's home, as in libbluray.
fn get_prop(ctx: &NativeCtx<'_>, name: &str) -> Option<String> {
    if name == "user.dir" {
        if let Some(v) = ctx.get_property(name) {
            return Some(v);
        }
        let home = ctx.xlet_home();
        return Some(if home.is_empty() { "/".to_string() } else { home.to_string() });
    }
    ctx.get_property(name).or_else(|| {
        DEFAULT_PROPERTIES
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| (*v).to_string())
    })
}

/// The JDK checks for null first, then the array types, then the bounds.
fn arraycopy(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    for i in [0usize, 2usize] {
        if matches!(args.get(i), Some(Value::Ref(JRef::NULL))) {
            return Err(JavaFault::NullPointerException);
        }
    }
    let src = arg_ref(args, 0, "arraycopy source")?;
    let dst = arg_ref(args, 2, "arraycopy destination")?;
    let src_pos = arg_int(args, 1, "arraycopy srcPos")?;
    let dst_pos = arg_int(args, 3, "arraycopy dstPos")?;
    let len = arg_int(args, 4, "arraycopy length")?;

    let src_kind = array_kind(ctx, src)?;
    let dst_kind = array_kind(ctx, dst)?;
    let (src_kind, dst_kind) = match (src_kind, dst_kind) {
        (Some(k), Some(k2)) => (k, k2),
        (None, _) => {
            return Err(ase(format!(
                "arraycopy: source type {} is not an array",
                ctx.dotted_type_name(src)
            )))
        }
        (_, None) => {
            return Err(ase(format!(
                "arraycopy: destination type {} is not an array",
                ctx.dotted_type_name(dst)
            )))
        }
    };

    // The JDK does not widen: `int[]` into `long[]` throws.
    match (&src_kind, &dst_kind) {
        (ArrKind::Prim(a), ArrKind::Prim(b)) => {
            if a.letter() != b.letter() {
                return Err(ase(format!(
                    "arraycopy: type mismatch: can not copy {}[] into {}[]",
                    prim_name(*a),
                    prim_name(*b)
                )));
            }
        }
        (ArrKind::Prim(a), ArrKind::Ref) => {
            return Err(ase(format!(
                "arraycopy: type mismatch: can not copy {}[] into object array[]",
                prim_name(*a)
            )));
        }
        (ArrKind::Ref, ArrKind::Prim(b)) => {
            return Err(ase(format!(
                "arraycopy: type mismatch: can not copy object array[] into {}[]",
                prim_name(*b)
            )));
        }
        (ArrKind::Ref, ArrKind::Ref) => {}
    }

    // The sums are `i64` because the JDK's message shows them past `i32::MAX`.
    let src_len = array_len(ctx, src)?;
    let dst_len = array_len(ctx, dst)?;
    let src_type = array_type_name(ctx, src)?;
    let dst_type = array_type_name(ctx, dst)?;
    if src_pos < 0 {
        return Err(acopy_obo(format!(
            "arraycopy: source index {src_pos} out of bounds for {src_type}[{src_len}]"
        )));
    }
    if dst_pos < 0 {
        return Err(acopy_obo(format!(
            "arraycopy: destination index {dst_pos} out of bounds for {dst_type}[{dst_len}]"
        )));
    }
    if len < 0 {
        return Err(acopy_obo(format!("arraycopy: length {len} is negative")));
    }
    let src_end = i64::from(src_pos) + i64::from(len);
    if src_end > i64::from(src_len) {
        return Err(acopy_obo(format!(
            "arraycopy: last source index {src_end} out of bounds for {src_type}[{src_len}]"
        )));
    }
    let dst_end = i64::from(dst_pos) + i64::from(len);
    if dst_end > i64::from(dst_len) {
        return Err(acopy_obo(format!(
            "arraycopy: last destination index {dst_end} out of bounds for {dst_type}[{dst_len}]"
        )));
    }

    match (&src_kind, &dst_kind) {
        (ArrKind::Prim(se), ArrKind::Prim(de)) => {
            prim_copy(ctx, src, dst, src_pos, dst_pos, len, *se, *de)?
        }
        (ArrKind::Ref, ArrKind::Ref) => ref_copy(src, dst, src_pos, dst_pos, len, ctx)?,
        _ => unreachable!("type compatibility checked above"),
    }
    Ok(None)
}

enum ArrKind {
    Prim(PrimType),
    Ref,
}

fn array_kind(ctx: &mut NativeCtx<'_>, obj: JRef) -> Result<Option<ArrKind>, JavaFault> {
    let m = ctx.machine();
    if m.is_prim_arr_obj(obj) {
        let name = m.runtime_type_name(obj)?;
        let elem = name.as_bytes().last().copied().and_then(PrimType::from_letter);
        return Ok(elem.map(ArrKind::Prim));
    }
    Ok(if m.is_ref_arr_obj(obj) { Some(ArrKind::Ref) } else { None })
}

fn array_len(ctx: &mut NativeCtx<'_>, obj: JRef) -> Result<i32, JavaFault> {
    if ctx.machine().is_arr_obj(obj) {
        Ok(ctx.machine().arr_len_of(obj)? as i32)
    } else {
        Err(icce("arraycopy: operand lost its array kind".into()))
    }
}

fn array_type_name(ctx: &mut NativeCtx<'_>, obj: JRef) -> Result<String, JavaFault> {
    let m = ctx.machine();
    if m.is_prim_arr_obj(obj) {
        let name = m.runtime_type_name(obj)?;
        return Ok(name
            .as_bytes()
            .last()
            .copied()
            .and_then(PrimType::from_letter)
            .map(prim_name)
            .unwrap_or("?")
            .to_string());
    }
    if m.is_ref_arr_obj(obj) {
        return Ok(m.ref_arr_elem_name(obj)?.replace('/', "."));
    }
    Err(icce("arraycopy: operand lost its array kind".into()))
}

fn prim_name(t: PrimType) -> &'static str {
    match t {
        PrimType::Boolean => "boolean",
        PrimType::Char => "char",
        PrimType::Byte => "byte",
        PrimType::Short => "short",
        PrimType::Int => "int",
        PrimType::Long => "long",
        PrimType::Float => "float",
        PrimType::Double => "double",
    }
}

fn ase(what: String) -> JavaFault {
    JavaFault::ArrayStoreMessage { what }
}

fn acopy_obo(what: String) -> JavaFault {
    JavaFault::ArrayCopyOutOfBounds { what }
}

/// Reads the whole source first, so overlapping copies are safe.
#[allow(clippy::too_many_arguments)]
fn prim_copy(
    ctx: &mut NativeCtx<'_>,
    src: JRef,
    dst: JRef,
    src_pos: i32,
    dst_pos: i32,
    len: i32,
    src_elem: PrimType,
    dst_elem: PrimType,
) -> Result<(), JavaFault> {
    let source = ctx.machine().prim_words(src, src_pos, len)?;
    let words = source
        .into_iter()
        .map(|raw| dst_elem.store_raw(&src_elem.load_raw(raw)))
        .collect::<Result<Vec<_>, _>>()?;
    ctx.machine().set_prim_words(dst, dst_pos, &words)
}

/// Stops at the first element that does not fit. Those before it stay copied, as in the JDK.
fn ref_copy(
    src: JRef,
    dst: JRef,
    src_pos: i32,
    dst_pos: i32,
    len: i32,
    ctx: &mut NativeCtx<'_>,
) -> Result<(), JavaFault> {
    if !ctx.machine().is_ref_arr_obj(dst) || !ctx.machine().is_ref_arr_obj(src) {
        return Ok(());
    }
    let dst_target = ctx.machine().ref_arr_elem_name(dst)?;
    if dst_target == "java/lang/Object" || ctx.machine().obj_class_id(src)? == ctx.machine().obj_class_id(dst)? {
        return ctx.machine().copy_ref_slots(src, src_pos as u32, dst, dst_pos as u32, len as u32);
    }
    let src_elem = ctx.machine().ref_arr_elem_name(src)?;
    let src_type = format!("{}[]", src_elem.replace('/', "."));
    let dst_elem_name = dst_target.replace('/', ".");
    // Copy backwards when the destination overlaps source elements not read yet.
    let backward = src == dst
        && i64::from(dst_pos) > i64::from(src_pos)
        && i64::from(dst_pos) < i64::from(src_pos) + i64::from(len);
    for step in 0..len {
        let i = if backward { len - 1 - step } else { step };
        let accepted = ctx.local_frame(|ctx| {
            let elem = ctx.machine().ref_slot(src, (src_pos + i) as u32)?;
            let accepted = elem.is_null() || ctx.machine().array_accepts(dst, &Value::Ref(elem))?;
            if accepted {
                ctx.machine().set_ref_slot(dst, (dst_pos + i) as u32, elem)?;
            }
            Ok::<_, JavaFault>(accepted)
        })?;
        if !accepted {
            return Err(ase(format!(
                "arraycopy: element type mismatch: can not cast one of the elements \
                 of {src_type} to the type of the destination array, {dst_elem_name}"
            )));
        }
    }
    Ok(())
}

fn identity_hash_code(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.first() {
        Some(Value::Ref(JRef::NULL)) => Ok(Some(Value::Int(0))),
        Some(Value::Ref(obj)) => Ok(Some(Value::Int(ctx.identity_hash(*obj)))),
        Some(other) => Err(icce(format!("identityHashCode: expected a reference, got {other:?}"))),
        None => Err(icce("identityHashCode: missing argument".into())),
    }
}

fn current_time_millis(_args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Long(ctx.current_time_millis())))
}

/// Counts from the machine's start.
fn nano_time(_args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Long(ctx.elapsed_nanos())))
}

fn get_property(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let name = arg_string(ctx, args, 0, "getProperty")?;
    match get_prop(ctx, &name) {
        Some(v) => Ok(Some(str_value(ctx, &v)?)),
        None => Ok(Some(Value::Ref(JRef::NULL))),
    }
}

/// Returns the previous value.
fn set_property(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let name = arg_string(ctx, args, 0, "setProperty")?;
    let value = arg_string(ctx, args, 1, "setProperty")?;
    let prev = get_prop(ctx, &name);
    ctx.set_property(name, value);
    Ok(Some(match prev {
        Some(v) => str_value(ctx, &v)?,
        None => Value::Ref(JRef::NULL),
    }))
}

/// A native frame cannot collect: the interpreter does so between
/// instructions once enough has been allocated. The JDK calls it a hint.
fn collection_hint(_args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(None)
}

fn line_separator(_args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(str_value(ctx, "\n")?))
}

/// Reads the real host environment.
fn get_env(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let name = arg_string(ctx, args, 0, "getenv")?;
    Ok(Some(match std::env::var(&name) {
        Ok(v) => str_value(ctx, &v)?,
        Err(_) => Value::Ref(JRef::NULL),
    }))
}

fn exit(_args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Err(JavaFault::SecurityException {
        what: "System.exit is not supported: an xlet must not kill the player".to_string(),
    })
}

#[cfg(test)]
mod final_review_tests {
    use super::*;
    use bdj_vm::{MapClassLoader, Machine};

    use crate::emitter::{ClassBuilder, ACCESS_PUBLIC, ACCESS_STATIC};

    // Accepts a copy that returns either `()` or a `Result`.
    trait CopyOutcome {
        fn into_java_result(self) -> Result<(), JavaFault>;
    }
    impl CopyOutcome for () {
        fn into_java_result(self) -> Result<(), JavaFault> {
            Ok(())
        }
    }
    impl CopyOutcome for Result<(), JavaFault> {
        fn into_java_result(self) -> Result<(), JavaFault> {
            self
        }
    }

    fn test_class() -> Vec<u8> {
        let mut copy = ClassBuilder::new();
        copy.method(
            ACCESS_PUBLIC | ACCESS_STATIC | crate::emitter::ACCESS_NATIVE,
            "copy",
            DESC_ARRAYCOPY,
        );
        copy.build("test/Copy", Some("java/lang/Object"), ACCESS_PUBLIC)
    }

    #[test]
    fn primitive_copy_propagates_source_and_destination_heap_errors() {
        let mut loader = MapClassLoader::new();
        let mut object = ClassBuilder::new();
        loader.insert(
            "java/lang/Object",
            object.build("java/lang/Object", None, ACCESS_PUBLIC),
        );
        loader.insert("test/Copy", test_class());
        let mut machine = Machine::new(Box::new(loader));
        machine.register_native(
            "test/Copy",
            "copy",
            DESC_ARRAYCOPY,
            |args, ctx| {
                let src = arg_ref(args, 0, "test copy source")?;
                let dst = arg_ref(args, 2, "test copy destination")?;
                let codec_mismatch = arg_int(args, 1, "test copy source position")? == -1;
                prim_copy(
                    ctx,
                    src,
                    dst,
                    0,
                    0,
                    1,
                    if codec_mismatch { PrimType::Long } else { PrimType::Int },
                    PrimType::Int,
                )
                .into_java_result()
                .map(|()| None)
            },
        );
        let class = machine.class_id("[I");
        let src = bdj_vm::mem::objmodel::alloc_prim_array(
            machine.memory_mut(),
            class,
            1,
        )
        .expect("source int[]");
        machine.set_prim_word(src, 0, 7).expect("source init");
        let dst = bdj_vm::mem::objmodel::alloc_prim_array(
            machine.memory_mut(),
            class,
            1,
        )
        .expect("destination int[]");

        let source_error = machine.invoke_static(
            "test/Copy",
            "copy",
            DESC_ARRAYCOPY,
            &[
                Value::Ref(JRef::NULL),
                Value::Int(0),
                Value::Ref(dst),
                Value::Int(0),
                Value::Int(1),
            ],
        );
        assert!(source_error.is_err(), "source heap error was swallowed");

        let destination_error = machine.invoke_static(
            "test/Copy",
            "copy",
            DESC_ARRAYCOPY,
            &[
                Value::Ref(src),
                Value::Int(0),
                Value::Ref(JRef::NULL),
                Value::Int(0),
                Value::Int(1),
            ],
        );
        assert!(
            destination_error.is_err(),
            "destination heap error was swallowed"
        );

        let codec_error = machine.invoke_static(
            "test/Copy",
            "copy",
            DESC_ARRAYCOPY,
            &[
                Value::Ref(src),
                Value::Int(-1),
                Value::Ref(dst),
                Value::Int(0),
                Value::Int(1),
            ],
        );
        assert!(codec_error.is_err(), "primitive codec error was swallowed");
    }
}
