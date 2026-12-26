//! `java/lang/String`: the class file and its natives. The content is UTF-16 code units, which only
//! a constructor writes.


use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::collections::COMPARABLE;
use crate::emitter::{
    ClassBuilder,
    ACCESS_FINAL,
    ACCESS_NATIVE,
    ACCESS_PUBLIC,
    ACCESS_STATIC,
};
use crate::floatfmt::{double_to_string, float_to_string};

pub type Outcome = Result<Option<Value>, JavaFault>;

/// A member's name, descriptor, whether it is static, and its body.
pub type StringMethod =
    (&'static str, &'static str, bool, fn(&[Value], &mut NativeCtx<'_>) -> Outcome);

fn more_methods() -> impl Iterator<Item = &'static StringMethod> {
    crate::string_ops::METHODS.iter().chain(crate::string_bytes::METHODS)
}

pub const CLASS: &str = "java/lang/String";

/// Every method is native.
pub fn class_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for &(name, desc, statics) in METHODS {
        let access =
            ACCESS_PUBLIC | ACCESS_NATIVE | if statics { ACCESS_STATIC } else { 0 };
        b.method(access, name, desc);
    }
    for &(name, desc, statics, _) in more_methods() {
        let access = ACCESS_PUBLIC | ACCESS_NATIVE | if statics { ACCESS_STATIC } else { 0 };
        b.method(access, name, desc);
    }
    b.field(
        ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL,
        "CASE_INSENSITIVE_ORDER",
        "Ljava/util/Comparator;",
    );
    crate::delegates::declare(&mut b, CLASS);
    b.build_with_interfaces(
        CLASS,
        Some("java/lang/Object"),
        ACCESS_PUBLIC | ACCESS_FINAL,
        &[COMPARABLE, "java/lang/CharSequence", "java/io/Serializable"],
    )
}

/// `(name, descriptor, is_static)`.
const METHODS: &[(&str, &str, bool)] = &[
    ("<init>", "()V", false),
    ("<init>", "(Ljava/lang/String;)V", false),
    ("<init>", "([C)V", false),
    ("<init>", "([CII)V", false),
    ("length", "()I", false),
    ("isEmpty", "()Z", false),
    ("charAt", "(I)C", false),
    ("concat", "(Ljava/lang/String;)Ljava/lang/String;", false),
    ("substring", "(I)Ljava/lang/String;", false),
    ("substring", "(II)Ljava/lang/String;", false),
    ("equals", "(Ljava/lang/Object;)Z", false),
    ("hashCode", "()I", false),
    ("indexOf", "(I)I", false),
    ("indexOf", "(II)I", false),
    ("indexOf", "(Ljava/lang/String;)I", false),
    ("indexOf", "(Ljava/lang/String;I)I", false),
    ("lastIndexOf", "(I)I", false),
    ("lastIndexOf", "(II)I", false),
    ("lastIndexOf", "(Ljava/lang/String;)I", false),
    ("lastIndexOf", "(Ljava/lang/String;I)I", false),
    ("startsWith", "(Ljava/lang/String;)Z", false),
    ("startsWith", "(Ljava/lang/String;I)Z", false),
    ("endsWith", "(Ljava/lang/String;)Z", false),
    ("compareTo", "(Ljava/lang/String;)I", false),
    // The bridge javac emits for `Comparable`; its body is in `bridges.rs`.
    ("compareTo", "(Ljava/lang/Object;)I", false),
    ("toUpperCase", "()Ljava/lang/String;", false),
    ("toLowerCase", "()Ljava/lang/String;", false),
    ("toString", "()Ljava/lang/String;", false),
    ("intern", "()Ljava/lang/String;", false),
    ("valueOf", "(I)Ljava/lang/String;", true),
    ("valueOf", "(J)Ljava/lang/String;", true),
    ("valueOf", "(Z)Ljava/lang/String;", true),
    ("valueOf", "(C)Ljava/lang/String;", true),
    ("valueOf", "(F)Ljava/lang/String;", true),
    ("valueOf", "(D)Ljava/lang/String;", true),
    ("valueOf", "([C)Ljava/lang/String;", true),
    ("valueOf", "(Ljava/lang/Object;)Ljava/lang/String;", true),
];

