//! The native half of `java.io`. The classes themselves are Java, under
//! `java/src/java/io`; [`host`] is the filesystem and console they reach.

mod host;

use bdj_vm::mem::{objmodel, JRef};
use bdj_vm::{JavaFault, NativeCtx, NativeRegistry, Value};

pub fn register(reg: &mut NativeRegistry) {
    host::register(reg);
}

/// Fill `System.out` and `System.err` when System initializes. A
/// `PrintStream` whose `out` is null prints to the machine's sink.
pub fn system_console_hook(ctx: &mut NativeCtx<'_>) -> Result<(), JavaFault> {
    for field in ["out", "err"] {
        let stream = crate::collections::alloc(ctx, "java/io/PrintStream")?;
        ctx.set_static("java/lang/System", field, "Ljava/io/PrintStream;", Value::Ref(stream))?;
    }
    Ok(())
}

pub(crate) fn icce(what: String) -> JavaFault {
    JavaFault::IncompatibleClassChangeError { what }
}

pub(crate) fn arg_int(args: &[Value], i: usize, what: &str) -> Result<i32, JavaFault> {
    match args.get(i) {
        Some(Value::Int(v)) => Ok(*v),
        other => Err(icce(format!("{what}: expected an int, got {other:?}"))),
    }
}

pub(crate) fn arg_string(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    i: usize,
    what: &str,
) -> Result<String, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(JRef::NULL)) => Err(JavaFault::NullPointerException),
        Some(Value::Ref(obj)) if ctx.machine().is_str_obj(*obj) => {
            Ok(bdj_vm::objects::str_from_utf16(&crate::collections::str_units(ctx, *obj)))
        }
        other => Err(icce(format!("{what}: expected a String, got {other:?}"))),
    }
}

pub(crate) fn str_value(ctx: &mut NativeCtx<'_>, s: &str) -> Result<Value, JavaFault> {
    ctx.new_string(s).map(Value::Ref)
}

pub(crate) fn byte_array(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    i: usize,
    what: &str,
) -> Result<JRef, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(JRef::NULL)) => Err(JavaFault::NullPointerException),
        Some(Value::Ref(obj)) if ctx.machine().runtime_type_name(*obj)? == "[B" => Ok(*obj),
        other => Err(icce(format!("{what}: expected a byte[], got {other:?}"))),
    }
}

pub(crate) fn bytes_of(
    ctx: &mut NativeCtx<'_>,
    array: JRef,
    off: i32,
    len: i32,
) -> Result<Vec<u8>, JavaFault> {
    let words = ctx.machine().prim_words(array, off, len)?;
    Ok(words.into_iter().map(|w| w as u8).collect())
}

pub(crate) fn bytes_value(ctx: &mut NativeCtx<'_>, bytes: &[u8]) -> Result<Value, JavaFault> {
    let words: Vec<i64> = bytes.iter().map(|&b| i64::from(b as i8)).collect();
    let machine = ctx.machine();
    let class_id = machine.class_id("[B");
    let array = objmodel::alloc_prim_array(machine.memory_mut(), class_id, words.len() as i32)
        .map_err(bdj_vm::objects::heap_fault)?;
    machine.set_prim_words(array, 0, &words)?;
    Ok(Value::Ref(array))
}
