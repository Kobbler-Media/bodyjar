//! `java.util.Arrays`: sorting, searching, copying, filling and printing.

use std::cmp::Ordering;

use bdj_vm::mem::JRef;
use bdj_vm::objects::PrimType;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::emitter::{ClassBuilder, ACCESS_NATIVE, ACCESS_PUBLIC, ACCESS_STATIC};
use crate::floatfmt::{double_to_string, float_to_string};

pub const ARRAYS: &str = "java/util/Arrays";

type F = fn(&[Value], &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault>;

// Must match how bdj-vm stores and loads primitive array elements.

fn encode(elem: PrimType, v: &Value) -> Result<i64, JavaFault> {
    match (elem, v) {
        (PrimType::Boolean, Value::Int(i)) => Ok(i64::from(*i != 0)),
        (PrimType::Char, Value::Int(i)) => Ok(i64::from(*i as u16)),
        (PrimType::Byte, Value::Int(i)) => Ok(i64::from(*i as i8)),
        (PrimType::Short, Value::Int(i)) => Ok(i64::from(*i as i16)),
        (PrimType::Int, Value::Int(i)) => Ok(i64::from(*i)),
        (PrimType::Long, Value::Long(l)) => Ok(*l),
        (PrimType::Float, Value::Float(fl)) => Ok(i64::from(fl.to_bits() as i32)),
        (PrimType::Double, Value::Double(d)) => Ok(d.to_bits() as i64),
        (e, other) => Err(icce(format!(
            "Arrays: {}[] element vs {other:?} operand",
            e.letter()
        ))),
    }
}

fn raw_order(elem: PrimType, a: i64, b: i64) -> Ordering {
    match elem {
        PrimType::Boolean => a.cmp(&b),
        PrimType::Char => (a as u16).cmp(&(b as u16)),
        PrimType::Byte => (a as i8).cmp(&(b as i8)),
        PrimType::Short => (a as i16).cmp(&(b as i16)),
        PrimType::Int => (a as i32).cmp(&(b as i32)),
        PrimType::Long => a.cmp(&b),
        PrimType::Float => float_key(a as u32).cmp(&float_key(b as u32)),
        PrimType::Double => double_key(a as u64).cmp(&double_key(b as u64)),
    }
}

/// Orders as `Float.compare` does: -0.0 below 0.0, and NaN last.
pub(crate) fn float_key(bits: u32) -> u32 {
    if (bits >> 23) & 0xFF == 0xFF && bits & 0x007F_FFFF != 0 {
        return u32::MAX;
    }
    if bits & (1u32 << 31) != 0 {
        !bits
    } else {
        bits ^ (1u32 << 31)
    }
}

pub(crate) fn double_key(bits: u64) -> u64 {
    let exp = (bits >> 52) & 0x7FF;
    let man = bits & 0x000F_FFFF_FFFF_FFFF;
    if exp == 0x7FF && man != 0 {
        return u64::MAX;
    }
    if bits & (1u64 << 63) != 0 {
        !bits
    } else {
        bits ^ (1u64 << 63)
    }
}

fn icce(what: String) -> JavaFault {
    JavaFault::IncompatibleClassChangeError { what }
}

fn prim_arg(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    i: usize,
    elem: PrimType,
    what: &str,
) -> Result<JRef, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(obj)) if !obj.is_null() && ctx.machine().is_prim_arr_obj(*obj) => {
            let got = prim_elem(ctx, *obj);
            if got == Some(elem) {
                return Ok(*obj);
            }
            Err(icce(format!(
                "{what}: expected {}[] element type, got {}[]",
                elem.letter(),
                got.map(|g| g.letter()).unwrap_or("?")
            )))
        }
        Some(Value::Ref(JRef::NULL)) => Err(JavaFault::NullPointerException),
        Some(Value::Ref(obj)) => Err(icce(format!(
            "{what}: operand {}, want an array",
            kind_word(ctx, *obj)
        ))),
        Some(other) => Err(icce(format!("{what}: operand {other:?}, want an array"))),
        None => Err(icce(format!("{what}: missing operand"))),
    }
}