pub fn register(reg: &mut NativeRegistry) {
    for &(name, desc, _, body) in more_methods() {
        reg.register(CLASS, name, desc, body);
    }
    reg.register(CLASS, "<init>", "()V", init_empty);
    reg.register(CLASS, "<init>", "(Ljava/lang/String;)V", init_string);
    reg.register(CLASS, "<init>", "([C)V", init_chars);
    reg.register(CLASS, "<init>", "([CII)V", init_chars_range);
    reg.register(CLASS, "length", "()I", length);
    reg.register(CLASS, "isEmpty", "()Z", is_empty);
    reg.register(CLASS, "charAt", "(I)C", char_at);
    reg.register(CLASS, "concat", "(Ljava/lang/String;)Ljava/lang/String;", concat);
    reg.register(CLASS, "substring", "(I)Ljava/lang/String;", substring1);
    reg.register(CLASS, "substring", "(II)Ljava/lang/String;", substring2);
    reg.register(CLASS, "equals", "(Ljava/lang/Object;)Z", equals);
    reg.register(CLASS, "hashCode", "()I", hash_code);
    reg.register(CLASS, "indexOf", "(I)I", index_of_char);
    reg.register(CLASS, "indexOf", "(II)I", index_of_char_from);
    reg.register(CLASS, "indexOf", "(Ljava/lang/String;)I", index_of_str);
    reg.register(CLASS, "indexOf", "(Ljava/lang/String;I)I", index_of_str_from);
    reg.register(CLASS, "lastIndexOf", "(I)I", last_index_of_char);
    reg.register(CLASS, "lastIndexOf", "(II)I", last_index_of_char_from);
    reg.register(CLASS, "lastIndexOf", "(Ljava/lang/String;)I", last_index_of_str);
    reg.register(CLASS, "lastIndexOf", "(Ljava/lang/String;I)I", last_index_of_str_from);
    reg.register(CLASS, "startsWith", "(Ljava/lang/String;)Z", starts_with);
    reg.register(CLASS, "startsWith", "(Ljava/lang/String;I)Z", starts_with_offset);
    reg.register(CLASS, "endsWith", "(Ljava/lang/String;)Z", ends_with);
    reg.register(CLASS, "compareTo", "(Ljava/lang/String;)I", compare_to);
    reg.register(CLASS, "toUpperCase", "()Ljava/lang/String;", to_upper_case);
    reg.register(CLASS, "toLowerCase", "()Ljava/lang/String;", to_lower_case);
    reg.register(CLASS, "toString", "()Ljava/lang/String;", to_string);
    reg.register(CLASS, "intern", "()Ljava/lang/String;", intern);
    reg.register(CLASS, "valueOf", "(I)Ljava/lang/String;", value_of_int);
    reg.register(CLASS, "valueOf", "(J)Ljava/lang/String;", value_of_long);
    reg.register(CLASS, "valueOf", "(Z)Ljava/lang/String;", value_of_bool);
    reg.register(CLASS, "valueOf", "(C)Ljava/lang/String;", value_of_char);
    reg.register(CLASS, "valueOf", "(F)Ljava/lang/String;", value_of_float);
    reg.register(CLASS, "valueOf", "(D)Ljava/lang/String;", value_of_double);
    reg.register(CLASS, "valueOf", "([C)Ljava/lang/String;", value_of_chars);
    reg.register(CLASS, "valueOf", "(Ljava/lang/Object;)Ljava/lang/String;", value_of_object);
}

