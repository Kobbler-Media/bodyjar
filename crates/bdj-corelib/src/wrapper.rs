//! The numeric wrapper classes and `Boolean`. The first `valueOf` in the cached range builds a
//! class's cache.


use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::collections::COMPARABLE;
use crate::emitter::{
    ClassBuilder,
    ConstVal,
    ACCESS_FINAL,
    ACCESS_NATIVE,
    ACCESS_PRIVATE,
    ACCESS_PUBLIC,
    ACCESS_STATIC,
};
use crate::floatfmt::{double_to_string, float_to_string};

/// javac sets this on every class.
const ACC_SUPER: u16 = 0x0020;

/// What every wrapper implements besides `Comparable`.
pub const SERIALIZABLE: &str = "java/io/Serializable";
pub const NUMBER: &str = "java/lang/Number";
pub const INTEGER: &str = "java/lang/Integer";
pub const LONG: &str = "java/lang/Long";
pub const SHORT: &str = "java/lang/Short";
pub const BYTE: &str = "java/lang/Byte";
pub const DOUBLE: &str = "java/lang/Double";
pub const FLOAT: &str = "java/lang/Float";
pub const BOOLEAN: &str = "java/lang/Boolean";

/// Each wrapper and the primitive its `TYPE` constant names.
pub const PRIMITIVE_TYPES: &[(&str, &str)] = &[
    (BOOLEAN, "boolean"),
    (BYTE, "byte"),
    ("java/lang/Character", "char"),
    (SHORT, "short"),
    (INTEGER, "int"),
    (LONG, "long"),
    (FLOAT, "float"),
    (DOUBLE, "double"),
];

pub(crate) fn declare_type(b: &mut ClassBuilder) {
    b.field(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL, "TYPE", "Ljava/lang/Class;");
}

pub(crate) fn icce(what: String) -> JavaFault {
    JavaFault::IncompatibleClassChangeError { what }
}

fn nfe(what: String) -> JavaFault {
    JavaFault::NumberFormatException { what }
}

/// The JDK names the radix only when it is not 10.
fn nfe_input(s: &str, radix: i32) -> JavaFault {
    let mut msg = format!("For input string: \"{s}\"");
    if radix != 10 {
        msg.push_str(&format!(" under radix {radix}"));
    }
    nfe(msg)
}

fn recv_box(ctx: &mut NativeCtx<'_>, args: &[Value], what: &str) -> Result<JRef, JavaFault> {
    match args.first() {
        Some(Value::Ref(obj)) if crate::collections::is_inst(ctx, *obj) => {
            Ok(*obj)
        }
        Some(other) => Err(icce(format!("{what}: expected a boxed receiver, got {other:?}"))),
        None => Err(icce(format!("{what}: missing receiver"))),
    }
}

/// A box's value, which is its only field.
pub(crate) fn first_slot(
    ctx: &mut NativeCtx<'_>,
    obj: JRef,
) -> Result<Option<Value>, JavaFault> {
    let klass = ctx.runtime_class(obj)?;
    let layout = ctx.instance_layout(&klass)?;
    Ok(match (layout.fields.first(), layout.offsets.first()) {
        (Some(f), Some(&off)) => Some(ctx.machine().field_get(obj, off, &f.descriptor)?),
        _ => None,
    })
}

fn recv_field(ctx: &mut NativeCtx<'_>, args: &[Value], what: &str) -> Result<Value, JavaFault> {
    let obj = recv_box(ctx, args, what)?;
    first_slot(ctx, obj)?.ok_or_else(|| icce(format!("{what}: receiver has no value field")))
}

fn arg_field(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    i: usize,
    what: &str,
) -> Result<Value, JavaFault> {
    let obj = match args.get(i) {
        Some(Value::Ref(obj)) => *obj,
        Some(other) => return Err(icce(format!("{what}: expected a box, got {other:?}"))),
        None => return Err(icce(format!("{what}: missing argument"))),
    };
    first_slot(ctx, obj)?.ok_or_else(|| icce(format!("{what}: argument box has no value field")))
}

pub(crate) fn box_value(ctx: &mut NativeCtx<'_>, class: &str, v: Value) -> Result<JRef, JavaFault> {
    let klass = ctx.load_class(class)?;
    let layout = ctx.instance_layout(&klass)?;
    let (f0, off0) = match (layout.fields.first(), layout.offsets.first()) {
        (Some(f), Some(off)) => (f, *off),
        _ => return Err(icce(format!("{class}: layout produced no instance"))),
    };
    let obj = ctx.machine().alloc_instance_obj(&klass, &layout)?;
    ctx.machine().field_set(obj, off0, &f0.descriptor, v)?;
    Ok(obj)
}

/// A constructor native must fill this object and return nothing: a returned box would be pushed on
/// the stack.
pub(crate) fn init_recv(ctx: &mut NativeCtx<'_>, args: &[Value], what: &str) -> Result<JRef, JavaFault> {
    match args.first() {
        Some(Value::Ref(obj)) if crate::collections::is_inst(ctx, *obj) => {
            Ok(*obj)
        }
        Some(other) => Err(icce(format!("{what}: expected a boxed receiver, got {other:?}"))),
        None => Err(icce(format!("{what}: missing receiver"))),
    }
}

pub(crate) fn init_set(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    v: Value,
    what: &str,
) -> Result<(), JavaFault> {
    let klass = ctx.runtime_class(recv)?;
    let layout = ctx.instance_layout(&klass)?;
    match (layout.fields.first(), layout.offsets.first()) {
        (Some(f), Some(&off)) => ctx.machine().field_set(recv, off, &f.descriptor, v),
        _ => Err(icce(format!("{what}: receiver has no instance state"))),
    }
}

fn boxed(ctx: &mut NativeCtx<'_>, class: &str, v: Value) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Ref(box_value(ctx, class, v)?)))
}