fn prim_elem(ctx: &mut NativeCtx<'_>, obj: JRef) -> Option<PrimType> {
    let name = ctx.machine().runtime_type_name(obj).ok()?;
    name.as_bytes().last().copied().and_then(PrimType::from_letter)
}

fn kind_word(ctx: &mut NativeCtx<'_>, obj: JRef) -> &'static str {
    let m = ctx.machine();
    if m.is_str_obj(obj) {
        "string"
    } else if m.is_instance_obj(obj) {
        "instance"
    } else {
        "array"
    }
}

fn obj_arg(ctx: &mut NativeCtx<'_>, args: &[Value], i: usize, what: &str) -> Result<JRef, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(obj)) if !obj.is_null() && ctx.machine().is_ref_arr_obj(*obj) => Ok(*obj),
        Some(Value::Ref(obj)) if ctx.machine().is_prim_arr_obj(*obj) => {
            let got = prim_elem(ctx, *obj).map(|g| g.letter()).unwrap_or("?");
            Err(icce(format!("{what}: expected Object[], got {got}[]")))
        }
        Some(Value::Ref(JRef::NULL)) => Err(JavaFault::NullPointerException),
        Some(Value::Ref(obj)) => Err(icce(format!(
            "{what}: operand {}, want an array",
            kind_word(ctx, *obj)
        ))),
        Some(other) => Err(icce(format!("{what}: operand {other:?}, want an array"))),
        None => Err(icce(format!("{what}: missing operand"))),
    }
}

