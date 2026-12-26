//! The `StringBuilder` and `StringBuffer` members that edit or search the content, and the appends
//! that `stringbuilder.rs` lacks.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::emitter::{ClassBuilder, ACCESS_NATIVE, ACCESS_PUBLIC};
use crate::floatfmt::{double_to_string, float_to_string};
use crate::io::arg_int;
use crate::string::{char_array_units, sioobe_range, Outcome};
use crate::string_ops::copy_chars;
use crate::stringbuilder::{init_empty, recv_class, resolve, state, write_back};

type Units = Result<Vec<u16>, JavaFault>;

#[derive(Clone, Copy)]
enum Text {
    Boolean,
    Char,
    Number,
    Chars,
    Object,
}

/// Each `insert` value type; every one is preceded by the `int` offset.
const INSERTS: &[(&str, Text)] = &[
    ("Z", Text::Boolean),
    ("C", Text::Char),
    ("I", Text::Number),
    ("J", Text::Number),
    ("F", Text::Number),
    ("D", Text::Number),
    ("[C", Text::Chars),
    ("Ljava/lang/String;", Text::Object),
    ("Ljava/lang/Object;", Text::Object),
    ("Ljava/lang/CharSequence;", Text::Object),
];

/// A name, its descriptor or parameters, and the body.
type Member = (&'static str, &'static str, fn(&[Value], &mut NativeCtx<'_>) -> Outcome);

const QUERIES: &[Member] = &[
    ("<init>", "(Ljava/lang/CharSequence;)V", |a, c| {
        if matches!(a.get(1), Some(Value::Ref(JRef::NULL))) {
            return Err(JavaFault::NullPointerException);
        }
        init_empty(&a[..1], c)?;
        append(a, c, Text::Object).map(|_| None)
    }),
    ("charAt", "(I)C", char_at),
    ("setCharAt", "(IC)V", set_char_at),
    ("setLength", "(I)V", set_length),
    ("capacity", "()I", capacity),
    ("ensureCapacity", "(I)V", ensure_capacity),
    ("trimToSize", "()V", |_, _| Ok(None)),
    ("substring", "(I)Ljava/lang/String;", substring),
    ("substring", "(II)Ljava/lang/String;", substring),
    ("subSequence", "(II)Ljava/lang/CharSequence;", substring),
    ("getChars", "(II[CI)V", |a, c| {
        let units = units(a, c)?;
        copy_chars(a, c, &units)
    }),
    ("indexOf", "(Ljava/lang/String;)I", |a, c| search(a, c, false)),
    ("indexOf", "(Ljava/lang/String;I)I", |a, c| search(a, c, false)),
    ("lastIndexOf", "(Ljava/lang/String;)I", |a, c| search(a, c, true)),
    ("lastIndexOf", "(Ljava/lang/String;I)I", |a, c| search(a, c, true)),
];

/// Members returning the receiver, by name and parameters.
const EDITS: &[Member] = &[
    ("append", "[C", |a, c| append(a, c, Text::Chars)),
    ("append", "[CII", append_char_range),
    ("append", "Ljava/lang/StringBuffer;", |a, c| append(a, c, Text::Object)),
    ("append", "Ljava/lang/CharSequence;", |a, c| append(a, c, Text::Object)),
    ("append", "Ljava/lang/CharSequence;II", |a, c| {
        let part = sequence_range(a, c, 1)?;
        append_units(a, c, part)
    }),
    ("delete", "II", |a, c| replace_range(a, c, Vec::new())),
    ("deleteCharAt", "I", delete_char_at),
    ("replace", "IILjava/lang/String;", |a, c| {
        let Some(Value::Ref(text)) = a.get(3).filter(|v| !matches!(v, Value::Ref(JRef::NULL))) else {
            return Err(JavaFault::NullPointerException);
        };
        let with = c.machine().str_units_of(*text)?;
        replace_range(a, c, with)
    }),
    ("insert", "ILjava/lang/CharSequence;II", |a, c| {
        let part = sequence_range(a, c, 2)?;
        insert(a, c, part)
    }),
    ("insert", "I[CII", |a, c| {
        let part = char_range(a, c, 2)?;
        insert(a, c, part)
    }),
    ("reverse", "", reverse),
];

fn insert_params() -> impl Iterator<Item = (String, Text)> {
    INSERTS.iter().map(|(ty, text)| (format!("I{ty}"), *text))
}

pub fn declare(b: &mut ClassBuilder, class: &str) {
    let access = ACCESS_PUBLIC | ACCESS_NATIVE;
    for (name, desc, _) in QUERIES {
        b.method(access, name, desc);
    }
    for (name, params, _) in EDITS {
        b.method(access, name, &format!("({params})L{class};"));
    }
    for (params, _) in insert_params() {
        b.method(access, "insert", &format!("({params})L{class};"));
    }
}

pub fn register(reg: &mut NativeRegistry, class: &'static str) {
    for &(name, desc, body) in QUERIES {
        reg.register(class, name, desc, body);
    }
    for &(name, params, body) in EDITS {
        reg.register(class, name, format!("({params})L{class};"), body);
    }
    for (params, text) in insert_params() {
        reg.register(class, "insert", format!("({params})L{class};"), move |args, ctx| {
            let part = text_of(args, ctx, 2, text)?;
            insert(args, ctx, part)
        });
    }
}

fn units(args: &[Value], ctx: &mut NativeCtx<'_>) -> Units {
    let (recv, class) = recv_class(args, ctx)?;
    let res = resolve(ctx, recv, class)?;
    Ok(state(&res, ctx)?.units)
}

fn edit(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    change: impl FnOnce(&mut Vec<u16>) -> Result<(), JavaFault>,
) -> Outcome {
    let (recv, class) = recv_class(args, ctx)?;
    let res = resolve(ctx, recv, class)?;
    let mut st = state(&res, ctx)?;
    let mut units = std::mem::take(&mut st.units);
    change(&mut units)?;
    let count = i32::try_from(units.len()).map_err(|_| JavaFault::OutOfMemory {
        what: "builder content",
    })?;
    write_back(ctx, &res, &st, &units, count)?;
    Ok(Some(Value::Ref(recv)))
}

fn index_fault(index: i32, length: usize) -> JavaFault {
    JavaFault::StringIndexOutOfBounds { index, length: length as i32 }
}

fn index_arg(args: &[Value], units: &[u16]) -> Result<usize, JavaFault> {
    let index = arg_int(args, 1, "builder index")?;
    usize::try_from(index)
        .ok()
        .filter(|&i| i < units.len())
        .ok_or_else(|| index_fault(index, units.len()))
}

fn text_of(args: &[Value], ctx: &mut NativeCtx<'_>, i: usize, text: Text) -> Units {
    let shown = match (text, args.get(i)) {
        (Text::Chars, _) => return char_array_units(ctx, args, i, "builder text"),
        (Text::Char, Some(Value::Int(c))) => return Ok(vec![*c as u16]),
        (Text::Boolean, Some(Value::Int(b))) => (*b != 0).to_string(),
        (Text::Number, Some(Value::Int(n))) => n.to_string(),
        (Text::Number, Some(Value::Long(n))) => n.to_string(),
        (Text::Number, Some(Value::Float(n))) => float_to_string(*n),
        (Text::Number, Some(Value::Double(n))) => double_to_string(*n),
        (Text::Object, Some(Value::Ref(obj))) => return object_text(ctx, *obj),
        (_, other) => {
            return Err(JavaFault::IncompatibleClassChangeError {
                what: format!("builder text: unexpected argument {other:?}"),
            })
        }
    };
    Ok(shown.encode_utf16().collect())
}

pub(crate) fn object_text(ctx: &mut NativeCtx<'_>, obj: JRef) -> Units {
    if obj.is_null() {
        return Ok("null".encode_utf16().collect());
    }
    if ctx.machine().is_str_obj(obj) {
        return ctx.machine().str_units_of(obj);
    }
    match ctx.call_method(obj, "toString", "()Ljava/lang/String;", &[])? {
        Value::Ref(s) if !s.is_null() => ctx.machine().str_units_of(s),
        _ => Ok("null".encode_utf16().collect()),
    }
}

fn append(args: &[Value], ctx: &mut NativeCtx<'_>, text: Text) -> Outcome {
    let part = text_of(args, ctx, 1, text)?;
    append_units(args, ctx, part)
}

fn append_units(args: &[Value], ctx: &mut NativeCtx<'_>, part: Vec<u16>) -> Outcome {
    edit(args, ctx, |units| {
        units.extend(part);
        Ok(())
    })
}

fn char_range(args: &[Value], ctx: &mut NativeCtx<'_>, at: usize) -> Units {
    let chars = char_array_units(ctx, args, at, "builder text")?;
    let offset = arg_int(args, at + 1, "builder offset")?;
    let len = arg_int(args, at + 2, "builder length")?;
    let length = chars.len() as i32;
    if offset < 0 || len < 0 || offset > length - len {
        return Err(JavaFault::IndexOutOfBoundsMessage {
            what: format!("offset {offset}, count {len}, length {length}"),
        });
    }
    Ok(chars[offset as usize..(offset + len) as usize].to_vec())
}

fn append_char_range(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let part = char_range(args, ctx, 1)?;
    append_units(args, ctx, part)
}

fn sequence_range(args: &[Value], ctx: &mut NativeCtx<'_>, at: usize) -> Units {
    let text = text_of(args, ctx, at, Text::Object)?;
    let start = arg_int(args, at + 1, "builder start")?;
    let end = arg_int(args, at + 2, "builder end")?;
    let length = text.len() as i32;
    if start < 0 || start > end || end > length {
        return Err(JavaFault::IndexOutOfBoundsMessage {
            what: format!("start {start}, end {end}, length {length}"),
        });
    }
    Ok(text[start as usize..end as usize].to_vec())
}

fn insert(args: &[Value], ctx: &mut NativeCtx<'_>, part: Vec<u16>) -> Outcome {
    let offset = arg_int(args, 1, "builder offset")?;
    edit(args, ctx, |units| {
        let at = usize::try_from(offset)
            .ok()
            .filter(|&i| i <= units.len())
            .ok_or_else(|| index_fault(offset, units.len()))?;
        units.splice(at..at, part);
        Ok(())
    })
}

/// Replace `[start, end)`, clamping `end` to the content.
fn replace_range(args: &[Value], ctx: &mut NativeCtx<'_>, with: Vec<u16>) -> Outcome {
    let start = arg_int(args, 1, "builder start")?;
    let end = arg_int(args, 2, "builder end")?;
    edit(args, ctx, |units| {
        let length = units.len() as i32;
        let end = end.min(length);
        if start < 0 || start > end {
            return Err(sioobe_range(start, end, length));
        }
        units.splice(start as usize..end as usize, with);
        Ok(())
    })
}

fn delete_char_at(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    edit(args, ctx, |units| {
        let at = index_arg(args, units)?;
        units.remove(at);
        Ok(())
    })
}

fn reverse(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    edit(args, ctx, |units| {
        // Whole code points, so a surrogate pair keeps its order.
        *units = char::decode_utf16(units.iter().copied())
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .flat_map(|c| match c {
                Ok(c) => c.encode_utf16(&mut [0; 2]).to_vec(),
                Err(lone) => vec![lone.unpaired_surrogate()],
            })
            .collect();
        Ok(())
    })
}

fn char_at(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let units = units(args, ctx)?;
    let at = index_arg(args, &units)?;
    Ok(Some(Value::Int(i32::from(units[at]))))
}

fn set_char_at(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let c = arg_int(args, 2, "builder char")? as u16;
    edit(args, ctx, |units| {
        let at = index_arg(args, units)?;
        units[at] = c;
        Ok(())
    })
    .map(|_| None)
}

fn set_length(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let length = arg_int(args, 1, "builder length")?;
    edit(args, ctx, |units| {
        let new = usize::try_from(length).map_err(|_| index_fault(length, units.len()))?;
        units.resize(new, 0);
        Ok(())
    })
    .map(|_| None)
}

fn capacity(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let (recv, class) = recv_class(args, ctx)?;
    let res = resolve(ctx, recv, class)?;
    Ok(Some(Value::Int(state(&res, ctx)?.capacity())))
}

fn ensure_capacity(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let wanted = arg_int(args, 1, "builder capacity")?;
    let (recv, class) = recv_class(args, ctx)?;
    let res = resolve(ctx, recv, class)?;
    let st = state(&res, ctx)?;
    if wanted > st.capacity() {
        crate::stringbuilder::store_with_capacity(ctx, &res, &st, wanted.max(st.capacity() * 2 + 2))?;
    }
    Ok(None)
}

fn substring(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let units = units(args, ctx)?;
    let length = units.len() as i32;
    let start = arg_int(args, 1, "builder start")?;
    let end = if args.len() > 2 { arg_int(args, 2, "builder end")? } else { length };
    if start < 0 || start > end || end > length {
        return Err(sioobe_range(start, end, length));
    }
    crate::string::new_str(ctx, &units[start as usize..end as usize]).map(Some)
}

fn search(args: &[Value], ctx: &mut NativeCtx<'_>, backwards: bool) -> Outcome {
    let units = units(args, ctx)?;
    let needle = crate::string::units_of(ctx, args, 1, "builder search")?;
    let from = match args.get(2) {
        Some(_) => arg_int(args, 2, "builder search")?,
        None if backwards => units.len() as i32,
        None => 0,
    };
    let found = if backwards {
        crate::string::last_index_of_str_impl(&units, &needle, from)
    } else {
        crate::string::index_of_str_impl(&units, &needle, from)
    };
    Ok(Some(Value::Int(found)))
}