pub(crate) fn i32_arg(args: &[Value], i: usize, what: &str) -> Result<i32, JavaFault> {
    match args.get(i) {
        Some(Value::Int(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: expected an int, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

fn i64_arg(args: &[Value], i: usize, what: &str) -> Result<i64, JavaFault> {
    match args.get(i) {
        Some(Value::Long(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: expected a long, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

fn f64_arg(args: &[Value], i: usize, what: &str) -> Result<f64, JavaFault> {
    match args.get(i) {
        Some(Value::Double(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: expected a double, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

fn f32_arg(args: &[Value], i: usize, what: &str) -> Result<f32, JavaFault> {
    match args.get(i) {
        Some(Value::Float(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: expected a float, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

/// Null gives `None`.
fn str_arg_opt(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    i: usize,
    what: &str,
) -> Result<Option<String>, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(JRef::NULL)) => Ok(None),
        Some(Value::Ref(obj)) if crate::collections::is_str(ctx, *obj) => {
            Ok(Some(bdj_vm::objects::str_from_utf16(
                &crate::collections::str_units(ctx, *obj),
            )))
        }
        Some(other) => Err(icce(format!("{what}: expected a String, got {other:?}"))),
        None => Err(icce(format!("{what}: missing argument"))),
    }
}

pub(crate) fn str_value(ctx: &mut NativeCtx<'_>, s: &str) -> Result<Value, JavaFault> {
    Ok(Value::Ref(ctx.machine().new_string_obj(s)?))
}

/// The number written in `s`, if it lies between `min` and `max`. Takes ASCII digits only, where
/// the JDK also takes other Unicode digits.
fn parse_whole(s: &str, radix: i32, min: i64, max: i64) -> Result<i64, JavaFault> {
    let (negative, digits) = match s.as_bytes() {
        [b'-', digits @ ..] => (true, digits),
        [b'+', digits @ ..] => (false, digits),
        digits => (false, digits),
    };
    let largest = if negative { min.unsigned_abs() } else { max.unsigned_abs() };
    let radix_u = radix as u32;
    let magnitude = digits.iter().try_fold(0u64, |n, &c| {
        let digit = char::from(c).to_digit(radix_u)?;
        n.checked_mul(u64::from(radix_u))?.checked_add(u64::from(digit)).filter(|n| *n <= largest)
    });
    match magnitude {
        Some(n) if !digits.is_empty() => Ok(if negative { n.wrapping_neg() } else { n } as i64),
        _ => Err(nfe_input(s, radix)),
    }
}

fn parse_int(s: &str, radix: i32) -> Result<i32, JavaFault> {
    parse_whole(s, radix, i32::MIN.into(), i32::MAX.into()).map(|n| n as i32)
}

fn radix_gate(radix: i32) -> Result<(), JavaFault> {
    if radix < 2 {
        return Err(nfe(format!(
            "radix {radix} less than Character.MIN_RADIX"
        )));
    }
    if radix > 36 {
        return Err(nfe(format!(
            "radix {radix} greater than Character.MAX_RADIX"
        )));
    }
    Ok(())
}

const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";

/// An invalid radix means 10.
fn radix_str(v: i64, radix: i32) -> String {
    let radix = if (2..=36).contains(&radix) { radix as u32 } else { 10 };
    let sign = if v < 0 { "-" } else { "" };
    format!("{sign}{}", unsigned_radix_str(v.unsigned_abs(), radix))
}

fn unsigned_radix_str(val: u64, radix: u32) -> String {
    if val == 0 {
        return "0".to_string();
    }
    let mut s = Vec::new();
    let mut v = val;
    while v > 0 {
        s.push(DIGITS[(v % u64::from(radix)) as usize]);
        v /= u64::from(radix);
    }
    s.reverse();
    String::from_utf8(s).expect("digits are ASCII")
}

/// The box of `v` is at index `v - lo`.
pub(crate) fn ensure_cache(
    ctx: &mut NativeCtx<'_>,
    class: &str,
    arr_desc: &str,
    lo: i32,
    hi: i32,
) -> Result<JRef, JavaFault> {
    let cur = ctx
        .get_static(class, "cache", arr_desc)
        .unwrap_or(Value::Ref(JRef::NULL));
    if let Value::Ref(obj) = cur {
        if !obj.is_null() && crate::collections::is_ref_arr(ctx, obj) {
            return Ok(obj);
        }
    }
    let count = hi - lo + 1;
    // The object header names the array type, not the element type.
    let arr_name = format!("[L{class};");
    let class_id = ctx.machine().class_id(&arr_name);
    let elem_id = ctx.machine().class_id(class);
    let arr = bdj_vm::mem::objmodel::alloc_ref_array(
        ctx.machine().memory_mut(),
        class_id,
        elem_id,
        count,
    )
    .map_err(bdj_vm::objects::heap_fault)?;
    let mut v = lo;
    while v <= hi {
        let slot = if class == LONG {
            Value::Long(i64::from(v))
        } else {
            Value::Int(v)
        };
        let inst = box_value(ctx, class, slot)?;
        let idx = v - lo;
        if idx < count {
            ctx.machine().set_ref_slot(arr, idx as u32, inst)?;
        }
        v += 1;
    }
    ctx.set_static(class, "cache", arr_desc, Value::Ref(arr))?;
    Ok(arr)
}

/// Null if `idx` is past the end.
pub(crate) fn cache_get(
    ctx: &mut NativeCtx<'_>,
    arr: JRef,
    idx: usize,
    _what: &str,
) -> Result<Value, JavaFault> {
    let len = ctx.machine().arr_len_of(arr)?;
    Ok(if idx < len as usize {
        Value::Ref(ctx.machine().ref_slot(arr, idx as u32)?)
    } else {
        Value::Ref(JRef::NULL)
    })
}

type Parse = fn(&[Value], &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault>;

const INTEGER_VALUE_DESC: &str = "I";

fn integer_class_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PRIVATE | ACCESS_FINAL, "value", INTEGER_VALUE_DESC);
    declare_type(&mut b);
    b.field(ACCESS_PRIVATE | ACCESS_STATIC, "cache", "[Ljava/lang/Integer;");
    let pub_static_final = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL;
    b.field_const(pub_static_final, "MAX_VALUE", "I", ConstVal::Int(i32::MAX));
    b.field_const(pub_static_final, "MIN_VALUE", "I", ConstVal::Int(i32::MIN));
    b.field_const(pub_static_final, "SIZE", "I", ConstVal::Int(32));
    b.field_const(pub_static_final, "BYTES", "I", ConstVal::Int(4));
    for &(name, desc, statics) in INTEGER_METHODS {
        let access =
            ACCESS_PUBLIC | ACCESS_NATIVE | if statics { ACCESS_STATIC } else { 0 };
        b.method(access, name, desc);
    }
    crate::delegates::declare(&mut b, INTEGER);
    b.build_with_interfaces(
        INTEGER,
        Some(NUMBER),
        ACCESS_PUBLIC | ACCESS_FINAL | ACC_SUPER,
        &[COMPARABLE, SERIALIZABLE],
    )
}

/// `(name, descriptor, is_static)`.
const INTEGER_METHODS: &[(&str, &str, bool)] = &[
    ("<init>", "(I)V", false),
    ("<init>", "(Ljava/lang/String;)V", false),
    ("valueOf", "(I)Ljava/lang/Integer;", true),
    ("valueOf", "(Ljava/lang/String;)Ljava/lang/Integer;", true),
    ("valueOf", "(Ljava/lang/String;I)Ljava/lang/Integer;", true),
    ("parseInt", "(Ljava/lang/String;)I", true),
    ("parseInt", "(Ljava/lang/String;I)I", true),
    ("toString", "(I)Ljava/lang/String;", true),
    ("toString", "(II)Ljava/lang/String;", true),
    ("toString", "()Ljava/lang/String;", false),
    ("toBinaryString", "(I)Ljava/lang/String;", true),
    ("toHexString", "(I)Ljava/lang/String;", true),
    ("toOctalString", "(I)Ljava/lang/String;", true),
    ("intValue", "()I", false),
    ("longValue", "()J", false),
    ("floatValue", "()F", false),
    ("doubleValue", "()D", false),
    ("byteValue", "()B", false),
    ("shortValue", "()S", false),
    ("compareTo", "(Ljava/lang/Integer;)I", false),
    ("compareTo", "(Ljava/lang/Object;)I", false), // Body in `bridges.rs`.
    ("compare", "(II)I", true),
    ("equals", "(Ljava/lang/Object;)Z", false),
    ("hashCode", "()I", false),
    ("numberOfLeadingZeros", "(I)I", true),
    ("numberOfTrailingZeros", "(I)I", true),
    ("bitCount", "(I)I", true),
    ("signum", "(I)I", true),
    ("reverse", "(I)I", true),
    ("rotateLeft", "(II)I", true),
    ("rotateRight", "(II)I", true),
];

fn int_init(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 1, "Integer.<init>")?;
    let recv = init_recv(ctx, args, "Integer.<init>")?;
    init_set(ctx, recv,  Value::Int(v),  "Integer.<init>")?;
    Ok(None)
}

/// A constructor taking what `parse` parses.
fn init_parsed(args: &[Value], ctx: &mut NativeCtx<'_>, parse: Parse) -> Result<Option<Value>, JavaFault> {
    let recv = init_recv(ctx, args, "<init>")?;
    if let Some(value) = parse(&args[1..], ctx)? {
        init_set(ctx, recv, value, "<init>")?;
    }
    Ok(None)
}

fn int_value_of(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.valueOf")?;
    if (-128..=127).contains(&v) {
        let cache = ensure_cache(ctx, INTEGER, "[Ljava/lang/Integer;", -128, 127)?;
        return Ok(Some(cache_get(ctx, cache,  (v + 128) as usize,  "Integer.valueOf")?));
    }
    boxed(ctx, INTEGER, Value::Int(v))
}

fn int_parse(ctx: &mut NativeCtx<'_>, args: &[Value], radix: Option<i32>) -> Result<Option<Value>, JavaFault> {
    let s = match str_arg_opt(ctx, args, 0, "Integer.parseInt")? {
        Some(s) => s,
        // The JDK throws this for null, not a `NullPointerException`.
        None => return Err(nfe("Cannot parse null string".to_string())),
    };
    let radix = radix.unwrap_or(10);
    radix_gate(radix)?;
    let v = parse_int(&s, radix)?;
    Ok(Some(Value::Int(v)))
}

fn int_parse_1(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    int_parse(ctx, args, None)
}

fn int_parse_2(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    let radix = i32_arg(args, 1, "Integer.parseInt")?;
    int_parse(ctx, args, Some(radix))
}

fn int_to_string_1(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.toString")?;
    Ok(Some(str_value(ctx, &v.to_string())?))
}

fn int_to_string_2(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.toString")?;
    let radix = i32_arg(args, 1, "Integer.toString")?;
    Ok(Some(str_value(ctx, &radix_str(v.into(), radix))?))
}

fn int_to_string_inst(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Integer.toString")? {
        Value::Int(v) => Ok(Some(str_value(ctx, &v.to_string())?)),
        other => Err(icce(format!("Integer.toString: value is {other:?}"))),
    }
}

fn int_to_unsigned(ctx: &mut NativeCtx<'_>, args: &[Value], radix: u32) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.toUnsignedString")?;
    Ok(Some(str_value(ctx, &unsigned_radix_str(u64::from(v as u32), radix))?))
}
fn int_to_binary(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    int_to_unsigned(ctx, args, 2)
}
fn int_to_hex(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    int_to_unsigned(ctx, args, 16)
}
fn int_to_octal(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    int_to_unsigned(ctx, args, 8)
}

fn register_integer(reg: &mut NativeRegistry) {
    reg.register(INTEGER, "<init>", "(I)V", int_init);
    reg.register(INTEGER, "<init>", "(Ljava/lang/String;)V", |a, c| init_parsed(a, c, int_parse_1));
    reg.register(INTEGER, "valueOf", "(I)Ljava/lang/Integer;", int_value_of);
    reg.register(
        INTEGER,
        "valueOf",
        "(Ljava/lang/String;)Ljava/lang/Integer;",
        int_value_of_str,
    );
    reg.register(
        INTEGER,
        "valueOf",
        "(Ljava/lang/String;I)Ljava/lang/Integer;",
        int_value_of_str_radix,
    );
    reg.register(INTEGER, "parseInt", "(Ljava/lang/String;)I", int_parse_1);
    reg.register(
        INTEGER,
        "parseInt",
        "(Ljava/lang/String;I)I",
        int_parse_2,
    );
    reg.register(INTEGER, "toString", "(I)Ljava/lang/String;", int_to_string_1);
    reg.register(
        INTEGER,
        "toString",
        "(II)Ljava/lang/String;",
        int_to_string_2,
    );
    reg.register(
        INTEGER,
        "toString",
        "()Ljava/lang/String;",
        int_to_string_inst,
    );
    reg.register(
        INTEGER,
        "toBinaryString",
        "(I)Ljava/lang/String;",
        int_to_binary,
    );
    reg.register(INTEGER, "toHexString", "(I)Ljava/lang/String;", int_to_hex);
    reg.register(INTEGER, "toOctalString", "(I)Ljava/lang/String;", int_to_octal);
    reg.register(INTEGER, "intValue", "()I", int_int_value);
    reg.register(INTEGER, "longValue", "()J", int_long_value);
    reg.register(INTEGER, "floatValue", "()F", int_float_value);
    reg.register(INTEGER, "doubleValue", "()D", int_double_value);
    reg.register(INTEGER, "byteValue", "()B", int_byte_value);
    reg.register(INTEGER, "shortValue", "()S", int_short_value);
    reg.register(
        INTEGER,
        "compareTo",
        "(Ljava/lang/Integer;)I",
        int_compare_to,
    );
    reg.register(INTEGER, "compare", "(II)I", int_compare);
    reg.register(INTEGER, "equals", "(Ljava/lang/Object;)Z", int_equals);
    reg.register(INTEGER, "hashCode", "()I", int_hash_code);
    reg.register(
        INTEGER,
        "numberOfLeadingZeros",
        "(I)I",
        int_number_of_leading_zeros,
    );
    reg.register(
        INTEGER,
        "numberOfTrailingZeros",
        "(I)I",
        int_number_of_trailing_zeros,
    );
    reg.register(INTEGER, "bitCount", "(I)I", int_bit_count);
    reg.register(INTEGER, "signum", "(I)I", int_signum);
    reg.register(INTEGER, "reverse", "(I)I", int_reverse);
    reg.register(INTEGER, "rotateLeft", "(II)I", int_rotate_left);
    reg.register(INTEGER, "rotateRight", "(II)I", int_rotate_right);
}

fn int_value_of_str(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let out = int_parse(ctx, args, None)?;
    match out {
        Some(Value::Int(v)) => boxed(ctx, INTEGER, Value::Int(v)),
        _ => Err(icce("Integer.valueOf(String): parse produced no int".to_string())),
    }
}

fn int_value_of_str_radix(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    let radix = i32_arg(args, 1, "Integer.valueOf")?;
    let out = int_parse(ctx, args, Some(radix))?;
    match out {
        Some(Value::Int(v)) => boxed(ctx, INTEGER, Value::Int(v)),
        _ => Err(icce("Integer.valueOf(String, radix): parse produced no int".to_string())),
    }
}

fn int_int_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Integer.intValue")? {
        Value::Int(v) => Ok(Some(Value::Int(v))),
        other => Err(icce(format!("Integer.intValue: value is {other:?}"))),
    }
}
fn int_long_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Integer.longValue")? {
        Value::Int(v) => Ok(Some(Value::Long(i64::from(v)))),
        other => Err(icce(format!("Integer.longValue: value is {other:?}"))),
    }
}
fn int_float_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Integer.floatValue")? {
        Value::Int(v) => Ok(Some(Value::Float(v as f32))),
        other => Err(icce(format!("Integer.floatValue: value is {other:?}"))),
    }
}
fn int_double_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Integer.doubleValue")? {
        Value::Int(v) => Ok(Some(Value::Double(f64::from(v)))),
        other => Err(icce(format!("Integer.doubleValue: value is {other:?}"))),
    }
}
fn int_byte_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Integer.byteValue")? {
        Value::Int(v) => Ok(Some(Value::Int(v as i8 as i32))),
        other => Err(icce(format!("Integer.byteValue: value is {other:?}"))),
    }
}
fn int_short_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Integer.shortValue")? {
        Value::Int(v) => Ok(Some(Value::Int(v as i16 as i32))),
        other => Err(icce(format!("Integer.shortValue: value is {other:?}"))),
    }
}