fn str_arg(ctx: &mut NativeCtx<'_>, args: &[Value], i: usize, what: &str) -> Result<JRef, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(obj)) if crate::collections::is_str(ctx, *obj) => {
            Ok(*obj)
        }
        Some(other) => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: expected a java/lang/String, got {other:?}"),
        }),
        None => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: missing argument"),
        }),
    }
}

pub(crate) fn units_of(ctx: &mut NativeCtx<'_>, args: &[Value], i: usize, what: &str) -> Result<Vec<u16>, JavaFault> {
    let obj = str_arg(ctx, args, i, what)?;
    Ok(ctx.machine().str_units_of(obj).unwrap_or_default())
}

/// A new string, not interned. Unpaired surrogates survive.
pub(crate) fn new_str(ctx: &mut NativeCtx<'_>, units: &[u16]) -> Result<Value, JavaFault> {
    let class_id = ctx.machine().class_id(bdj_vm::objects::STR_CLASS_NAME);
    let r = bdj_vm::mem::objmodel::alloc_string(ctx.machine().memory_mut(), class_id, units)
        .map_err(bdj_vm::objects::heap_fault)?;
    Ok(Value::Ref(r))
}

fn sioobe(index: i32, length: i32) -> JavaFault {
    JavaFault::StringIndexOutOfBounds { index, length }
}

/// The JDK's message for every bad `substring` range.
pub(crate) fn sioobe_range(begin: i32, end: i32, length: i32) -> JavaFault {
    JavaFault::StringIndexOutOfBoundsRange { begin, end, length }
}

/// The JDK prints this range unevaluated, as in `Range [1, 1 + 5)`.
pub(crate) fn sioobe_ctor_range(offset: i32, count: i32, length: i32) -> JavaFault {
    JavaFault::StringIndexOutOfBoundsCtorRange { offset, count, length }
}

fn int_arg(args: &[Value], i: usize, what: &str) -> Result<i32, JavaFault> {
    match args.get(i) {
        Some(Value::Int(v)) => Ok(*v),
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: expected an int argument"),
        }),
    }
}

fn init_empty(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let obj = str_arg(ctx, args, 0, "String.<init>")?;
    ctx.machine().set_str_units(obj, &[])?;
    Ok(None)
}

fn init_string(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    str_arg(ctx, args, 0, "String.<init>")?;
    match args.get(1) {
        Some(Value::Ref(JRef::NULL)) => Err(JavaFault::NullPointerException),
        _ => {
            let units = units_of(ctx, args, 1, "String.<init>")?;
            set_units(ctx, args, 0, units)?;
            Ok(None)
        }
    }
}

fn init_chars(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    str_arg(ctx, args, 0, "String.<init>")?;
    let units = char_array_units(ctx, args, 1, "String.<init>([C)")?;
    set_units(ctx, args, 0, units)?;
    Ok(None)
}

fn init_chars_range(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    str_arg(ctx, args, 0, "String.<init>")?;
    let units = char_array_units(ctx, args, 1, "String.<init>([CII)")?;
    // The third argument is a count, not an end index.
    let offset = int_arg(args, 2, "String.<init>([CII)")?;
    let count = int_arg(args, 3, "String.<init>([CII)")?;
    let len = units.len() as i32;
    // `offset + count` could overflow; `len - count` cannot.
    if offset < 0 || count < 0 || offset > len - count {
        return Err(sioobe_ctor_range(offset, count, len));
    }
    set_units(
        ctx,
        args,
        0,
        units[offset as usize..offset as usize + count as usize].to_vec(),
    )?;
    Ok(None)
}

fn set_units(ctx: &mut NativeCtx<'_>, args: &[Value], recv: usize, units: Vec<u16>) -> Result<(), JavaFault> {
    let obj = str_arg(ctx, args, recv, "String.<init>")?;
    ctx.machine().set_str_units(obj, &units)?;
    Ok(())
}