fn i32_arg(args: &[Value], i: usize, what: &str) -> Result<i32, JavaFault> {
    match args.get(i) {
        Some(Value::Int(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: operand {other:?}, want int"))),
        None => Err(icce(format!("{what}: missing operand"))),
    }
}

fn as_ref_array(ctx: &mut NativeCtx<'_>, obj: JRef, what: &str) -> Result<Vec<JRef>, JavaFault> {
    if !ctx.machine().is_ref_arr_obj(obj) {
        return Err(icce(format!("{what}: array lost its kind")));
    }
    let len = ctx.machine().arr_len_of(obj)?;
    let m = ctx.machine();
    let mut out = Vec::with_capacity(len as usize);
    for i in 0..len {
        out.push(m.ref_slot(obj, i)?);
    }
    Ok(out)
}

fn as_prim_raws(ctx: &mut NativeCtx<'_>, obj: JRef) -> Vec<i64> {
    if !ctx.machine().is_prim_arr_obj(obj) {
        return Vec::new();
    }
    let len = ctx.machine().arr_len_of(obj).unwrap_or(0);
    let mut out = Vec::with_capacity(len as usize);
    for i in 0..len as i32 {
        match ctx.machine().prim_word(obj, i) {
            Ok(w) => out.push(w),
            Err(_) => break,
        }
    }
    out
}

fn prim_len(ctx: &mut NativeCtx<'_>, arr: JRef) -> i32 {
    if !ctx.machine().is_prim_arr_obj(arr) {
        return 0;
    }
    ctx.machine().arr_len_of(arr).unwrap_or(0) as i32
}

fn type_name(elem: PrimType) -> &'static str {
    match elem {
        PrimType::Boolean => "boolean",
        PrimType::Byte => "byte",
        PrimType::Char => "char",
        PrimType::Short => "short",
        PrimType::Int => "int",
        PrimType::Long => "long",
        PrimType::Float => "float",
        PrimType::Double => "double",
    }
}

fn sort_prim(args: &[Value], ctx: &mut NativeCtx<'_>, elem: PrimType) -> Result<Option<Value>, JavaFault> {
    let arr = prim_arg(ctx, args, 0, elem, "Arrays.sort")?;
    if !ctx.machine().is_prim_arr_obj(arr) {
        return Err(icce("Arrays.sort: array lost its primitive kind".into()));
    }
    let len = prim_len(ctx, arr);
    let mut words = as_prim_raws(ctx, arr);
    words.truncate(len as usize);
    words.sort_by(|a, b| raw_order(elem, *a, *b));
    for (i, w) in words.iter().enumerate() {
        ctx.machine().set_prim_word(arr, i as i32, *w)?;
    }
    Ok(None)
}

fn ordering_of(v: Value, what: &str) -> Result<Ordering, JavaFault> {
    match v {
        Value::Int(i) => Ok(if i < 0 {
            Ordering::Less
        } else if i > 0 {
            Ordering::Greater
        } else {
            Ordering::Equal
        }),
        other => Err(icce(format!("{what} returned {other:?}, want int"))),
    }
}

fn natural_order(ctx: &mut NativeCtx<'_>, a: &Value, b: &Value) -> Result<Ordering, JavaFault> {
    let ra = match a {
        Value::Ref(obj) => *obj,
        _ => return Err(JavaFault::NullPointerException),
    };
    let r = ctx.call_method(ra, "compareTo", "(Ljava/lang/Object;)I", std::slice::from_ref(b))?;
    ordering_of(r, "compareTo")
}

/// A null comparator means natural order.
fn compare_via(
    ctx: &mut NativeCtx<'_>,
    a: &Value,
    b: &Value,
    cmp: &Value,
) -> Result<Ordering, JavaFault> {
    match cmp {
        Value::Ref(JRef::NULL) => natural_order(ctx, a, b),
        Value::Ref(co) if crate::collections::is_inst(ctx, *co) => {
            let r = ctx.call_method(
                *co,
                "compare",
                "(Ljava/lang/Object;Ljava/lang/Object;)I",
                &[a.clone(), b.clone()],
            )?;
            ordering_of(r, "compare")
        }
        other => Err(icce(format!(
            "Arrays.sort: comparator is {other:?}, want a Comparator or null"
        ))),
    }
}

pub(crate) fn sort_natural(
    ctx: &mut NativeCtx<'_>,
    data: &mut Vec<Value>,
) -> Result<(), JavaFault> {
    merge_sort(ctx, data, &Value::Ref(JRef::NULL))
}

pub(crate) fn sort_with(
    ctx: &mut NativeCtx<'_>,
    data: &mut Vec<Value>,
    cmp: &Value,
) -> Result<(), JavaFault> {
    merge_sort(ctx, data, cmp)
}

/// Stable, as Java requires for objects.
fn merge_sort(
    ctx: &mut NativeCtx<'_>,
    data: &mut Vec<Value>,
    cmp: &Value,
) -> Result<(), JavaFault> {
    let n = data.len();
    if n < 2 {
        return Ok(());
    }
    let mut buf = data.clone();
    merge_rec(ctx, data, &mut buf, 0, n as i32, cmp)?;
    Ok(())
}

fn merge_rec(
    ctx: &mut NativeCtx<'_>,
    data: &mut Vec<Value>,
    buf: &mut Vec<Value>,
    lo: i32,
    hi: i32,
    cmp: &Value,
) -> Result<(), JavaFault> {
    if hi - lo < 2 {
        return Ok(());
    }
    let mid = lo + (hi - lo) / 2;
    merge_rec(ctx, data, buf, lo, mid, cmp)?;
    merge_rec(ctx, data, buf, mid, hi, cmp)?;
    if compare_via(ctx, &data[(mid - 1) as usize], &data[mid as usize], cmp)?
        != Ordering::Greater
    {
        return Ok(());
    }
    let (mut i, mut j, mut k) = (lo, mid, lo);
    while i < mid && j < hi {
        let take_left =
            compare_via(ctx, &data[i as usize], &data[j as usize], cmp)? != Ordering::Greater;
        buf[k as usize] = if take_left {
            let v = data[i as usize].clone();
            i += 1;
            v
        } else {
            let v = data[j as usize].clone();
            j += 1;
            v
        };
        k += 1;
    }
    while i < mid {
        buf[k as usize] = data[i as usize].clone();
        i += 1;
        k += 1;
    }
    while j < hi {
        buf[k as usize] = data[j as usize].clone();
        j += 1;
        k += 1;
    }
    data.splice(lo as usize..hi as usize, buf[lo as usize..hi as usize].iter().cloned());
    Ok(())
}

fn obj_values(ctx: &mut NativeCtx<'_>, arr: JRef) -> Result<Vec<Value>, JavaFault> {
    let data = as_ref_array(ctx, arr, "Arrays")?;
    Ok(data.into_iter().map(Value::Ref).collect())
}

fn sort_obj(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let arr = obj_arg(ctx, args, 0, "Arrays.sort(Object[])")?;
    let mut data = obj_values(ctx, arr)?;
    let natural = Value::Ref(JRef::NULL);
    merge_sort(ctx, &mut data, &natural)?;
    write_back_obj(ctx, arr, &data)
}

fn sort_obj_cmp(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let arr = obj_arg(ctx, args, 0, "Arrays.sort(Object[],Comparator)")?;
    let cmp = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    let mut data = obj_values(ctx, arr)?;
    merge_sort(ctx, &mut data, &cmp)?;
    write_back_obj(ctx, arr, &data)
}

fn write_back_obj(ctx: &mut NativeCtx<'_>, arr: JRef, data: &[Value]) -> Result<Option<Value>, JavaFault> {
    if !ctx.machine().is_ref_arr_obj(arr) {
        return Err(icce("Arrays.sort: array lost its kind".into()));
    }
    for (i, v) in data.iter().enumerate() {
        match v {
            Value::Ref(r) => ctx.machine().set_ref_slot(arr, i as u32, *r)?,
            _ => ctx.machine().set_ref_slot(arr, i as u32, JRef::NULL)?,
        }
    }
    Ok(None)
}

fn copy_of(args: &[Value], ctx: &mut NativeCtx<'_>, elem: PrimType) -> Result<Option<Value>, JavaFault> {
    let n = i32_arg(args, 1, "Arrays.copyOf")?;
    if n < 0 {
        return Err(JavaFault::NegativeArraySize { size: n });
    }
    let arr = prim_arg(ctx, args, 0, elem, "Arrays.copyOf")?;
    let raws = as_prim_raws(ctx, arr);
    let out = alloc_prim(ctx, elem, n)?;
    for (i, raw) in raws.iter().take(n as usize).enumerate() {
        ctx.machine().set_prim_word(out, i as i32, *raw)?;
    }
    Ok(Some(Value::Ref(out)))
}

fn alloc_prim(ctx: &mut NativeCtx<'_>, e: PrimType, len: i32) -> Result<JRef, JavaFault> {
    let name = format!("[{}", e.letter());
    let class_id = ctx.machine().class_id(&name);
    bdj_vm::mem::objmodel::alloc_prim_array(ctx.machine().memory_mut(), class_id, len)
        .map_err(bdj_vm::objects::heap_fault)
}

fn copy_of_range(args: &[Value], ctx: &mut NativeCtx<'_>, elem: PrimType) -> Result<Option<Value>, JavaFault> {
    let from = i32_arg(args, 1, "Arrays.copyOfRange")?;
    let to = i32_arg(args, 2, "Arrays.copyOfRange")?;
    if from > to {
        return Err(JavaFault::IllegalArgumentException {
            what: format!("{from} > {to}"),
        });
    }
    let arr = prim_arg(ctx, args, 0, elem, "Arrays.copyOfRange")?;
    let raws = as_prim_raws(ctx, arr);
    let len = raws.len() as i32;
    if from < 0 {
        return Err(JavaFault::ArrayCopyOutOfBounds {
            what: format!(
                "arraycopy: source index {from} out of bounds for {}[{len}]",
                type_name(elem)
            ),
        });
    }
    let copy_len = len.min(to) - from;
    if copy_len < 0 {
        return Err(JavaFault::ArrayCopyOutOfBounds {
            what: format!("arraycopy: length {copy_len} is negative"),
        });
    }
    let new_len = (to - from).max(0);
    let out = alloc_prim(ctx, elem, new_len)?;
    for i in 0..copy_len {
        ctx.machine().set_prim_word(out, i, raws[(from + i) as usize])?;
    }
    Ok(Some(Value::Ref(out)))
}

fn fill_range_check(from: i32, to: i32, len: i32) -> Result<(), JavaFault> {
    if from > to {
        return Err(JavaFault::IllegalArgumentException {
            what: format!("fromIndex({from}) > toIndex({to})"),
        });
    }
    if from < 0 {
        return Err(JavaFault::ArrayIndexOutOfBounds {
            index: from,
            length: len,
        });
    }
    if to > len {
        return Err(JavaFault::ArrayIndexOutOfBounds {
            index: to,
            length: len,
        });
    }
    Ok(())
}

fn fill_prim(args: &[Value], ctx: &mut NativeCtx<'_>, elem: PrimType, ranged: bool) -> Result<Option<Value>, JavaFault> {
    let arr = prim_arg(ctx, args, 0, elem, "Arrays.fill")?;
    let (from, to, v) = if ranged {
        (
            i32_arg(args, 1, "Arrays.fill")?,
            i32_arg(args, 2, "Arrays.fill")?,
            args.get(3).cloned().unwrap_or(Value::Int(0)),
        )
    } else {
        (0, 0, args.get(1).cloned().unwrap_or(Value::Int(0)))
    };
    let raw = encode(elem, &v)?;
    let len = prim_len(ctx, arr);
    let (from, to) = if ranged {
        fill_range_check(from, to, len)?;
        (from, to)
    } else {
        (0, len)
    };
    ctx.machine().set_prim_words(arr, from, &vec![raw; (to - from) as usize])?;
    Ok(None)
}

fn fill_obj(args: &[Value], ctx: &mut NativeCtx<'_>, ranged: bool) -> Result<Option<Value>, JavaFault> {
    let arr = obj_arg(ctx, args, 0, "Arrays.fill(Object[])")?;
    let (from, to, v) = if ranged {
        (
            i32_arg(args, 1, "Arrays.fill")?,
            i32_arg(args, 2, "Arrays.fill")?,
            args.get(3).cloned().unwrap_or(Value::Ref(JRef::NULL)),
        )
    } else {
        (0, 0, args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL)))
    };
    let len = crate::collections::arr_len(ctx, arr);
    let (from, to) = if ranged {
        fill_range_check(from, to, len)?;
        (from, to)
    } else {
        (0, len)
    };
    let slot = match &v {
        Value::Ref(r) => *r,
        _ => return Err(icce("Arrays.fill: value operand is not a reference".into())),
    };
    for i in from..to {
        ctx.machine().set_ref_slot(arr, i as u32, slot)?;
    }
    Ok(None)
}

