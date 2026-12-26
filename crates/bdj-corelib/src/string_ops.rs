//! `String`'s trimming, folding, region and `char[]` members.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::case::{equals_ignore_case_utf16, simple_lower, simple_upper};
use crate::io::arg_int;
use crate::string::{
    char_array_units, new_str, sioobe_ctor_range, sioobe_range, units_of, Outcome, StringMethod,
};

const FOLD: &str = "(Ljava/util/Locale;)Ljava/lang/String;";

/// The members, declared and registered by `string.rs`.
pub const METHODS: &[StringMethod] = &[
    ("trim", "()Ljava/lang/String;", false, trim),
    ("equalsIgnoreCase", "(Ljava/lang/String;)Z", false, equals_ignore_case),
    ("compareToIgnoreCase", "(Ljava/lang/String;)I", false, compare_to_ignore_case),
    ("regionMatches", "(ILjava/lang/String;II)Z", false, |a, c| region_matches(a, c, 1, false)),
    ("regionMatches", "(ZILjava/lang/String;II)Z", false, |a, c| {
        let ignore_case = arg_int(a, 1, "String.regionMatches")? != 0;
        region_matches(a, c, 2, ignore_case)
    }),
    ("contentEquals", "(Ljava/lang/StringBuffer;)Z", false, content_equals),
    ("contentEquals", "(Ljava/lang/CharSequence;)Z", false, content_equals),
    ("contains", "(Ljava/lang/CharSequence;)Z", false, contains),
    ("replace", "(CC)Ljava/lang/String;", false, replace_char),
    ("replace", "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;", false, replace_all),
    ("subSequence", "(II)Ljava/lang/CharSequence;", false, sub_sequence),
    ("toCharArray", "()[C", false, to_char_array),
    ("getChars", "(II[CI)V", false, get_chars),
    ("toUpperCase", FOLD, false, |a, c| fold(a, c, simple_upper)),
    ("toLowerCase", FOLD, false, |a, c| fold(a, c, simple_lower)),
    ("valueOf", "([CII)Ljava/lang/String;", true, value_of_range),
    ("copyValueOf", "([CII)Ljava/lang/String;", true, value_of_range),
    ("copyValueOf", "([C)Ljava/lang/String;", true, |a, c| {
        let units = char_array_units(c, a, 0, "String.copyValueOf")?;
        new_str(c, &units).map(Some)
    }),
];

fn flag(yes: bool) -> Outcome {
    Ok(Some(Value::Int(i32::from(yes))))
}

fn is_null(args: &[Value], i: usize) -> bool {
    matches!(args.get(i), Some(Value::Ref(JRef::NULL)))
}

fn receiver(args: &[Value]) -> Outcome {
    Ok(args.first().cloned())
}

fn trim(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let units = units_of(ctx, args, 0, "String.trim")?;
    let Some(start) = units.iter().position(|&u| u > 0x20) else {
        return if units.is_empty() { receiver(args) } else { new_str(ctx, &[]).map(Some) };
    };
    let end = units.iter().rposition(|&u| u > 0x20).map_or(units.len(), |i| i + 1);
    if start == 0 && end == units.len() {
        return receiver(args);
    }
    new_str(ctx, &units[start..end]).map(Some)
}

fn fold_unit(unit: u16) -> u16 {
    simple_lower(simple_upper(unit))
}

fn equals_ignore_case(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    if is_null(args, 1) {
        return flag(false);
    }
    let a = units_of(ctx, args, 0, "String.equalsIgnoreCase")?;
    let b = units_of(ctx, args, 1, "String.equalsIgnoreCase")?;
    flag(equals_ignore_case_utf16(&a, &b))
}

fn compare_to_ignore_case(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    other_not_null(args, 1)?;
    let a = units_of(ctx, args, 0, "String.compareToIgnoreCase")?;
    let b = units_of(ctx, args, 1, "String.compareToIgnoreCase")?;
    let order = a
        .iter()
        .zip(&b)
        .map(|(&x, &y)| i32::from(fold_unit(x)) - i32::from(fold_unit(y)))
        .find(|&d| d != 0)
        .unwrap_or(a.len() as i32 - b.len() as i32);
    Ok(Some(Value::Int(order)))
}

fn other_not_null(args: &[Value], i: usize) -> Result<(), JavaFault> {
    if is_null(args, i) {
        return Err(JavaFault::NullPointerException);
    }
    Ok(())
}

/// The region arguments (offset, other, other offset, length) start at `at`.
fn region_matches(args: &[Value], ctx: &mut NativeCtx<'_>, at: usize, ignore_case: bool) -> Outcome {
    const WHAT: &str = "String.regionMatches";
    other_not_null(args, at + 1)?;
    let a = units_of(ctx, args, 0, WHAT)?;
    let b = units_of(ctx, args, at + 1, WHAT)?;
    let a_from = i64::from(arg_int(args, at, WHAT)?);
    let b_from = i64::from(arg_int(args, at + 2, WHAT)?);
    let len = i64::from(arg_int(args, at + 3, WHAT)?);
    if a_from < 0 || b_from < 0 || a_from > a.len() as i64 - len || b_from > b.len() as i64 - len {
        return flag(false);
    }
    if len <= 0 {
        return flag(true);
    }
    let a = &a[a_from as usize..(a_from + len) as usize];
    let b = &b[b_from as usize..(b_from + len) as usize];
    flag(if ignore_case { equals_ignore_case_utf16(a, b) } else { a == b })
}