/// Null throws `NullPointerException`, anything but a `char[]` `ClassCastException`.
pub(crate) fn char_array_units(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    i: usize,
    what: &str,
) -> Result<Vec<u16>, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(JRef::NULL)) => Err(JavaFault::NullPointerException),
        Some(Value::Ref(obj)) if ctx.machine().is_prim_arr_obj(*obj) => {
            let is_char = ctx
                .machine()
                .runtime_type_name(*obj)
                .map(|n| n.ends_with('C'))
                .unwrap_or(false);
            if is_char {
                let len = ctx.machine().arr_len_of(*obj)? as i32;
                let words = ctx.machine().prim_words(*obj, 0, len)?;
                Ok(words.into_iter().map(|w| w as u16).collect())
            } else {
                Err(JavaFault::ClassCastException {
                    from: Some(kind_label(ctx, *obj).to_string()),
                    to: "[C".to_string(),
                })
            }
        }
        Some(Value::Ref(obj)) => Err(JavaFault::ClassCastException {
            from: Some(kind_label(ctx, *obj).to_string()),
            to: "[C".to_string(),
        }),
        Some(_) => Err(JavaFault::ClassCastException {
            from: None,
            to: "[C".to_string(),
        }),
        None => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: missing argument"),
        }),
    }
}