fn to_string_prim(args: &[Value], ctx: &mut NativeCtx<'_>, elem: PrimType) -> Result<Option<Value>, JavaFault> {
    let arr = prim_arg(ctx, args, 0, elem, "Arrays.toString")?;
    let raws = as_prim_raws(ctx, arr);
    let parts: Vec<String> = raws.iter().map(|&r| format_prim(elem, r)).collect();
    str_result(&format!("[{}]", parts.join(", ")), ctx)
}

fn format_prim(elem: PrimType, raw: i64) -> String {
    match elem {
        PrimType::Boolean => {
            if raw != 0 {
                "true"
            } else {
                "false"
            }
            .to_string()
        }
        PrimType::Char => {
            char::from_u32(raw as u16 as u32)
                .map(|c| c.to_string())
                .unwrap_or_else(|| String::from_utf16_lossy(&[raw as u16]))
        }
        PrimType::Byte => (raw as i8).to_string(),
        PrimType::Short => (raw as i16).to_string(),
        PrimType::Int => (raw as i32).to_string(),
        PrimType::Long => raw.to_string(),
        PrimType::Float => float_to_string(f32::from_bits(raw as u32)),
        PrimType::Double => double_to_string(f64::from_bits(raw as u64)),
    }
}

fn to_string_obj(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let arr = obj_arg(ctx, args, 0, "Arrays.toString(Object[])")?;
    let data = obj_values(ctx, arr)?;
    let mut parts = Vec::with_capacity(data.len());
    for e in &data {
        parts.push(render_element(ctx, e)?);
    }
    str_result(&format!("[{}]", parts.join(", ")), ctx)
}