fn int_compare_to(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let this = match recv_field(ctx, args, "Integer.compareTo")? {
        Value::Int(v) => v,
        other => return Err(icce(format!("Integer.compareTo: value is {other:?}"))),
    };
    let that = match arg_field(ctx, args, 1, "Integer.compareTo")? {
        Value::Int(v) => v,
        other => return Err(icce(format!("Integer.compareTo: argument is {other:?}"))),
    };
    Ok(Some(Value::Int(cmp_i32(this, that))))
}

fn cmp_i32(a: i32, b: i32) -> i32 {
    if a < b {
        -1
    } else if a > b {
        1
    } else {
        0
    }
}

fn int_compare(args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i32_arg(args, 0, "Integer.compare")?;
    let b = i32_arg(args, 1, "Integer.compare")?;
    Ok(Some(Value::Int(cmp_i32(a, b))))
}

fn int_equals(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let this = match recv_field(ctx, args, "Integer.equals")? {
        Value::Int(v) => v,
        other => return Err(icce(format!("Integer.equals: value is {other:?}"))),
    };
    let ok = match boxed_slot(ctx, args.get(1), INTEGER)? {
        Some(Value::Int(v)) => v == this,
        _ => false,
    };
    Ok(Some(Value::Int(i32::from(ok))))
}

fn is_box_of(ctx: &mut NativeCtx<'_>, obj: JRef, class: &str) -> Result<bool, JavaFault> {
    let m = ctx.machine();
    let id = m.obj_class_id(obj)?;
    Ok(m.class_name_is(id, class))
}

/// `None` if `v` is not a box of `class`.
pub(crate) fn boxed_slot(
    ctx: &mut NativeCtx<'_>,
    v: Option<&Value>,
    class: &str,
) -> Result<Option<Value>, JavaFault> {
    match v {
        Some(Value::Ref(obj)) if !obj.is_null() && is_box_of(ctx, *obj, class)? => {
            first_slot(ctx, *obj)
        }
        _ => Ok(None),
    }
}

fn int_hash_code(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Integer.hashCode")? {
        Value::Int(v) => Ok(Some(Value::Int(v))),
        other => Err(icce(format!("Integer.hashCode: value is {other:?}"))),
    }
}

fn int_number_of_leading_zeros(
    args: &[Value],
    _ctx: &mut NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.numberOfLeadingZeros")?;
    Ok(Some(Value::Int(v.leading_zeros() as i32)))
}
fn int_number_of_trailing_zeros(
    args: &[Value],
    _ctx: &mut NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.numberOfTrailingZeros")?;
    Ok(Some(Value::Int(if v == 0 {
        32
    } else {
        v.trailing_zeros() as i32
    })))
}
fn int_bit_count(args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.bitCount")?;
    Ok(Some(Value::Int(v.count_ones() as i32)))
}

fn int_signum(args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.signum")?;
    Ok(Some(Value::Int(if v < 0 {
        -1
    } else if v > 0 {
        1
    } else {
        0
    })))
}

fn int_reverse(args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.reverse")?;
    Ok(Some(Value::Int(v.reverse_bits())))
}

fn int_rotate_left(args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.rotateLeft")?;
    let shift = i32_arg(args, 1, "Integer.rotateLeft")?;
    Ok(Some(Value::Int(v.rotate_left((shift & 31) as u32))))
}

fn int_rotate_right(args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Integer.rotateRight")?;
    let shift = i32_arg(args, 1, "Integer.rotateRight")?;
    Ok(Some(Value::Int(v.rotate_right((shift & 31) as u32))))
}

fn long_class_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PRIVATE | ACCESS_FINAL, "value", "J");
    declare_type(&mut b);
    b.field(ACCESS_PRIVATE | ACCESS_STATIC, "cache", "[Ljava/lang/Long;");
    let pub_static_final = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL;
    b.field_const(pub_static_final, "MAX_VALUE", "J", ConstVal::Long(i64::MAX));
    b.field_const(pub_static_final, "MIN_VALUE", "J", ConstVal::Long(i64::MIN));
    b.field_const(pub_static_final, "SIZE", "I", ConstVal::Int(64));
    b.field_const(pub_static_final, "BYTES", "I", ConstVal::Int(8));
    for &(name, desc, statics) in LONG_METHODS {
        let access =
            ACCESS_PUBLIC | ACCESS_NATIVE | if statics { ACCESS_STATIC } else { 0 };
        b.method(access, name, desc);
    }
    crate::delegates::declare(&mut b, LONG);
    b.build_with_interfaces(LONG, Some(NUMBER), ACCESS_PUBLIC | ACCESS_FINAL | ACC_SUPER, &[COMPARABLE, SERIALIZABLE])
}

const LONG_METHODS: &[(&str, &str, bool)] = &[
    ("<init>", "(Ljava/lang/String;)V", false),
    ("<init>", "(J)V", false),
    ("valueOf", "(J)Ljava/lang/Long;", true),
    ("valueOf", "(Ljava/lang/String;)Ljava/lang/Long;", true),
    ("valueOf", "(Ljava/lang/String;I)Ljava/lang/Long;", true),
    ("parseLong", "(Ljava/lang/String;)J", true),
    ("parseLong", "(Ljava/lang/String;I)J", true),
    ("toString", "(J)Ljava/lang/String;", true),
    ("toString", "(JI)Ljava/lang/String;", true),
    ("toString", "()Ljava/lang/String;", false),
    ("toBinaryString", "(J)Ljava/lang/String;", true),
    ("toHexString", "(J)Ljava/lang/String;", true),
    ("toOctalString", "(J)Ljava/lang/String;", true),
    ("intValue", "()I", false),
    ("longValue", "()J", false),
    ("floatValue", "()F", false),
    ("doubleValue", "()D", false),
    ("byteValue", "()B", false),
    ("shortValue", "()S", false),
    ("compareTo", "(Ljava/lang/Long;)I", false),
    ("compareTo", "(Ljava/lang/Object;)I", false), // Body in `bridges.rs`.
    ("compare", "(JJ)I", true),
    ("equals", "(Ljava/lang/Object;)Z", false),
    ("hashCode", "()I", false),
];

fn long_init(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i64_arg(args, 1, "Long.<init>")?;
    let recv = init_recv(ctx, args, "Long.<init>")?;
    init_set(ctx, recv,  Value::Long(v),  "Long.<init>")?;
    Ok(None)
}

fn long_value_of(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i64_arg(args, 0, "Long.valueOf")?;
    if (-128..=127).contains(&v) {
        let cache = ensure_cache(ctx, LONG, "[Ljava/lang/Long;", -128, 127)?;
        let idx = (v as i32 + 128) as usize;
        return Ok(Some(cache_get(ctx, cache,  idx,  "Long.valueOf")?));
    }
    boxed(ctx, LONG, Value::Long(v))
}

fn long_parse(ctx: &mut NativeCtx<'_>, args: &[Value], radix: Option<i32>) -> Result<Option<Value>, JavaFault> {
    let s = match str_arg_opt(ctx, args, 0, "Long.parseLong")? {
        Some(s) => s,
        None => return Err(nfe("Cannot parse null string".to_string())),
    };
    let radix = radix.unwrap_or(10);
    radix_gate(radix)?;
    let v = parse_whole(&s, radix, i64::MIN, i64::MAX)?;
    Ok(Some(Value::Long(v)))
}

fn long_parse_1(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    long_parse(ctx, args, None)
}
fn long_parse_2(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    let radix = i32_arg(args, 1, "Long.parseLong")?;
    long_parse(ctx, args, Some(radix))
}