/// Any `CharSequence`'s content, through its own `toString`.
fn sequence_units(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    i: usize,
    what: &str,
) -> Result<Vec<u16>, JavaFault> {
    other_not_null(args, i)?;
    match args.get(i) {
        Some(Value::Ref(obj)) if !ctx.machine().is_str_obj(*obj) => {
            let text = ctx.call_method(*obj, "toString", "()Ljava/lang/String;", &[])?;
            units_of(ctx, &[text], 0, what)
        }
        _ => units_of(ctx, args, i, what),
    }
}

fn content_equals(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let a = units_of(ctx, args, 0, "String.contentEquals")?;
    let b = sequence_units(args, ctx, 1, "String.contentEquals")?;
    flag(a == b)
}

fn find(haystack: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return (from <= haystack.len()).then_some(from);
    }
    haystack.get(from..)?.windows(needle.len()).position(|w| w == needle).map(|i| i + from)
}

fn contains(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let a = units_of(ctx, args, 0, "String.contains")?;
    let b = sequence_units(args, ctx, 1, "String.contains")?;
    flag(find(&a, &b, 0).is_some())
}

fn replace_char(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let mut units = units_of(ctx, args, 0, "String.replace")?;
    let old = arg_int(args, 1, "String.replace")? as u16;
    let new = arg_int(args, 2, "String.replace")? as u16;
    if old == new || !units.contains(&old) {
        return receiver(args);
    }
    for unit in units.iter_mut().filter(|u| **u == old) {
        *unit = new;
    }
    new_str(ctx, &units).map(Some)
}

fn replace_all(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let units = units_of(ctx, args, 0, "String.replace")?;
    let old = sequence_units(args, ctx, 1, "String.replace")?;
    let new = sequence_units(args, ctx, 2, "String.replace")?;
    let mut out = Vec::with_capacity(units.len());
    let mut from = 0;
    while let Some(at) = find(&units, &old, from) {
        out.extend_from_slice(&units[from..at]);
        out.extend_from_slice(&new);
        from = at + old.len();
        if old.is_empty() {
            let Some(&unit) = units.get(at) else { break };
            out.push(unit);
            from = at + 1;
        }
    }
    out.extend_from_slice(units.get(from..).unwrap_or(&[]));
    new_str(ctx, &out).map(Some)
}

fn sub_sequence(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let units = units_of(ctx, args, 0, "String.subSequence")?;
    let begin = arg_int(args, 1, "String.subSequence")?;
    let end = arg_int(args, 2, "String.subSequence")?;
    let length = units.len() as i32;
    if begin < 0 || begin > end || end > length {
        return Err(sioobe_range(begin, end, length));
    }
    new_str(ctx, &units[begin as usize..end as usize]).map(Some)
}

fn to_char_array(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let words: Vec<i64> =
        units_of(ctx, args, 0, "String.toCharArray")?.into_iter().map(i64::from).collect();
    let machine = ctx.machine();
    let class_id = machine.class_id("[C");
    let array =
        bdj_vm::mem::objmodel::alloc_prim_array(machine.memory_mut(), class_id, words.len() as i32)
            .map_err(bdj_vm::objects::heap_fault)?;
    machine.set_prim_words(array, 0, &words)?;
    Ok(Some(Value::Ref(array)))
}

fn get_chars(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let units = units_of(ctx, args, 0, "String.getChars")?;
    copy_chars(args, ctx, &units)
}

/// `getChars(begin, end, dst, dstBegin)` for any source of units.
pub fn copy_chars(args: &[Value], ctx: &mut NativeCtx<'_>, units: &[u16]) -> Outcome {
    const WHAT: &str = "getChars";
    let begin = arg_int(args, 1, WHAT)?;
    let end = arg_int(args, 2, WHAT)?;
    let at = arg_int(args, 4, WHAT)?;
    let length = units.len() as i32;
    if begin < 0 || begin > end || end > length {
        return Err(sioobe_range(begin, end, length));
    }
    let room = char_array_units(ctx, args, 3, WHAT)?.len() as i32;
    if at < 0 || at > room - (end - begin) {
        return Err(JavaFault::ArrayIndexOutOfBounds { index: at.saturating_add(end - begin), length: room });
    }
    let words: Vec<i64> =
        units[begin as usize..end as usize].iter().map(|&u| i64::from(u)).collect();
    if let Some(Value::Ref(dst)) = args.get(3) {
        ctx.machine().set_prim_words(*dst, at, &words)?;
    }
    Ok(None)
}

fn fold(args: &[Value], ctx: &mut NativeCtx<'_>, map: fn(u16) -> u16) -> Outcome {
    other_not_null(args, 1)?;
    let units: Vec<u16> =
        units_of(ctx, args, 0, "String case mapping")?.into_iter().map(map).collect();
    new_str(ctx, &units).map(Some)
}

fn value_of_range(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let units = char_array_units(ctx, args, 0, "String.valueOf")?;
    let offset = arg_int(args, 1, "String.valueOf")?;
    let count = arg_int(args, 2, "String.valueOf")?;
    let length = units.len() as i32;
    if offset < 0 || count < 0 || offset > length - count {
        return Err(sioobe_ctor_range(offset, count, length));
    }
    new_str(ctx, &units[offset as usize..(offset + count) as usize]).map(Some)
}