fn render_element(ctx: &mut NativeCtx<'_>, v: &Value) -> Result<String, JavaFault> {
    match v {
        Value::Ref(JRef::NULL) => Ok("null".to_string()),
        Value::Ref(obj) => {
            enum Shape {
                Str(Vec<u16>),
                Array(String),
                Instance,
            }
            let obj = *obj;
            let shape = {
                let m = ctx.machine();
                if m.is_str_obj(obj) {
                    Shape::Str(m.str_units_of(obj).unwrap_or_default())
                } else if m.is_prim_arr_obj(obj) {
                    Shape::Array(m.runtime_type_name(obj).unwrap_or_default())
                } else if m.is_ref_arr_obj(obj) {
                    let elem = m.ref_arr_elem_name(obj)?;
                    let name = if elem.starts_with('[') {
                        elem
                    } else {
                        format!("[L{};", elem.replace('/', "."))
                    };
                    Shape::Array(name)
                } else if m.is_instance_obj(obj) {
                    Shape::Instance
                } else {
                    Shape::Str(Vec::new())
                }
            };
            match shape {
                Shape::Str(units) => Ok(bdj_vm::objects::str_from_utf16(&units)),
                Shape::Array(prefix) => Ok(format!("{prefix}@{:x}", hash_of(ctx, obj))),
                Shape::Instance => {
                    let rt = ctx.machine().runtime_type_name(obj)?;
                    match ctx.call_method(obj, "toString", "()Ljava/lang/String;", &[]) {
                        Ok(Value::Ref(so)) if ctx.machine().is_str_obj(so) => Ok(
                            bdj_vm::objects::str_from_utf16(
                                &ctx.machine().str_units_of(so).unwrap_or_default(),
                            ),
                        ),
                        Ok(_) => Ok("null".to_string()),
                        Err(JavaFault::NoSuchMethodError { .. }) => Ok(format!(
                            "{}@{:x}",
                            rt.replace('/', "."),
                            hash_of(ctx, obj)
                        )),
                        Err(other) => Err(other),
                    }
                }
            }
        }
        other => Ok(format!("{other:?}")),
    }
}