fn long_to_string_1(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i64_arg(args, 0, "Long.toString")?;
    Ok(Some(str_value(ctx, &v.to_string())?))
}
fn long_to_string_2(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i64_arg(args, 0, "Long.toString")?;
    let radix = i32_arg(args, 1, "Long.toString")?;
    Ok(Some(str_value(ctx, &radix_str(v, radix))?))
}
fn long_to_string_inst(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Long.toString")? {
        Value::Long(v) => Ok(Some(str_value(ctx, &v.to_string())?)),
        other => Err(icce(format!("Long.toString: value is {other:?}"))),
    }
}
fn long_to_unsigned(ctx: &mut NativeCtx<'_>, args: &[Value], radix: u32) -> Result<Option<Value>, JavaFault> {
    let v = i64_arg(args, 0, "Long.toUnsignedString")?;
    Ok(Some(str_value(ctx, &unsigned_radix_str(v as u64, radix))?))
}
fn long_to_binary(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    long_to_unsigned(ctx, args, 2)
}
fn long_to_hex(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    long_to_unsigned(ctx, args, 16)
}
fn long_to_octal(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    long_to_unsigned(ctx, args, 8)
}

fn register_long(reg: &mut NativeRegistry) {
    reg.register(LONG, "<init>", "(J)V", long_init);
    reg.register(LONG, "<init>", "(Ljava/lang/String;)V", |a, c| init_parsed(a, c, long_parse_1));
    reg.register(LONG, "valueOf", "(J)Ljava/lang/Long;", long_value_of);
    reg.register(
        LONG,
        "valueOf",
        "(Ljava/lang/String;)Ljava/lang/Long;",
        long_value_of_str,
    );
    reg.register(
        LONG,
        "valueOf",
        "(Ljava/lang/String;I)Ljava/lang/Long;",
        long_value_of_str_radix,
    );
    reg.register(LONG, "parseLong", "(Ljava/lang/String;)J", long_parse_1);
    reg.register(
        LONG,
        "parseLong",
        "(Ljava/lang/String;I)J",
        long_parse_2,
    );
    reg.register(LONG, "toString", "(J)Ljava/lang/String;", long_to_string_1);
    reg.register(LONG, "toString", "(JI)Ljava/lang/String;", long_to_string_2);
    reg.register(LONG, "toString", "()Ljava/lang/String;", long_to_string_inst);
    reg.register(LONG, "toBinaryString", "(J)Ljava/lang/String;", long_to_binary);
    reg.register(LONG, "toHexString", "(J)Ljava/lang/String;", long_to_hex);
    reg.register(LONG, "toOctalString", "(J)Ljava/lang/String;", long_to_octal);
    reg.register(LONG, "intValue", "()I", long_int_value);
    reg.register(LONG, "longValue", "()J", long_long_value);
    reg.register(LONG, "floatValue", "()F", long_float_value);
    reg.register(LONG, "doubleValue", "()D", long_double_value);
    reg.register(LONG, "byteValue", "()B", long_byte_value);
    reg.register(LONG, "shortValue", "()S", long_short_value);
    reg.register(LONG, "compareTo", "(Ljava/lang/Long;)I", long_compare_to);
    reg.register(LONG, "compare", "(JJ)I", long_compare);
    reg.register(LONG, "equals", "(Ljava/lang/Object;)Z", long_equals);
    reg.register(LONG, "hashCode", "()I", long_hash_code);
}

fn long_value_of_str(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match long_parse(ctx, args, None)? {
        Some(Value::Long(v)) => boxed(ctx, LONG, Value::Long(v)),
        _ => Err(icce("Long.valueOf(String): parse produced no long".to_string())),
    }
}
fn long_value_of_str_radix(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    let radix = i32_arg(args, 1, "Long.valueOf")?;
    match long_parse(ctx, args, Some(radix))? {
        Some(Value::Long(v)) => boxed(ctx, LONG, Value::Long(v)),
        _ => Err(icce("Long.valueOf(String, radix): parse produced no long".to_string())),
    }
}

fn long_int_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Long.intValue")? {
        Value::Long(v) => Ok(Some(Value::Int(v as i32))),
        other => Err(icce(format!("Long.intValue: value is {other:?}"))),
    }
}
fn long_long_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Long.longValue")? {
        Value::Long(v) => Ok(Some(Value::Long(v))),
        other => Err(icce(format!("Long.longValue: value is {other:?}"))),
    }
}
fn long_float_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Long.floatValue")? {
        Value::Long(v) => Ok(Some(Value::Float(v as f32))),
        other => Err(icce(format!("Long.floatValue: value is {other:?}"))),
    }
}
fn long_double_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Long.doubleValue")? {
        Value::Long(v) => Ok(Some(Value::Double(v as f64))),
        other => Err(icce(format!("Long.doubleValue: value is {other:?}"))),
    }
}
fn long_byte_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Long.byteValue")? {
        Value::Long(v) => Ok(Some(Value::Int(v as i8 as i32))),
        other => Err(icce(format!("Long.byteValue: value is {other:?}"))),
    }
}
fn long_short_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Long.shortValue")? {
        Value::Long(v) => Ok(Some(Value::Int(v as i16 as i32))),
        other => Err(icce(format!("Long.shortValue: value is {other:?}"))),
    }
}

fn long_compare_to(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let this = match recv_field(ctx, args, "Long.compareTo")? {
        Value::Long(v) => v,
        other => return Err(icce(format!("Long.compareTo: value is {other:?}"))),
    };
    let that = match arg_field(ctx, args, 1, "Long.compareTo")? {
        Value::Long(v) => v,
        other => return Err(icce(format!("Long.compareTo: argument is {other:?}"))),
    };
    Ok(Some(Value::Int(cmp_i64(this, that))))
}

fn cmp_i64(a: i64, b: i64) -> i32 {
    if a < b {
        -1
    } else if a > b {
        1
    } else {
        0
    }
}

fn long_compare(args: &[Value], _ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = i64_arg(args, 0, "Long.compare")?;
    let b = i64_arg(args, 1, "Long.compare")?;
    Ok(Some(Value::Int(cmp_i64(a, b))))
}

fn long_equals(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let this = match recv_field(ctx, args, "Long.equals")? {
        Value::Long(v) => v,
        other => return Err(icce(format!("Long.equals: value is {other:?}"))),
    };
    let ok = match boxed_slot(ctx, args.get(1), LONG)? {
        Some(Value::Long(v)) => v == this,
        _ => false,
    };
    Ok(Some(Value::Int(i32::from(ok))))
}

fn long_hash_code(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Long.hashCode")? {
        Value::Long(v) => {
            let u = v as u64;
            Ok(Some(Value::Int((u ^ (u >> 32)) as i32)))
        }
        other => Err(icce(format!("Long.hashCode: value is {other:?}"))),
    }
}

fn small_methods(class: &str, parse_name: &str, value_desc: &str) -> Vec<(String, String, bool)> {
    let box_name = format!("L{class};");
    // javac uses `S` or `B` in these descriptors, not `I`, and the VM matches them exactly.
    vec![
        ("<init>".to_string(), "(Ljava/lang/String;)V".to_string(), false),
        ("<init>".to_string(), format!("({value_desc})V"), false),
        ("valueOf".to_string(), format!("({value_desc}){box_name}"), true),
        (
            "valueOf".to_string(),
            format!("(Ljava/lang/String;){box_name}"),
            true,
        ),
        (
            "valueOf".to_string(),
            format!("(Ljava/lang/String;I){box_name}"),
            true,
        ),
        (
            parse_name.to_string(),
            format!("(Ljava/lang/String;){value_desc}"),
            true,
        ),
        (
            parse_name.to_string(),
            format!("(Ljava/lang/String;I){value_desc}"),
            true,
        ),
        (
            "toString".to_string(),
            format!("({value_desc})Ljava/lang/String;"),
            true,
        ),
        (
            "toString".to_string(),
            format!("({value_desc}I)Ljava/lang/String;"),
            true,
        ),
        (
            "toString".to_string(),
            "()Ljava/lang/String;".to_string(),
            false,
        ),
        ("intValue".to_string(), "()I".to_string(), false),
        ("longValue".to_string(), "()J".to_string(), false),
        ("floatValue".to_string(), "()F".to_string(), false),
        ("doubleValue".to_string(), "()D".to_string(), false),
        ("byteValue".to_string(), "()B".to_string(), false),
        ("shortValue".to_string(), "()S".to_string(), false),
        ("compareTo".to_string(), format!("({box_name})I"), false),
        // Body in `bridges.rs`.
        ("compareTo".to_string(), "(Ljava/lang/Object;)I".to_string(), false),
        (
            "compare".to_string(),
            format!("({value_desc}{value_desc})I"),
            true,
        ),
        (
            "equals".to_string(),
            "(Ljava/lang/Object;)Z".to_string(),
            false,
        ),
        ("hashCode".to_string(), "()I".to_string(), false),
    ]
}

fn small_class_bytes_with(class: &str, value_desc: &str, max: i32, min: i32, size: i32, bytes: i32, parse_name: &str) -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PRIVATE | ACCESS_FINAL, "value", value_desc);
    declare_type(&mut b);
    let cache_desc = format!("[L{class};");
    b.field(ACCESS_PRIVATE | ACCESS_STATIC, "cache", &cache_desc);
    let pub_static_final = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL;
    b.field_const(pub_static_final, "MAX_VALUE", value_desc, ConstVal::Int(max));
    b.field_const(pub_static_final, "MIN_VALUE", value_desc, ConstVal::Int(min));
    b.field_const(pub_static_final, "SIZE", "I", ConstVal::Int(size));
    b.field_const(pub_static_final, "BYTES", "I", ConstVal::Int(bytes));
    for (name, desc, statics) in &small_methods(class, parse_name, value_desc) {
        let access =
            ACCESS_PUBLIC | ACCESS_NATIVE | if *statics { ACCESS_STATIC } else { 0 };
        b.method(access, name, desc);
    }
    crate::delegates::declare(&mut b, class);
    b.build_with_interfaces(class, Some(NUMBER), ACCESS_PUBLIC | ACCESS_FINAL | ACC_SUPER, &[COMPARABLE, SERIALIZABLE])
}