fn kind_label(ctx: &mut NativeCtx<'_>, obj: JRef) -> &'static str {
    let m = ctx.machine();
    if m.is_prim_arr_obj(obj) {
        "primitive array"
    } else if m.is_ref_arr_obj(obj) {
        "object array"
    } else if m.is_str_obj(obj) {
        "java/lang/String"
    } else if m.is_class_obj(obj) {
        "java/lang/Class"
    } else {
        "instance"
    }
}

fn length(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.length")?;
    Ok(Some(Value::Int(u.len() as i32)))
}

fn is_empty(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.isEmpty")?;
    Ok(Some(Value::Int(i32::from(u.is_empty()))))
}

fn char_at(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.charAt")?;
    let i = int_arg(args, 1, "String.charAt")?;
    let len = u.len() as i32;
    if i < 0 || i >= len {
        return Err(sioobe(i, len));
    }
    Ok(Some(Value::Int(u[i as usize] as i32)))
}

fn concat(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let mut a = units_of(ctx, args, 0, "String.concat")?;
    match args.get(1) {
        Some(Value::Ref(JRef::NULL)) => Err(JavaFault::NullPointerException),
        _ => {
            let b = units_of(ctx, args, 1, "String.concat")?;
            a.extend(b);
            new_str(ctx, &a)
        }
    }
    .map(Some)
}

fn substring1(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.substring")?;
    let begin = int_arg(args, 1, "String.substring")?;
    let len = u.len() as i32;
    if begin < 0 || begin > len {
        return Err(sioobe_range(begin, len, len));
    }
    new_str(ctx, &u[begin as usize..]).map(Some)
}

fn substring2(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.substring")?;
    let begin = int_arg(args, 1, "String.substring")?;
    let end = int_arg(args, 2, "String.substring")?;
    let len = u.len() as i32;
    if begin < 0 || end > len || begin > end {
        return Err(sioobe_range(begin, end, len));
    }
    new_str(ctx, &u[begin as usize..end as usize]).map(Some)
}

fn equals(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.equals")?;
    match args.get(1) {
        Some(Value::Ref(obj)) if crate::collections::is_str(ctx, *obj) => {}
        _ => return Ok(Some(Value::Int(0))),
    }
    let other = units_of(ctx, args, 1, "String.equals")?;
    Ok(Some(Value::Int(i32::from(u == other))))
}

fn hash_code(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.hashCode")?;
    let mut h: i32 = 0;
    for unit in &u {
        h = h.wrapping_mul(31).wrapping_add(*unit as i32);
    }
    Ok(Some(Value::Int(h)))
}

fn index_of_char_impl(u: &[u16], ch: u16, from: i32) -> i32 {
    let start = from.max(0).min(u.len() as i32) as usize;
    u[start..]
        .iter()
        .position(|&c| c == ch)
        .map(|i| (start + i) as i32)
        .unwrap_or(-1)
}

pub(crate) fn index_of_str_impl(u: &[u16], needle: &[u16], from: i32) -> i32 {
    let start = from.max(0).min(u.len() as i32) as usize;
    if needle.is_empty() {
        return start as i32;
    }
    if u.len() < needle.len() {
        // The scan below would slice past the end.
        return -1;
    }
    (start..=u.len() - needle.len())
        .find(|&i| u[i..i + needle.len()] == *needle)
        .map(|i| i as i32)
        .unwrap_or(-1)
}

fn last_index_of_char_impl(u: &[u16], ch: u16, from: i32) -> i32 {
    if from < 0 || u.is_empty() {
        return -1;
    }
    let start = from.min(u.len() as i32 - 1) as usize;
    u[..=start]
        .iter()
        .rposition(|&c| c == ch)
        .map(|i| i as i32)
        .unwrap_or(-1)
}

pub(crate) fn last_index_of_str_impl(u: &[u16], needle: &[u16], from: i32) -> i32 {
    if from < 0 {
        return -1;
    }
    let start = from.min(u.len() as i32) as usize;
    if needle.is_empty() {
        return start as i32;
    }
    if u.len() < needle.len() {
        // The scan below would slice past the end.
        return -1;
    }
    // The match must start at or before `from`; it may end after it.
    let last = start.min(u.len() - needle.len());
    (0..=last)
        .rev()
        .find(|&i| u[i..i + needle.len()] == *needle)
        .map(|i| i as i32)
        .unwrap_or(-1)
}

fn index_of_char(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.indexOf")?;
    let ch = int_arg(args, 1, "String.indexOf")? as u16;
    Ok(Some(Value::Int(index_of_char_impl(&u, ch, 0))))
}

fn index_of_char_from(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.indexOf")?;
    let ch = int_arg(args, 1, "String.indexOf")? as u16;
    let from = int_arg(args, 2, "String.indexOf")?;
    Ok(Some(Value::Int(index_of_char_impl(&u, ch, from))))
}

fn index_of_str(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.indexOf")?;
    let needle = units_of(ctx, args, 1, "String.indexOf")?;
    Ok(Some(Value::Int(index_of_str_impl(&u, &needle, 0))))
}

fn index_of_str_from(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.indexOf")?;
    let needle = units_of(ctx, args, 1, "String.indexOf")?;
    let from = int_arg(args, 2, "String.indexOf")?;
    Ok(Some(Value::Int(index_of_str_impl(&u, &needle, from))))
}

fn last_index_of_char(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.lastIndexOf")?;
    let ch = int_arg(args, 1, "String.lastIndexOf")? as u16;
    Ok(Some(Value::Int(last_index_of_char_impl(&u, ch, u.len() as i32))))
}

fn last_index_of_char_from(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.lastIndexOf")?;
    let ch = int_arg(args, 1, "String.lastIndexOf")? as u16;
    let from = int_arg(args, 2, "String.lastIndexOf")?;
    Ok(Some(Value::Int(last_index_of_char_impl(&u, ch, from))))
}

fn last_index_of_str(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.lastIndexOf")?;
    let needle = units_of(ctx, args, 1, "String.lastIndexOf")?;
    Ok(Some(Value::Int(last_index_of_str_impl(&u, &needle, u.len() as i32))))
}

fn last_index_of_str_from(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.lastIndexOf")?;
    let needle = units_of(ctx, args, 1, "String.lastIndexOf")?;
    let from = int_arg(args, 2, "String.lastIndexOf")?;
    Ok(Some(Value::Int(last_index_of_str_impl(&u, &needle, from))))
}

fn starts_with(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.startsWith")?;
    let prefix = units_of(ctx, args, 1, "String.startsWith")?;
    Ok(Some(Value::Int(i32::from(u.starts_with(&prefix)))))
}

fn starts_with_offset(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.startsWith")?;
    let prefix = units_of(ctx, args, 1, "String.startsWith")?;
    let offset = int_arg(args, 2, "String.startsWith")?;
    let len = u.len() as i32;
    if offset < 0 || offset > len {
        return Ok(Some(Value::Int(0)));
    }
    let off = offset as usize;
    Ok(Some(Value::Int(i32::from(
        u[off..].starts_with(&prefix) && prefix.len() <= u.len() - off,
    ))))
}

fn ends_with(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.endsWith")?;
    let suffix = units_of(ctx, args, 1, "String.endsWith")?;
    Ok(Some(Value::Int(i32::from(
        suffix.len() <= u.len() && u[u.len() - suffix.len()..] == *suffix,
    ))))
}

fn compare_to(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let a = units_of(ctx, args, 0, "String.compareTo")?;
    let b = units_of(ctx, args, 1, "String.compareTo")?;
    for (x, y) in a.iter().zip(b.iter()) {
        if x != y {
            return Ok(Some(Value::Int(*x as i32 - *y as i32)));
        }
    }
    Ok(Some(Value::Int(a.len() as i32 - b.len() as i32)))
}

fn to_upper_case(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.toUpperCase")?;
    let u2 = crate::case::upper_case(&u);
    new_str(ctx, &u2).map(Some)
}

fn to_lower_case(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = units_of(ctx, args, 0, "String.toLowerCase")?;
    let u2 = crate::case::lower_case(&u);
    new_str(ctx, &u2).map(Some)
}

fn to_string(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Ref(str_arg(ctx, args, 0, "String.toString")?)))
}