fn hash_of(ctx: &mut NativeCtx<'_>, obj: JRef) -> u32 {
    ctx.identity_hash(obj) as u32
}

fn str_result(s: &str, ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let obj = ctx.new_string(s)?;
    Ok(Some(Value::Ref(obj)))
}

macro_rules! prim_wrap {
    ($($name:ident => $call:expr),* $(,)?) => { $(
        fn $name(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
            let f = $call;
            f(args, ctx)
        }
    )* };
}

prim_wrap! {
    sort_b   => |args, ctx| sort_prim(args, ctx, PrimType::Byte),
    sort_c   => |args, ctx| sort_prim(args, ctx, PrimType::Char),
    sort_s   => |args, ctx| sort_prim(args, ctx, PrimType::Short),
    sort_i   => |args, ctx| sort_prim(args, ctx, PrimType::Int),
    sort_j   => |args, ctx| sort_prim(args, ctx, PrimType::Long),
    sort_f   => |args, ctx| sort_prim(args, ctx, PrimType::Float),
    sort_d   => |args, ctx| sort_prim(args, ctx, PrimType::Double),
    copy_z   => |args, ctx| copy_of(args, ctx, PrimType::Boolean),
    copy_b   => |args, ctx| copy_of(args, ctx, PrimType::Byte),
    copy_c   => |args, ctx| copy_of(args, ctx, PrimType::Char),
    copy_s   => |args, ctx| copy_of(args, ctx, PrimType::Short),
    copy_i   => |args, ctx| copy_of(args, ctx, PrimType::Int),
    copy_j   => |args, ctx| copy_of(args, ctx, PrimType::Long),
    copy_f   => |args, ctx| copy_of(args, ctx, PrimType::Float),
    copy_d   => |args, ctx| copy_of(args, ctx, PrimType::Double),
    range_z  => |args, ctx| copy_of_range(args, ctx, PrimType::Boolean),
    range_b  => |args, ctx| copy_of_range(args, ctx, PrimType::Byte),
    range_c  => |args, ctx| copy_of_range(args, ctx, PrimType::Char),
    range_s  => |args, ctx| copy_of_range(args, ctx, PrimType::Short),
    range_i  => |args, ctx| copy_of_range(args, ctx, PrimType::Int),
    range_j  => |args, ctx| copy_of_range(args, ctx, PrimType::Long),
    range_f  => |args, ctx| copy_of_range(args, ctx, PrimType::Float),
    range_d  => |args, ctx| copy_of_range(args, ctx, PrimType::Double),
    ts_z     => |args, ctx| to_string_prim(args, ctx, PrimType::Boolean),
    ts_b     => |args, ctx| to_string_prim(args, ctx, PrimType::Byte),
    ts_c     => |args, ctx| to_string_prim(args, ctx, PrimType::Char),
    ts_s     => |args, ctx| to_string_prim(args, ctx, PrimType::Short),
    ts_i     => |args, ctx| to_string_prim(args, ctx, PrimType::Int),
    ts_j     => |args, ctx| to_string_prim(args, ctx, PrimType::Long),
    ts_f     => |args, ctx| to_string_prim(args, ctx, PrimType::Float),
    ts_d     => |args, ctx| to_string_prim(args, ctx, PrimType::Double),
    fill_z   => |args, ctx| fill_prim(args, ctx, PrimType::Boolean, false),
    fill_b   => |args, ctx| fill_prim(args, ctx, PrimType::Byte, false),
    fill_c   => |args, ctx| fill_prim(args, ctx, PrimType::Char, false),
    fill_s   => |args, ctx| fill_prim(args, ctx, PrimType::Short, false),
    fill_i   => |args, ctx| fill_prim(args, ctx, PrimType::Int, false),
    fill_j   => |args, ctx| fill_prim(args, ctx, PrimType::Long, false),
    fill_f   => |args, ctx| fill_prim(args, ctx, PrimType::Float, false),
    fill_d   => |args, ctx| fill_prim(args, ctx, PrimType::Double, false),
    fillr_z  => |args, ctx| fill_prim(args, ctx, PrimType::Boolean, true),
    fillr_b  => |args, ctx| fill_prim(args, ctx, PrimType::Byte, true),
    fillr_c  => |args, ctx| fill_prim(args, ctx, PrimType::Char, true),
    fillr_s  => |args, ctx| fill_prim(args, ctx, PrimType::Short, true),
    fillr_i  => |args, ctx| fill_prim(args, ctx, PrimType::Int, true),
    fillr_j  => |args, ctx| fill_prim(args, ctx, PrimType::Long, true),
    fillr_f  => |args, ctx| fill_prim(args, ctx, PrimType::Float, true),
    fillr_d  => |args, ctx| fill_prim(args, ctx, PrimType::Double, true),
}