fn short_class_bytes() -> Vec<u8> {
    small_class_bytes_with(SHORT, "S", 32767, -32768, 16, 2, "parseShort")
}
fn byte_class_bytes() -> Vec<u8> {
    small_class_bytes_with(BYTE, "B", 127, -128, 8, 1, "parseByte")
}

fn small_init(class: &'static str, args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let what = format!("{class}.<init>");
    let v = i32_arg(args, 1, &what)?;
    let recv = init_recv(ctx, args, &what)?;
    init_set(ctx, recv, Value::Int(v), &what)?;
    Ok(None)
}

fn small_value_of(class: &'static str, args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "valueOf")?;
    let (lo, hi) = (-128, 127);
    if (lo..=hi).contains(&v) {
        let cache_desc = format!("[L{class};");
        let cache = ensure_cache(ctx, class, &cache_desc, lo, hi)?;
        return Ok(Some(cache_get(ctx, cache,  (v - lo) as usize,  "valueOf")?));
    }
    boxed(ctx, class, Value::Int(v))
}

fn small_value_of_str(class: &'static str, args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let out = small_parse(ctx, class, args, None)?;
    match out {
        Some(Value::Int(v)) => boxed(ctx, class, Value::Int(v)),
        _ => Err(icce("valueOf(String): parse produced no int".to_string())),
    }
}

fn small_value_of_str_radix(class: &'static str, args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let radix = i32_arg(args, 1, "valueOf")?;
    let out = small_parse(ctx, class, args, Some(radix))?;
    match out {
        Some(Value::Int(v)) => boxed(ctx, class, Value::Int(v)),
        _ => Err(icce("valueOf(String, radix): parse produced no int".to_string())),
    }
}

fn small_parse(
    ctx: &mut NativeCtx<'_>,
    class: &'static str,
    args: &[Value],
    radix: Option<i32>,
) -> Result<Option<Value>, JavaFault> {
    let s = match str_arg_opt(ctx, args, 0, "parse")? {
        Some(s) => s,
        None => return Err(nfe("Cannot parse null string".to_string())),
    };
    let radix = radix.unwrap_or(10);
    radix_gate(radix)?;
    let v = parse_int(&s, radix)?;
    let (lo, hi) = if class == BYTE {
        (i32::from(i8::MIN), i32::from(i8::MAX))
    } else {
        (i32::from(i16::MIN), i32::from(i16::MAX))
    };
    if v < lo || v > hi {
        return Err(nfe(format!(
            "Value out of range. Value:\"{s}\" Radix:{radix}"
        )));
    }
    Ok(Some(Value::Int(v)))
}

fn small_parse_1(class: &'static str, args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    small_parse(ctx, class, args, None)
}
fn small_parse_2(class: &'static str, args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let _ = ctx;
    let radix = i32_arg(args, 1, "parse")?;
    small_parse(ctx, class, args, Some(radix))
}

fn register_small(reg: &mut NativeRegistry, class: &'static str, parse_name: &'static str, value_desc: &'static str) {
    let box_name = format!("L{class};");
    let value_of_desc = format!("({value_desc}){box_name}");
    let value_of_str_desc = format!("(Ljava/lang/String;){box_name}");
    let value_of_str_radix_desc = format!("(Ljava/lang/String;I){box_name}");
    let compare_to_desc = format!("({box_name})I");

    let vo = move |args: &[Value], ctx: &mut NativeCtx<'_>| small_value_of(class, args, ctx);
    let vos = move |args: &[Value], ctx: &mut NativeCtx<'_>| small_value_of_str(class, args, ctx);
    let vosr = move |args: &[Value], ctx: &mut NativeCtx<'_>| {
        small_value_of_str_radix(class, args, ctx)
    };
    let p1 = move |args: &[Value], ctx: &mut NativeCtx<'_>| small_parse_1(class, args, ctx);
    let p2 = move |args: &[Value], ctx: &mut NativeCtx<'_>| small_parse_2(class, args, ctx);
    let ini = move |args: &[Value], ctx: &mut NativeCtx<'_>| small_init(class, args, ctx);

    let init_desc = format!("({value_desc})V");
    reg.register(class, "<init>", &init_desc, ini);
    reg.register(class, "<init>", "(Ljava/lang/String;)V", move |args, ctx| {
        let value = small_parse_1(class, &args[1..], ctx)?.unwrap_or(Value::Int(0));
        small_init(class, &[args[0].clone(), value], ctx)
    });
    reg.register(class, "valueOf", &value_of_desc, vo);
    reg.register(class, "valueOf", &value_of_str_desc, vos);
    reg.register(class, "valueOf", &value_of_str_radix_desc, vosr);
    let parse_desc = format!("(Ljava/lang/String;){value_desc}");
    let parse_radix_desc = format!("(Ljava/lang/String;I){value_desc}");
    reg.register(class, parse_name, &parse_desc, p1);
    reg.register(class, parse_name, &parse_radix_desc, p2);
    let to_s_desc = format!("({value_desc})Ljava/lang/String;");
    let to_s_radix_desc = format!("({value_desc}I)Ljava/lang/String;");
    reg.register(class, "toString", &to_s_desc, |args, ctx| {
        let v = i32_arg(args, 0, "toString")?;
        Ok(Some(str_value(ctx, &v.to_string())?))
    });
    reg.register(class, "toString", &to_s_radix_desc, |args, ctx| {
        let v = i32_arg(args, 0, "toString")?;
        let radix = i32_arg(args, 1, "toString")?;
        Ok(Some(str_value(ctx, &radix_str(v.into(), radix))?))
    });
    reg.register(class, "toString", "()Ljava/lang/String;", |args, ctx| {
        match recv_field(ctx, args, "toString")? {
            Value::Int(v) => Ok(Some(str_value(ctx, &v.to_string())?)),
            other => Err(icce(format!("toString: value is {other:?}"))),
        }
    });
    reg.register(class, "intValue", "()I", |args, ctx| {
        match recv_field(ctx, args, "intValue")? {
            Value::Int(v) => Ok(Some(Value::Int(v))),
            other => Err(icce(format!("intValue: value is {other:?}"))),
        }
    });
    reg.register(class, "longValue", "()J", |args, ctx| {
        match recv_field(ctx, args, "longValue")? {
            Value::Int(v) => Ok(Some(Value::Long(i64::from(v)))),
            other => Err(icce(format!("longValue: value is {other:?}"))),
        }
    });
    reg.register(class, "floatValue", "()F", |args, ctx| {
        match recv_field(ctx, args, "floatValue")? {
            Value::Int(v) => Ok(Some(Value::Float(v as f32))),
            other => Err(icce(format!("floatValue: value is {other:?}"))),
        }
    });
    reg.register(class, "doubleValue", "()D", |args, ctx| {
        match recv_field(ctx, args, "doubleValue")? {
            Value::Int(v) => Ok(Some(Value::Double(f64::from(v)))),
            other => Err(icce(format!("doubleValue: value is {other:?}"))),
        }
    });
    reg.register(class, "byteValue", "()B", |args, ctx| {
        match recv_field(ctx, args, "byteValue")? {
            Value::Int(v) => Ok(Some(Value::Int(v as i8 as i32))),
            other => Err(icce(format!("byteValue: value is {other:?}"))),
        }
    });
    reg.register(class, "shortValue", "()S", |args, ctx| {
        match recv_field(ctx, args, "shortValue")? {
            Value::Int(v) => Ok(Some(Value::Int(v as i16 as i32))),
            other => Err(icce(format!("shortValue: value is {other:?}"))),
        }
    });
    reg.register(class, "compareTo", &compare_to_desc, move |args, ctx| {
        let this = match recv_field(ctx, args, "compareTo")? {
            Value::Int(v) => v,
            other => return Err(icce(format!("compareTo: value is {other:?}"))),
        };
        let that = match arg_field(ctx, args, 1, "compareTo")? {
            Value::Int(v) => v,
            other => return Err(icce(format!("compareTo: argument is {other:?}"))),
        };
        Ok(Some(Value::Int(cmp_i32(this, that))))
    });
    let compare_desc = format!("({value_desc}{value_desc})I");
    reg.register(class, "compare", &compare_desc, |args, _ctx| {
        let a = i32_arg(args, 0, "compare")?;
        let b = i32_arg(args, 1, "compare")?;
        Ok(Some(Value::Int(cmp_i32(a, b))))
    });
    reg.register(class, "equals", "(Ljava/lang/Object;)Z", move |args, ctx| {
        let this = match recv_field(ctx, args, "equals")? {
            Value::Int(v) => v,
            other => return Err(icce(format!("equals: value is {other:?}"))),
        };
        let ok = match boxed_slot(ctx, args.get(1), class)? {
            Some(Value::Int(v)) => v == this,
            _ => false,
        };
        Ok(Some(Value::Int(i32::from(ok))))
    });
    reg.register(class, "hashCode", "()I", |args, ctx| {
        match recv_field(ctx, args, "hashCode")? {
            Value::Int(v) => Ok(Some(Value::Int(v))),
            other => Err(icce(format!("hashCode: value is {other:?}"))),
        }
    });
}