fn intern(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = str_arg(ctx, args, 0, "String.intern")?;
    // Keyed on the raw units, so that unpaired surrogates stay distinct.
    let units = crate::collections::str_units(ctx, recv);
    // On a miss the receiver itself becomes the entry, so a later `ldc` of the same text finds it
    // (JVMS 5.1).
    Ok(Some(Value::Ref(ctx.intern_obj(&units, recv)?)))
}

fn value_of_int(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let i = int_arg(args, 0, "String.valueOf")?;
    new_str(ctx, &bdj_vm::objects::utf16_units(&i.to_string())).map(Some)
}

fn value_of_long(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.first() {
        Some(Value::Long(l)) => new_str(ctx, &bdj_vm::objects::utf16_units(&l.to_string())).map(Some),
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: "String.valueOf: expected a long argument".into(),
        }),
    }
}

fn value_of_bool(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let b = int_arg(args, 0, "String.valueOf")?;
    new_str(ctx, &bdj_vm::objects::utf16_units(if b != 0 { "true" } else { "false" })).map(Some)
}

fn value_of_char(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let c = int_arg(args, 0, "String.valueOf")? as u16;
    let mut s = [0u16; 1];
    s[0] = c;
    new_str(ctx, &s).map(Some)
}

fn value_of_float(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.first() {
        Some(Value::Float(f)) => new_str(ctx, &bdj_vm::objects::utf16_units(&float_to_string(*f))).map(Some),
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: "String.valueOf: expected a float argument".into(),
        }),
    }
}

fn value_of_double(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.first() {
        Some(Value::Double(d)) => new_str(ctx, &bdj_vm::objects::utf16_units(&double_to_string(*d))).map(Some),
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: "String.valueOf: expected a double argument".into(),
        }),
    }
}

fn value_of_chars(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let u = char_array_units(ctx, args, 0, "String.valueOf([C)")?;
    new_str(ctx, &u).map(Some)
}

fn value_of_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.first() {
        None | Some(Value::Ref(JRef::NULL)) => {
            Ok(Some(Value::Ref(ctx.intern_string("null")?)))
        }
        Some(Value::Ref(obj)) => {
            ctx.call_method(*obj, "toString", "()Ljava/lang/String;", &[])
                .map(Some)
        }
        Some(other) => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("String.valueOf(Object): expected a reference, got {other:?}"),
        }),
    }
}