/// Every method the class declares, with its native.
#[allow(clippy::vec_init_then_push)] // one push per declared overload
fn method_table() -> Vec<(&'static str, &'static str, F)> {
    let mut out: Vec<(&'static str, &'static str, F)> = Vec::new();
    // Java has no `sort(boolean[])`.
    out.push(("sort", "([B)V", sort_b));
    out.push(("sort", "([C)V", sort_c));
    out.push(("sort", "([D)V", sort_d));
    out.push(("sort", "([F)V", sort_f));
    out.push(("sort", "([I)V", sort_i));
    out.push(("sort", "([J)V", sort_j));
    out.push(("sort", "([S)V", sort_s));
    out.push(("sort", "([Ljava/lang/Object;)V", sort_obj));
    out.push(("sort", "([Ljava/lang/Object;Ljava/util/Comparator;)V", sort_obj_cmp));
    out.push(("copyOf", "([ZI)[Z", copy_z));
    out.push(("copyOf", "([BI)[B", copy_b));
    out.push(("copyOf", "([CI)[C", copy_c));
    out.push(("copyOf", "([SI)[S", copy_s));
    out.push(("copyOf", "([II)[I", copy_i));
    out.push(("copyOf", "([JI)[J", copy_j));
    out.push(("copyOf", "([FI)[F", copy_f));
    out.push(("copyOf", "([DI)[D", copy_d));
    out.push(("copyOfRange", "([ZII)[Z", range_z));
    out.push(("copyOfRange", "([BII)[B", range_b));
    out.push(("copyOfRange", "([CII)[C", range_c));
    out.push(("copyOfRange", "([SII)[S", range_s));
    out.push(("copyOfRange", "([III)[I", range_i));
    out.push(("copyOfRange", "([JII)[J", range_j));
    out.push(("copyOfRange", "([FII)[F", range_f));
    out.push(("copyOfRange", "([DII)[D", range_d));
    out.push(("toString", "([Z)Ljava/lang/String;", ts_z));
    out.push(("toString", "([B)Ljava/lang/String;", ts_b));
    out.push(("toString", "([C)Ljava/lang/String;", ts_c));
    out.push(("toString", "([S)Ljava/lang/String;", ts_s));
    out.push(("toString", "([I)Ljava/lang/String;", ts_i));
    out.push(("toString", "([J)Ljava/lang/String;", ts_j));
    out.push(("toString", "([F)Ljava/lang/String;", ts_f));
    out.push(("toString", "([D)Ljava/lang/String;", ts_d));
    out.push((
        "toString",
        "([Ljava/lang/Object;)Ljava/lang/String;",
        to_string_obj,
    ));
    out.push(("fill", "([ZZ)V", fill_z));
    out.push(("fill", "([BB)V", fill_b));
    out.push(("fill", "([CC)V", fill_c));
    out.push(("fill", "([SS)V", fill_s));
    out.push(("fill", "([II)V", fill_i));
    out.push(("fill", "([JJ)V", fill_j));
    out.push(("fill", "([FF)V", fill_f));
    out.push(("fill", "([DD)V", fill_d));
    out.push((
        "fill",
        "([Ljava/lang/Object;Ljava/lang/Object;)V",
        |a, c| fill_obj(a, c, false),
    ));
    out.push(("fill", "([ZIIZ)V", fillr_z));
    out.push(("fill", "([BIIB)V", fillr_b));
    out.push(("fill", "([CIIC)V", fillr_c));
    out.push(("fill", "([SIIS)V", fillr_s));
    out.push(("fill", "([IIII)V", fillr_i));
    out.push(("fill", "([JIIJ)V", fillr_j));
    out.push(("fill", "([FIIF)V", fillr_f));
    out.push(("fill", "([DIID)V", fillr_d));
    out.push((
        "fill",
        "([Ljava/lang/Object;IILjava/lang/Object;)V",
        |a, c| fill_obj(a, c, true),
    ));
    out
}

pub fn class_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for (name, desc, _) in method_table() {
        b.method(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_NATIVE, name, desc);
    }
    crate::delegates::declare(&mut b, ARRAYS);
    b.build(ARRAYS, Some("java/lang/Object"), ACCESS_PUBLIC | 0x0020)
}

pub fn register(reg: &mut NativeRegistry) {
    for (name, desc, f) in method_table() {
        reg.register(ARRAYS, name, desc, f);
    }
}