fn double_class_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PRIVATE | ACCESS_FINAL, "value", "D");
    declare_type(&mut b);
    let pub_static_final = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL;
    b.field_const(pub_static_final, "MAX_VALUE", "D", ConstVal::Double(f64::MAX));
    b.field_const(pub_static_final, "MIN_VALUE", "D", ConstVal::Double(f64::from_bits(1)));
    b.field_const(pub_static_final, "MIN_NORMAL", "D", ConstVal::Double(f64::MIN_POSITIVE));
    b.field_const(pub_static_final, "MIN_EXPONENT", "I", ConstVal::Int(-1022));
    b.field_const(pub_static_final, "MAX_EXPONENT", "I", ConstVal::Int(1023));
    b.field_const(
        pub_static_final,
        "NaN",
        "D",
        ConstVal::Double(f64::NAN),
    );
    b.field_const(
        pub_static_final,
        "POSITIVE_INFINITY",
        "D",
        ConstVal::Double(f64::INFINITY),
    );
    b.field_const(
        pub_static_final,
        "NEGATIVE_INFINITY",
        "D",
        ConstVal::Double(f64::NEG_INFINITY),
    );
    b.field_const(pub_static_final, "SIZE", "I", ConstVal::Int(64));
    b.field_const(pub_static_final, "BYTES", "I", ConstVal::Int(8));
    for &(name, desc, statics) in DOUBLE_METHODS {
        let access =
            ACCESS_PUBLIC | ACCESS_NATIVE | if statics { ACCESS_STATIC } else { 0 };
        b.method(access, name, desc);
    }
    crate::delegates::declare(&mut b, DOUBLE);
    b.build_with_interfaces(DOUBLE, Some(NUMBER), ACCESS_PUBLIC | ACCESS_FINAL | ACC_SUPER, &[COMPARABLE, SERIALIZABLE])
}

const DOUBLE_METHODS: &[(&str, &str, bool)] = &[
    ("<init>", "(Ljava/lang/String;)V", false),
    ("<init>", "(D)V", false),
    ("valueOf", "(D)Ljava/lang/Double;", true),
    ("valueOf", "(Ljava/lang/String;)Ljava/lang/Double;", true),
    ("parseDouble", "(Ljava/lang/String;)D", true),
    ("toString", "(D)Ljava/lang/String;", true),
    ("toString", "()Ljava/lang/String;", false),
    ("doubleToRawLongBits", "(D)J", true),
    ("doubleToLongBits", "(D)J", true),
    ("longBitsToDouble", "(J)D", true),
    ("isNaN", "(D)Z", true),
    ("isInfinite", "(D)Z", true),
    ("intValue", "()I", false),
    ("longValue", "()J", false),
    ("floatValue", "()F", false),
    ("doubleValue", "()D", false),
    ("byteValue", "()B", false),
    ("shortValue", "()S", false),
    ("compareTo", "(Ljava/lang/Double;)I", false),
    ("compareTo", "(Ljava/lang/Object;)I", false), // Body in `bridges.rs`.
    ("compare", "(DD)I", true),
    ("equals", "(Ljava/lang/Object;)Z", false),
    ("hashCode", "()I", false),
];

fn float_class_bytes_real() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PRIVATE | ACCESS_FINAL, "value", "F");
    declare_type(&mut b);
    let pub_static_final = ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL;
    b.field_const(pub_static_final, "MAX_VALUE", "F", ConstVal::Float(f32::MAX));
    b.field_const(pub_static_final, "MIN_VALUE", "F", ConstVal::Float(f32::from_bits(1)));
    b.field_const(pub_static_final, "MIN_NORMAL", "F", ConstVal::Float(f32::MIN_POSITIVE));
    b.field_const(pub_static_final, "MIN_EXPONENT", "I", ConstVal::Int(-126));
    b.field_const(pub_static_final, "MAX_EXPONENT", "I", ConstVal::Int(127));
    b.field_const(pub_static_final, "NaN", "F", ConstVal::Float(f32::NAN));
    b.field_const(
        pub_static_final,
        "POSITIVE_INFINITY",
        "F",
        ConstVal::Float(f32::INFINITY),
    );
    b.field_const(
        pub_static_final,
        "NEGATIVE_INFINITY",
        "F",
        ConstVal::Float(f32::NEG_INFINITY),
    );
    b.field_const(pub_static_final, "SIZE", "I", ConstVal::Int(32));
    b.field_const(pub_static_final, "BYTES", "I", ConstVal::Int(4));
    for &(name, desc, statics) in FLOAT_METHODS {
        let access =
            ACCESS_PUBLIC | ACCESS_NATIVE | if statics { ACCESS_STATIC } else { 0 };
        b.method(access, name, desc);
    }
    crate::delegates::declare(&mut b, FLOAT);
    b.build_with_interfaces(FLOAT, Some(NUMBER), ACCESS_PUBLIC | ACCESS_FINAL | ACC_SUPER, &[COMPARABLE, SERIALIZABLE])
}

const FLOAT_METHODS: &[(&str, &str, bool)] = &[
    ("<init>", "(Ljava/lang/String;)V", false),
    ("<init>", "(D)V", false),
    ("<init>", "(F)V", false),
    ("valueOf", "(F)Ljava/lang/Float;", true),
    ("valueOf", "(Ljava/lang/String;)Ljava/lang/Float;", true),
    ("parseFloat", "(Ljava/lang/String;)F", true),
    ("toString", "(F)Ljava/lang/String;", true),
    ("toString", "()Ljava/lang/String;", false),
    ("floatToRawIntBits", "(F)I", true),
    ("floatToIntBits", "(F)I", true),
    ("intBitsToFloat", "(I)F", true),
    ("isNaN", "(F)Z", true),
    ("isInfinite", "(F)Z", true),
    ("intValue", "()I", false),
    ("longValue", "()J", false),
    ("floatValue", "()F", false),
    ("doubleValue", "()D", false),
    ("byteValue", "()B", false),
    ("shortValue", "()S", false),
    ("compareTo", "(Ljava/lang/Float;)I", false),
    ("compareTo", "(Ljava/lang/Object;)I", false), // Body in `bridges.rs`.
    ("compare", "(FF)I", true),
    ("equals", "(Ljava/lang/Object;)Z", false),
    ("hashCode", "()I", false),
];

fn double_init(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = f64_arg(args, 1, "Double.<init>")?;
    let recv = init_recv(ctx, args, "Double.<init>")?;
    init_set(ctx, recv,  Value::Double(v),  "Double.<init>")?;
    Ok(None)
}
fn float_init(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = f32_arg(args, 1, "Float.<init>")?;
    let recv = init_recv(ctx, args, "Float.<init>")?;
    init_set(ctx, recv,  Value::Float(v),  "Float.<init>")?;
    Ok(None)
}

fn double_value_of(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = f64_arg(args, 0, "Double.valueOf")?;
    boxed(ctx, DOUBLE, Value::Double(v))
}
fn float_value_of(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = f32_arg(args, 0, "Float.valueOf")?;
    boxed(ctx, FLOAT, Value::Float(v))
}

fn double_value_of_str(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let s = match str_arg_opt(ctx, args, 0, "Double.valueOf")? {
        Some(s) => s,
        None => return Err(JavaFault::NullPointerException),
    };
    match crate::floatparse::parse_double(&s) {
        Ok(v) => boxed(ctx, DOUBLE, Value::Double(v)),
        Err(e) => Err(float_nfe(&s, &e)),
    }
}
fn float_value_of_str(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let s = match str_arg_opt(ctx, args, 0, "Float.valueOf")? {
        Some(s) => s,
        None => return Err(JavaFault::NullPointerException),
    };
    match crate::floatparse::parse_float(&s) {
        Ok(v) => boxed(ctx, FLOAT, Value::Float(v)),
        Err(e) => Err(float_nfe(&s, &e)),
    }
}

/// The message shows the input untrimmed.
fn float_nfe(s: &str, e: &crate::floatparse::ScanErr) -> JavaFault {
    match e {
        crate::floatparse::ScanErr::Empty => nfe("empty String".to_string()),
        crate::floatparse::ScanErr::MultiplePoints => nfe("multiple points".to_string()),
        crate::floatparse::ScanErr::ForInput => {
            nfe(format!("For input string: \"{s}\""))
        }
    }
}

fn double_parse(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let s = match str_arg_opt(ctx, args, 0, "Double.parseDouble")? {
        Some(s) => s,
        None => return Err(JavaFault::NullPointerException),
    };
    match crate::floatparse::parse_double(&s) {
        Ok(v) => Ok(Some(Value::Double(v))),
        Err(e) => Err(float_nfe(&s, &e)),
    }
}
fn float_parse(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let s = match str_arg_opt(ctx, args, 0, "Float.parseFloat")? {
        Some(s) => s,
        None => return Err(JavaFault::NullPointerException),
    };
    match crate::floatparse::parse_float(&s) {
        Ok(v) => Ok(Some(Value::Float(v))),
        Err(e) => Err(float_nfe(&s, &e)),
    }
}

fn double_to_string_static(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = f64_arg(args, 0, "Double.toString")?;
    Ok(Some(str_value(ctx, &double_to_string(v))?))
}
fn float_to_string_static(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = f32_arg(args, 0, "Float.toString")?;
    Ok(Some(str_value(ctx, &float_to_string(v))?))
}
fn double_to_string_inst(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Double.toString")? {
        Value::Double(v) => Ok(Some(str_value(ctx, &double_to_string(v))?)),
        other => Err(icce(format!("Double.toString: value is {other:?}"))),
    }
}
fn float_to_string_inst(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Float.toString")? {
        Value::Float(v) => Ok(Some(str_value(ctx, &float_to_string(v))?)),
        other => Err(icce(format!("Float.toString: value is {other:?}"))),
    }
}

