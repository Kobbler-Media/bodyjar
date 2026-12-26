//! `String`'s byte-array constructors and `getBytes`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::charset::Charset;
use crate::io::{arg_int, arg_string, byte_array, bytes_value};
use crate::raise::throw_new;
use crate::string::{units_of, Outcome, StringMethod};

/// The members, declared and registered by `string.rs`.
pub const METHODS: &[StringMethod] = &[
    ("<init>", "([B)V", false, |a, c| init(a, c, None, None)),
    ("<init>", "([BII)V", false, |a, c| init(a, c, Some(2), None)),
    ("<init>", "([BLjava/lang/String;)V", false, |a, c| init(a, c, None, Some(2))),
    ("<init>", "([BIILjava/lang/String;)V", false, |a, c| init(a, c, Some(2), Some(4))),
    ("<init>", "([BI)V", false, |a, c| {
        let length = byte_array(c, a, 1, "String.<init>").and_then(|b| c.machine().arr_len_of(b))? as i32;
        init_with_high_byte(a, c, 0, length)
    }),
    ("<init>", "([BIII)V", false, |a, c| {
        init_with_high_byte(a, c, arg_int(a, 3, "String.<init>")?, arg_int(a, 4, "String.<init>")?)
    }),
    ("<init>", "([III)V", false, init_code_points),
    ("<init>", "(Ljava/lang/StringBuffer;)V", false, init_shown),
    ("<init>", "(Ljava/lang/StringBuilder;)V", false, init_shown),
    ("getBytes", "()[B", false, |a, c| get_bytes(a, c, Charset::Utf8)),
    ("getBytes", "(Ljava/lang/String;)[B", false, |a, c| match charset_arg(a, c, 1)? {
        Ok(charset) => get_bytes(a, c, charset),
        Err(name) => unsupported(c, &name),
    }),
];

fn unsupported(ctx: &mut NativeCtx<'_>, name: &str) -> Outcome {
    throw_new(ctx, "java/io/UnsupportedEncodingException", Some(name))
}

fn charset_arg(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    at: usize,
) -> Result<Result<Charset, String>, JavaFault> {
    let name = arg_string(ctx, args, at, "String charset")?;
    Ok(Charset::named(&name).ok_or(name))
}

/// `range` and `charset` are the positions of those arguments, if taken.
fn init(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    range: Option<usize>,
    charset: Option<usize>,
) -> Outcome {
    let array = byte_array(ctx, args, 1, "String.<init>")?;
    let length = ctx.machine().arr_len_of(array)? as i32;
    let (offset, count) = match range {
        Some(at) => (arg_int(args, at, "String.<init>")?, arg_int(args, at + 1, "String.<init>")?),
        None => (0, length),
    };
    let words = range_of(ctx, array, offset, count)?;
    let charset = match charset {
        Some(at) => match charset_arg(args, ctx, at)? {
            Ok(charset) => charset,
            Err(name) => return unsupported(ctx, &name),
        },
        None => Charset::Utf8,
    };
    let bytes: Vec<u8> = words.into_iter().map(|w| w as u8).collect();
    fill(args, ctx, &charset.decode(&bytes))
}

fn fill(args: &[Value], ctx: &mut NativeCtx<'_>, units: &[u16]) -> Outcome {
    let recv = match args.first() {
        Some(Value::Ref(r)) => *r,
        _ => JRef::NULL,
    };
    ctx.machine().set_str_units(recv, units)?;
    Ok(None)
}

/// `String(bytes, high, ..)`: each byte with `high` above it.
fn init_with_high_byte(args: &[Value], ctx: &mut NativeCtx<'_>, offset: i32, count: i32) -> Outcome {
    let array = byte_array(ctx, args, 1, "String.<init>")?;
    let high = (arg_int(args, 2, "String.<init>")? as u16) << 8;
    let words = range_of(ctx, array, offset, count)?;
    let units: Vec<u16> = words.into_iter().map(|w| high | w as u16 & 0xFF).collect();
    fill(args, ctx, &units)
}

fn init_code_points(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let array = match args.get(1) {
        Some(Value::Ref(a)) if !a.is_null() => *a,
        _ => return Err(JavaFault::NullPointerException),
    };
    let (offset, count) = (arg_int(args, 2, "String.<init>")?, arg_int(args, 3, "String.<init>")?);
    let mut units = Vec::new();
    for word in range_of(ctx, array, offset, count)? {
        match (word as u32, char::from_u32(word as u32)) {
            (_, Some(c)) => units.extend_from_slice(c.encode_utf16(&mut [0; 2])),
            (lone @ 0xD800..=0xDFFF, None) => units.push(lone as u16),
            (other, None) => return throw_new(ctx, "java/lang/IllegalArgumentException", Some(&(other as i32).to_string())),
        }
    }
    fill(args, ctx, &units)
}

fn range_of(ctx: &mut NativeCtx<'_>, array: JRef, offset: i32, count: i32) -> Result<Vec<i64>, JavaFault> {
    let length = ctx.machine().arr_len_of(array)? as i32;
    if offset < 0 || count < 0 || offset > length - count {
        return Err(JavaFault::StringIndexOutOfBoundsCtorRange { offset, count, length });
    }
    ctx.machine().prim_words(array, offset, count)
}

/// What the argument's `toString` gives.
fn init_shown(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let source = match args.get(1) {
        Some(Value::Ref(s)) if !s.is_null() => *s,
        _ => return Err(JavaFault::NullPointerException),
    };
    let units = crate::builder_edit::object_text(ctx, source)?;
    fill(args, ctx, &units)
}

fn get_bytes(args: &[Value], ctx: &mut NativeCtx<'_>, charset: Charset) -> Outcome {
    let units = units_of(ctx, args, 0, "String.getBytes")?;
    bytes_value(ctx, &charset.encode(&units)).map(Some)
}