fn register_double(reg: &mut NativeRegistry) {
    reg.register(DOUBLE, "<init>", "(D)V", double_init);
    reg.register(DOUBLE, "<init>", "(Ljava/lang/String;)V", |a, c| init_parsed(a, c, double_parse));
    reg.register(DOUBLE, "valueOf", "(D)Ljava/lang/Double;", double_value_of);
    reg.register(
        DOUBLE,
        "valueOf",
        "(Ljava/lang/String;)Ljava/lang/Double;",
        double_value_of_str,
    );
    reg.register(DOUBLE, "parseDouble", "(Ljava/lang/String;)D", double_parse);
    reg.register(
        DOUBLE,
        "toString",
        "(D)Ljava/lang/String;",
        double_to_string_static,
    );
    reg.register(
        DOUBLE,
        "toString",
        "()Ljava/lang/String;",
        double_to_string_inst,
    );
    reg.register(
        DOUBLE,
        "doubleToRawLongBits",
        "(D)J",
        |args, _ctx| {
            let v = f64_arg(args, 0, "doubleToRawLongBits")?;
            Ok(Some(Value::Long(v.to_bits() as i64)))
        },
    );
    reg.register(DOUBLE, "doubleToLongBits", "(D)J", |args, _ctx| {
        let v = f64_arg(args, 0, "doubleToLongBits")?;
        let bits = if v.is_nan() {
            f64::from_bits(0x7ff8_0000_0000_0000).to_bits()
        } else {
            v.to_bits()
        };
        Ok(Some(Value::Long(bits as i64)))
    });
    reg.register(
        DOUBLE,
        "longBitsToDouble",
        "(J)D",
        |args, _ctx| {
            let v = i64_arg(args, 0, "longBitsToDouble")?;
            Ok(Some(Value::Double(f64::from_bits(v as u64))))
        },
    );
    reg.register(DOUBLE, "isNaN", "(D)Z", |args, _ctx| {
        let v = f64_arg(args, 0, "isNaN")?;
        Ok(Some(Value::Int(i32::from(v.is_nan()))))
    });
    reg.register(DOUBLE, "isInfinite", "(D)Z", |args, _ctx| {
        let v = f64_arg(args, 0, "isInfinite")?;
        Ok(Some(Value::Int(i32::from(v.is_infinite()))))
    });
    register_double_unboxers(reg);
    reg.register(
        DOUBLE,
        "compareTo",
        "(Ljava/lang/Double;)I",
        |args, ctx| {
            let this = match recv_field(ctx, args, "compareTo")? {
                Value::Double(v) => v,
                other => return Err(icce(format!("compareTo: value is {other:?}"))),
            };
            let that = match arg_field(ctx, args, 1, "compareTo")? {
                Value::Double(v) => v,
                other => return Err(icce(format!("compareTo: argument is {other:?}"))),
            };
            Ok(Some(Value::Int(cmp_f64(this, that))))
        },
    );
    reg.register(DOUBLE, "compare", "(DD)I", |args, _ctx| {
        let a = f64_arg(args, 0, "compare")?;
        let b = f64_arg(args, 1, "compare")?;
        Ok(Some(Value::Int(cmp_f64(a, b))))
    });
    reg.register(DOUBLE, "equals", "(Ljava/lang/Object;)Z", |args, ctx| {
        let this = match recv_field(ctx, args, "equals")? {
            Value::Double(v) => v,
            other => return Err(icce(format!("equals: value is {other:?}"))),
        };
        let ok = match boxed_slot(ctx, args.get(1), DOUBLE)? {
            // By bits: NaN equals NaN, and 0.0 differs from -0.0.
            Some(Value::Double(v)) => dbits(v) == dbits(this),
            _ => false,
        };
        Ok(Some(Value::Int(i32::from(ok))))
    });
    reg.register(DOUBLE, "hashCode", "()I", |args, ctx| {
        match recv_field(ctx, args, "hashCode")? {
            Value::Double(v) => {
                let bits = dbits(v);
                Ok(Some(Value::Int((bits ^ (bits >> 32)) as i32)))
            }
            other => Err(icce(format!("hashCode: value is {other:?}"))),
        }
    });
}

/// `doubleToLongBits`: every NaN gives the same bits.
fn dbits(d: f64) -> u64 {
    if d.is_nan() {
        0x7ff8_0000_0000_0000
    } else {
        d.to_bits()
    }
}
fn fbits(f: f32) -> u32 {
    if f.is_nan() {
        0x7fc0_0000
    } else {
        f.to_bits()
    }
}

/// NaN ranks above everything, and -0.0 below 0.0.
fn cmp_f64(a: f64, b: f64) -> i32 {
    if a < b {
        -1
    } else if a > b {
        1
    } else if a.is_nan() {
        if b.is_nan() {
            0
        } else {
            1
        }
    } else if b.is_nan() {
        -1
    } else {
        // Only 0.0 and -0.0 get here with different bits, and -0.0 has the larger ones.
        let ab = dbits(a);
        let bb = dbits(b);
        if ab == bb {
            0
        } else if ab < bb {
            1 // a=+0.0, b=-0.0
        } else {
            -1 // a=-0.0, b=+0.0
        }
    }
}
fn cmp_f32(a: f32, b: f32) -> i32 {
    if a < b {
        -1
    } else if a > b {
        1
    } else if a.is_nan() {
        if b.is_nan() {
            0
        } else {
            1
        }
    } else if b.is_nan() {
        -1
    } else {
        let ab = fbits(a);
        let bb = fbits(b);
        if ab == bb {
            0
        } else if ab < bb {
            1
        } else {
            -1
        }
    }
}

fn register_double_unboxers(reg: &mut NativeRegistry) {
    reg.register(DOUBLE, "intValue", "()I", |args, ctx| {
        match recv_field(ctx, args, "intValue")? {
            Value::Double(v) => Ok(Some(Value::Int(v as i32))),
            other => Err(icce(format!("intValue: value is {other:?}"))),
        }
    });
    reg.register(DOUBLE, "longValue", "()J", |args, ctx| {
        match recv_field(ctx, args, "longValue")? {
            Value::Double(v) => Ok(Some(Value::Long(v as i64))),
            other => Err(icce(format!("longValue: value is {other:?}"))),
        }
    });
    reg.register(DOUBLE, "floatValue", "()F", |args, ctx| {
        match recv_field(ctx, args, "floatValue")? {
            Value::Double(v) => Ok(Some(Value::Float(v as f32))),
            other => Err(icce(format!("floatValue: value is {other:?}"))),
        }
    });
    reg.register(DOUBLE, "doubleValue", "()D", |args, ctx| {
        match recv_field(ctx, args, "doubleValue")? {
            Value::Double(v) => Ok(Some(Value::Double(v))),
            other => Err(icce(format!("doubleValue: value is {other:?}"))),
        }
    });
    reg.register(DOUBLE, "byteValue", "()B", |args, ctx| {
        match recv_field(ctx, args, "byteValue")? {
            Value::Double(v) => Ok(Some(Value::Int(v as i8 as i32))),
            other => Err(icce(format!("byteValue: value is {other:?}"))),
        }
    });
    reg.register(DOUBLE, "shortValue", "()S", |args, ctx| {
        match recv_field(ctx, args, "shortValue")? {
            Value::Double(v) => Ok(Some(Value::Int(v as i16 as i32))),
            other => Err(icce(format!("shortValue: value is {other:?}"))),
        }
    });
}

fn register_float(reg: &mut NativeRegistry) {
    reg.register(FLOAT, "<init>", "(F)V", float_init);
    reg.register(FLOAT, "<init>", "(Ljava/lang/String;)V", |a, c| init_parsed(a, c, float_parse));
    reg.register(FLOAT, "<init>", "(D)V", |a, c| {
        init_parsed(a, c, |a, _| Ok(Some(Value::Float(f64_arg(a, 0, "Float.<init>")? as f32))))
    });
    reg.register(FLOAT, "valueOf", "(F)Ljava/lang/Float;", float_value_of);
    reg.register(
        FLOAT,
        "valueOf",
        "(Ljava/lang/String;)Ljava/lang/Float;",
        float_value_of_str,
    );
    reg.register(FLOAT, "parseFloat", "(Ljava/lang/String;)F", float_parse);
    reg.register(
        FLOAT,
        "toString",
        "(F)Ljava/lang/String;",
        float_to_string_static,
    );
    reg.register(
        FLOAT,
        "toString",
        "()Ljava/lang/String;",
        float_to_string_inst,
    );
    reg.register(FLOAT, "floatToRawIntBits", "(F)I", |args, _ctx| {
        let v = f32_arg(args, 0, "floatToRawIntBits")?;
        Ok(Some(Value::Int(v.to_bits() as i32)))
    });
    reg.register(FLOAT, "floatToIntBits", "(F)I", |args, _ctx| {
        let v = f32_arg(args, 0, "floatToIntBits")?;
        Ok(Some(Value::Int(fbits(v) as i32)))
    });
    reg.register(FLOAT, "intBitsToFloat", "(I)F", |args, _ctx| {
        let v = i32_arg(args, 0, "intBitsToFloat")?;
        Ok(Some(Value::Float(f32::from_bits(v as u32))))
    });
    reg.register(FLOAT, "isNaN", "(F)Z", |args, _ctx| {
        let v = f32_arg(args, 0, "isNaN")?;
        Ok(Some(Value::Int(i32::from(v.is_nan()))))
    });
    reg.register(FLOAT, "isInfinite", "(F)Z", |args, _ctx| {
        let v = f32_arg(args, 0, "isInfinite")?;
        Ok(Some(Value::Int(i32::from(v.is_infinite()))))
    });
    reg.register(FLOAT, "intValue", "()I", |args, ctx| {
        match recv_field(ctx, args, "intValue")? {
            Value::Float(v) => Ok(Some(Value::Int(v as i32))),
            other => Err(icce(format!("intValue: value is {other:?}"))),
        }
    });
    reg.register(FLOAT, "longValue", "()J", |args, ctx| {
        match recv_field(ctx, args, "longValue")? {
            Value::Float(v) => Ok(Some(Value::Long(v as i64))),
            other => Err(icce(format!("longValue: value is {other:?}"))),
        }
    });
    reg.register(FLOAT, "floatValue", "()F", |args, ctx| {
        match recv_field(ctx, args, "floatValue")? {
            Value::Float(v) => Ok(Some(Value::Float(v))),
            other => Err(icce(format!("floatValue: value is {other:?}"))),
        }
    });
    reg.register(FLOAT, "doubleValue", "()D", |args, ctx| {
        match recv_field(ctx, args, "doubleValue")? {
            Value::Float(v) => Ok(Some(Value::Double(f64::from(v)))),
            other => Err(icce(format!("doubleValue: value is {other:?}"))),
        }
    });
    reg.register(FLOAT, "byteValue", "()B", |args, ctx| {
        match recv_field(ctx, args, "byteValue")? {
            Value::Float(v) => Ok(Some(Value::Int(v as i8 as i32))),
            other => Err(icce(format!("byteValue: value is {other:?}"))),
        }
    });
    reg.register(FLOAT, "shortValue", "()S", |args, ctx| {
        match recv_field(ctx, args, "shortValue")? {
            Value::Float(v) => Ok(Some(Value::Int(v as i16 as i32))),
            other => Err(icce(format!("shortValue: value is {other:?}"))),
        }
    });
    reg.register(
        FLOAT,
        "compareTo",
        "(Ljava/lang/Float;)I",
        |args, ctx| {
            let this = match recv_field(ctx, args, "compareTo")? {
                Value::Float(v) => v,
                other => return Err(icce(format!("compareTo: value is {other:?}"))),
            };
            let that = match arg_field(ctx, args, 1, "compareTo")? {
                Value::Float(v) => v,
                other => return Err(icce(format!("compareTo: argument is {other:?}"))),
            };
            Ok(Some(Value::Int(cmp_f32(this, that))))
        },
    );
    reg.register(FLOAT, "compare", "(FF)I", |args, _ctx| {
        let a = f32_arg(args, 0, "compare")?;
        let b = f32_arg(args, 1, "compare")?;
        Ok(Some(Value::Int(cmp_f32(a, b))))
    });
    reg.register(FLOAT, "equals", "(Ljava/lang/Object;)Z", |args, ctx| {
        let this = match recv_field(ctx, args, "equals")? {
            Value::Float(v) => v,
            other => return Err(icce(format!("equals: value is {other:?}"))),
        };
        let ok = match boxed_slot(ctx, args.get(1), FLOAT)? {
            Some(Value::Float(v)) => fbits(v) == fbits(this),
            _ => false,
        };
        Ok(Some(Value::Int(i32::from(ok))))
    });
    reg.register(FLOAT, "hashCode", "()I", |args, ctx| {
        match recv_field(ctx, args, "hashCode")? {
            Value::Float(v) => {
                let bits = fbits(v) as u64;
                Ok(Some(Value::Int((bits ^ (bits >> 32)) as i32)))
            }
            other => Err(icce(format!("hashCode: value is {other:?}"))),
        }
    });
}

fn boolean_class_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    b.field(ACCESS_PRIVATE | ACCESS_FINAL, "value", "Z");
    declare_type(&mut b);
    b.field(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL, "TRUE", "Ljava/lang/Boolean;");
    b.field(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL, "FALSE", "Ljava/lang/Boolean;");
    for &(name, desc, statics) in BOOLEAN_METHODS {
        let access =
            ACCESS_PUBLIC | ACCESS_NATIVE | if statics { ACCESS_STATIC } else { 0 };
        b.method(access, name, desc);
    }
    crate::delegates::declare(&mut b, BOOLEAN);
    b.build_with_interfaces(
        BOOLEAN,
        Some("java/lang/Object"),
        ACCESS_PUBLIC | ACCESS_FINAL | ACC_SUPER,
        &[COMPARABLE, SERIALIZABLE],
    )
}

const BOOLEAN_METHODS: &[(&str, &str, bool)] = &[
    ("<init>", "(Ljava/lang/String;)V", false),
    ("<init>", "(Z)V", false),
    ("valueOf", "(Z)Ljava/lang/Boolean;", true),
    ("parseBoolean", "(Ljava/lang/String;)Z", true),
    ("toString", "(Z)Ljava/lang/String;", true),
    ("toString", "()Ljava/lang/String;", false),
    ("booleanValue", "()Z", false),
    ("compareTo", "(Ljava/lang/Boolean;)I", false),
    // Body in `bridges.rs`.
    ("compareTo", "(Ljava/lang/Object;)I", false),
    ("equals", "(Ljava/lang/Object;)Z", false),
    ("hashCode", "()I", false),
];

/// Also run by the class initializer hook, so that `getstatic` never sees null. Without the hook
/// the first use builds them.
pub(crate) fn boolean_singletons(ctx: &mut NativeCtx<'_>) -> Result<(JRef, JRef), JavaFault> {
    let mut need = false;
    for name in ["TRUE", "FALSE"] {
        let cur = ctx
            .get_static(BOOLEAN, name, "Ljava/lang/Boolean;")
            .unwrap_or(Value::Ref(JRef::NULL));
        if !matches!(cur, Value::Ref(r) if !r.is_null()) {
            need = true;
            break;
        }
    }
    if need {
        let t = box_value(ctx, BOOLEAN, Value::Int(1))?;
        let f = box_value(ctx, BOOLEAN, Value::Int(0))?;
        ctx.set_static(
            BOOLEAN,
            "TRUE",
            "Ljava/lang/Boolean;",
            Value::Ref(t),
        )?;
        ctx.set_static(
            BOOLEAN,
            "FALSE",
            "Ljava/lang/Boolean;",
            Value::Ref(f),
        )?;
        Ok((t, f))
    } else {
        let t = ctx.get_static(BOOLEAN, "TRUE", "Ljava/lang/Boolean;")?;
        let f = ctx.get_static(BOOLEAN, "FALSE", "Ljava/lang/Boolean;")?;
        match (t, f) {
            (Value::Ref(t), Value::Ref(f)) => Ok((t, f)),
            _ => Err(icce("Boolean singletons are not boxes".to_string())),
        }
    }
}

fn boolean_init(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 1, "Boolean.<init>")?;
    let recv = init_recv(ctx, args, "Boolean.<init>")?;
    init_set(ctx, recv,  Value::Int(i32::from(v != 0)),  "Boolean.<init>")?;
    Ok(None)
}

fn boolean_value_of(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Boolean.valueOf")?;
    let (t, f) = boolean_singletons(ctx)?;
    Ok(Some(Value::Ref(if v != 0 { t } else { f })))
}

fn boolean_parse(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let ok = match str_arg_opt(ctx, args, 0, "Boolean.parseBoolean")? {
        Some(s) => s.eq_ignore_ascii_case("true"),
        None => false,
    };
    Ok(Some(Value::Int(i32::from(ok))))
}

fn boolean_to_string_static(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let v = i32_arg(args, 0, "Boolean.toString")?;
    Ok(Some(str_value(ctx, if v != 0 { "true" } else { "false" })?))
}
fn boolean_to_string_inst(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Boolean.toString")? {
        Value::Int(v) => Ok(Some(str_value(ctx, if v != 0 { "true" } else { "false" })?)),
        other => Err(icce(format!("Boolean.toString: value is {other:?}"))),
    }
}
fn boolean_boolean_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "Boolean.booleanValue")? {
        Value::Int(v) => Ok(Some(Value::Int(i32::from(v != 0)))),
        other => Err(icce(format!("Boolean.booleanValue: value is {other:?}"))),
    }
}
fn boolean_compare_to(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let this = match recv_field(ctx, args, "compareTo")? {
        Value::Int(v) => v != 0,
        other => return Err(icce(format!("compareTo: value is {other:?}"))),
    };
    let that = match arg_field(ctx, args, 1, "compareTo")? {
        Value::Int(v) => v != 0,
        other => return Err(icce(format!("compareTo: argument is {other:?}"))),
    };
    let r = if this == that {
        0
    } else if this {
        1
    } else {
        -1
    };
    Ok(Some(Value::Int(r)))
}
fn boolean_equals(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let this = match recv_field(ctx, args, "equals")? {
        Value::Int(v) => v != 0,
        other => return Err(icce(format!("equals: value is {other:?}"))),
    };
    let ok = match boxed_slot(ctx, args.get(1), BOOLEAN)? {
        Some(Value::Int(v)) => (v != 0) == this,
        _ => false,
    };
    Ok(Some(Value::Int(i32::from(ok))))
}
fn boolean_hash_code(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match recv_field(ctx, args, "hashCode")? {
        Value::Int(v) => Ok(Some(Value::Int(if v != 0 { 1231 } else { 1237 }))),
        other => Err(icce(format!("hashCode: value is {other:?}"))),
    }
}

fn register_boolean(reg: &mut NativeRegistry) {
    reg.register(BOOLEAN, "<init>", "(Z)V", boolean_init);
    reg.register(BOOLEAN, "<init>", "(Ljava/lang/String;)V", |a, c| init_parsed(a, c, boolean_parse));
    reg.register(BOOLEAN, "valueOf", "(Z)Ljava/lang/Boolean;", boolean_value_of);
    reg.register(
        BOOLEAN,
        "parseBoolean",
        "(Ljava/lang/String;)Z",
        boolean_parse,
    );
    reg.register(
        BOOLEAN,
        "toString",
        "(Z)Ljava/lang/String;",
        boolean_to_string_static,
    );
    reg.register(
        BOOLEAN,
        "toString",
        "()Ljava/lang/String;",
        boolean_to_string_inst,
    );
    reg.register(
        BOOLEAN,
        "booleanValue",
        "()Z",
        boolean_boolean_value,
    );
    reg.register(
        BOOLEAN,
        "compareTo",
        "(Ljava/lang/Boolean;)I",
        boolean_compare_to,
    );
    reg.register(BOOLEAN, "equals", "(Ljava/lang/Object;)Z", boolean_equals);
    reg.register(BOOLEAN, "hashCode", "()I", boolean_hash_code);
}

pub fn class_bytes() -> Vec<(&'static str, Vec<u8>)> {
    vec![
        (INTEGER, integer_class_bytes()),
        (LONG, long_class_bytes()),
        (SHORT, short_class_bytes()),
        (BYTE, byte_class_bytes()),
        (DOUBLE, double_class_bytes()),
        (FLOAT, float_class_bytes_real()),
        (BOOLEAN, boolean_class_bytes()),
    ]
}

pub fn register(reg: &mut NativeRegistry) {
    register_integer(reg);
    register_long(reg);
    register_small(reg, SHORT, "parseShort", "S");
    register_small(reg, BYTE, "parseByte", "B");
    register_double(reg);
    register_float(reg);
    register_boolean(reg);
}
