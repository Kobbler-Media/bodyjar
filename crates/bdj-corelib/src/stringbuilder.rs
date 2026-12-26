//! `java/lang/StringBuilder` and `java/lang/StringBuffer`, which share their natives and keep their
//! state in the JDK's private fields `value` and `count`.


use bdj_vm::lookup::FieldName;
use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::emitter::{ClassBuilder, ACCESS_NATIVE, ACCESS_PRIVATE, ACCESS_PUBLIC};
use crate::floatfmt::{double_to_string, float_to_string};

pub const SB_CLASS: &str = "java/lang/StringBuilder";
pub const SBF_CLASS: &str = "java/lang/StringBuffer";

const INITIAL_CAP: i32 = 16;

pub fn class_bytes() -> Vec<(&'static str, Vec<u8>)> {
    [(SB_CLASS, METHODS_SB), (SBF_CLASS, METHODS_SBF)]
        .into_iter()
        .map(|(class, methods)| {
            let mut b = ClassBuilder::new();
            b.field(ACCESS_PRIVATE, "value", "[C");
            b.field(ACCESS_PRIVATE, "count", "I");
            let pub_native = ACCESS_PUBLIC | ACCESS_NATIVE;
            for (name, desc) in methods {
                b.method(pub_native, name, desc);
            }
            crate::builder_edit::declare(&mut b, class);
            let interfaces = ["java/lang/CharSequence", "java/io/Serializable"];
            (class, b.build_with_interfaces(class, Some("java/lang/Object"), ACCESS_PUBLIC, &interfaces))
        })
        .collect()
}

/// The VM matches descriptors exactly and `append` returns the receiver's own type, so each class
/// needs its own list.
const METHODS_SB: &[(&str, &str)] = &[
    ("<init>", "()V"),
    ("<init>", "(I)V"),
    ("<init>", "(Ljava/lang/String;)V"),
    ("append", "(C)Ljava/lang/StringBuilder;"),
    ("append", "(Z)Ljava/lang/StringBuilder;"),
    ("append", "(I)Ljava/lang/StringBuilder;"),
    ("append", "(J)Ljava/lang/StringBuilder;"),
    ("append", "(F)Ljava/lang/StringBuilder;"),
    ("append", "(D)Ljava/lang/StringBuilder;"),
    ("append", "(Ljava/lang/String;)Ljava/lang/StringBuilder;"),
    ("append", "(Ljava/lang/Object;)Ljava/lang/StringBuilder;"),
    ("length", "()I"),
    ("toString", "()Ljava/lang/String;"),
];

const METHODS_SBF: &[(&str, &str)] = &[
    ("<init>", "()V"),
    ("<init>", "(I)V"),
    ("<init>", "(Ljava/lang/String;)V"),
    ("append", "(C)Ljava/lang/StringBuffer;"),
    ("append", "(Z)Ljava/lang/StringBuffer;"),
    ("append", "(I)Ljava/lang/StringBuffer;"),
    ("append", "(J)Ljava/lang/StringBuffer;"),
    ("append", "(F)Ljava/lang/StringBuffer;"),
    ("append", "(D)Ljava/lang/StringBuffer;"),
    ("append", "(Ljava/lang/String;)Ljava/lang/StringBuffer;"),
    ("append", "(Ljava/lang/Object;)Ljava/lang/StringBuffer;"),
    ("length", "()I"),
    ("toString", "()Ljava/lang/String;"),
];

pub fn register(reg: &mut NativeRegistry) {
    for class in [SB_CLASS, SBF_CLASS] {
        crate::builder_edit::register(reg, class);
        reg.register(class, "<init>", "()V", init_empty);
        reg.register(class, "<init>", "(I)V", init_capacity);
        reg.register(class, "<init>", "(Ljava/lang/String;)V", init_string);
        for &(name, desc) in METHODS_SB {
            if name != "append" {
                continue;
            }
            match desc {
                "(C)Ljava/lang/StringBuilder;" => reg.register(class, name, desc, append_char),
                "(Z)Ljava/lang/StringBuilder;" => reg.register(class, name, desc, append_bool),
                "(I)Ljava/lang/StringBuilder;" => reg.register(class, name, desc, append_int),
                "(J)Ljava/lang/StringBuilder;" => reg.register(class, name, desc, append_long),
                "(F)Ljava/lang/StringBuilder;" => reg.register(class, name, desc, append_float),
                "(D)Ljava/lang/StringBuilder;" => reg.register(class, name, desc, append_double),
                "(Ljava/lang/String;)Ljava/lang/StringBuilder;" => {
                    reg.register(class, name, desc, append_str)
                }
                "(Ljava/lang/Object;)Ljava/lang/StringBuilder;" => {
                    reg.register(class, name, desc, append_object)
                }
                _ => unreachable!(),
            }
        }
        for &(name, desc) in METHODS_SBF {
            if name != "append" {
                continue;
            }
            match desc {
                "(C)Ljava/lang/StringBuffer;" => reg.register(class, name, desc, append_char),
                "(Z)Ljava/lang/StringBuffer;" => reg.register(class, name, desc, append_bool),
                "(I)Ljava/lang/StringBuffer;" => reg.register(class, name, desc, append_int),
                "(J)Ljava/lang/StringBuffer;" => reg.register(class, name, desc, append_long),
                "(F)Ljava/lang/StringBuffer;" => reg.register(class, name, desc, append_float),
                "(D)Ljava/lang/StringBuffer;" => reg.register(class, name, desc, append_double),
                "(Ljava/lang/String;)Ljava/lang/StringBuffer;" => {
                    reg.register(class, name, desc, append_str)
                }
                "(Ljava/lang/Object;)Ljava/lang/StringBuffer;" => {
                    reg.register(class, name, desc, append_object)
                }
                _ => unreachable!(),
            }
        }
        reg.register(class, "length", "()I", length);
        reg.register(class, "toString", "()Ljava/lang/String;", to_string);
    }
}

fn receiver(ctx: &mut NativeCtx<'_>, args: &[Value], class: &str) -> Result<JRef, JavaFault> {
    match args.first() {
        Some(Value::Ref(obj)) if crate::collections::is_inst(ctx, *obj) => {
            Ok(*obj)
        }
        Some(other) => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{class} native called on a non-instance receiver ({other:?})"),
        }),
        None => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{class} native called without a receiver"),
        }),
    }
}

/// A checked receiver and the offsets of its fields, looked up once per call.
pub(crate) struct Resolved {
    recv: JRef,
    class: &'static str,
    voff: u32,
    coff: u32,
}

/// Separate from `resolve` so that a native can check its own arguments in between.
pub(crate) fn recv_class(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<(JRef, &'static str), JavaFault> {
    let recv = receiver(ctx, args, "builder")?;
    let class = builder_class_of(ctx, recv)?;
    Ok((recv, class))
}

pub(crate) fn resolve(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    class: &'static str,
) -> Result<Resolved, JavaFault> {
    let mut offset = |name: &'static str, descriptor: &'static str, why: &str| {
        let field = FieldName { name, descriptor, owner: class };
        ctx.machine().field_offset(recv, &field).map_err(|_| malformed(class, why))
    };
    let voff = offset("value", "[C", "no value field in layout")?;
    let coff = offset("count", "I", "no count field in layout")?;
    Ok(Resolved { recv, class, voff, coff })
}

pub(crate) struct State {
    /// The raw word in the `value` field, known to be a non-null `char[]`.
    value_word: u32,
    /// The capacity.
    value_len: u32,
    /// Only the used part of the array.
    pub(crate) units: Vec<u16>,
    count: i32,
}

/// Reads the whole state under one heap lock.
pub(crate) fn state(res: &Resolved, ctx: &mut NativeCtx<'_>) -> Result<State, JavaFault> {
    let bs = ctx
        .machine()
        .memory()
        .builder_state(res.recv, res.voff, res.coff)
        .map_err(bdj_vm::objects::heap_fault)?;
    if bs.value_word == 0 || !ctx.machine().class_name_is(bs.value_class_id, "[C") {
        return Err(malformed(
            res.class,
            "value field is not a char[] (hostile putfield)",
        ));
    }
    let len_i = bs.value_len as i32;
    if len_i < 0 {
        return Err(JavaFault::ArrayIndexOutOfBounds {
            index: 0,
            length: len_i,
        });
    }
    // Checked against the capacity, because `units` holds only `count` units.
    let count = bs.count_word as i32;
    if count < 0 || count as usize > bs.value_len as usize {
        return Err(malformed(res.class, "count field out of range"));
    }
    debug_assert_eq!(bs.units.len(), count as usize);
    Ok(State {
        value_word: bs.value_word,
        value_len: bs.value_len,
        units: bs.units,
        count,
    })
}

fn malformed(class: &str, why: &str) -> JavaFault {
    JavaFault::IncompatibleClassChangeError {
        what: format!("{class} internal state inconsistent: {why}"),
    }
}

/// Store `units` and `count`, growing the array when they do not fit. `st` must come from `state`
/// in the same call.
pub(crate) fn write_back(
    ctx: &mut NativeCtx<'_>,
    res: &Resolved,
    st: &State,
    units: &[u16],
    count: i32,
) -> Result<(), JavaFault> {
    if units.len() <= st.value_len as usize {
        ctx.machine()
            .memory()
            .builder_write_in_place(
                res.recv,
                st.value_word,
                st.value_len,
                res.coff,
                units,
                count,
            )
            .map_err(bdj_vm::objects::heap_fault)?;
        return Ok(());
    }
    // Doubles the capacity, not the used length.
    let old_cap = st.value_len as i32;
    let need = units.len() as i32;
    let new_cap = (old_cap * 2).max(need).max(INITIAL_CAP);
    store_new(ctx, res, units, count, new_cap)
}

fn store_new(
    ctx: &mut NativeCtx<'_>,
    res: &Resolved,
    units: &[u16],
    count: i32,
    capacity: i32,
) -> Result<(), JavaFault> {
    let obj = new_char_array(ctx, capacity)?;
    ctx.machine()
        .memory()
        .builder_store(res.recv, obj, res.voff, res.coff, units, count)
        .map_err(bdj_vm::objects::heap_fault)?;
    Ok(())
}

pub(crate) fn store_with_capacity(
    ctx: &mut NativeCtx<'_>,
    res: &Resolved,
    st: &State,
    capacity: i32,
) -> Result<(), JavaFault> {
    store_new(ctx, res, &st.units, st.count, capacity)
}

impl State {
    pub(crate) fn capacity(&self) -> i32 {
        self.value_len as i32
    }
}

fn new_char_array(ctx: &mut NativeCtx<'_>, n: i32) -> Result<JRef, JavaFault> {
    let class_id = ctx.machine().class_id("[C");
    bdj_vm::mem::objmodel::alloc_prim_array(ctx.machine().memory_mut(), class_id, n)
        .map_err(bdj_vm::objects::heap_fault)
}

pub(crate) fn init_empty(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    init_with_capacity(args, INITIAL_CAP, ctx)
}

fn init_capacity(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let capacity = match args.get(1) {
        Some(Value::Int(capacity)) => *capacity,
        _ => {
            return Err(JavaFault::IllegalStateException {
                what: "StringBuilder/StringBuffer.<init>(I): expected an int capacity".into(),
            })
        }
    };
    init_with_capacity(args, capacity, ctx)
}

fn init_with_capacity(
    args: &[Value],
    capacity: i32,
    ctx: &mut NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    let (recv, class) = recv_class(args, ctx)?;
    let res = resolve(ctx, recv, class)?;
    let arr = new_char_array(ctx, capacity)?;
    ctx.machine()
        .memory()
        .builder_store(res.recv, arr, res.voff, res.coff, &[], 0)
        .map_err(bdj_vm::objects::heap_fault)?;
    Ok(None)
}

fn init_string(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let (recv, class) = recv_class(args, ctx)?;
    let units = match args.get(1) {
        Some(Value::Ref(JRef::NULL)) => return Err(JavaFault::NullPointerException),
        _ => string_units(ctx, args, 1)?,
    };
    let res = resolve(ctx, recv, class)?;
    let count = units.len() as i32;
    let cap = count + INITIAL_CAP;
    let arr = new_char_array(ctx, cap)?;
    ctx.machine()
        .memory()
        .builder_store(res.recv, arr, res.voff, res.coff, &units, count)
        .map_err(bdj_vm::objects::heap_fault)?;
    Ok(None)
}

fn builder_class_of(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<&'static str, JavaFault> {
    if let Ok(id) = ctx.machine().obj_class_id(recv) {
        if ctx.machine().class_name_is(id, SB_CLASS) {
            return Ok(SB_CLASS);
        }
        if ctx.machine().class_name_is(id, SBF_CLASS) {
            return Ok(SBF_CLASS);
        }
    }
    let name = ctx.machine().runtime_type_name(recv)?;
    if name == SB_CLASS {
        Ok(SB_CLASS)
    } else if name == SBF_CLASS {
        Ok(SBF_CLASS)
    } else {
        Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{name} is not a StringBuilder/StringBuffer"),
        })
    }
}

fn string_units(ctx: &mut NativeCtx<'_>, args: &[Value], i: usize) -> Result<Vec<u16>, JavaFault> {
    match args.get(i) {
        Some(Value::Ref(obj)) if ctx.machine().is_str_obj(*obj) => {
            Ok(ctx.machine().str_units_of(*obj).unwrap_or_default())
        }
        Some(Value::Ref(_)) => Err(JavaFault::ClassCastException {
            from: Some("non-string".to_string()),
            to: "java/lang/String".to_string(),
        }),
        Some(_) => Err(JavaFault::ClassCastException {
            from: None,
            to: "java/lang/String".to_string(),
        }),
        None => Err(JavaFault::NullPointerException),
    }
}

fn append_units(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    add: Vec<u16>,
) -> Result<Option<Value>, JavaFault> {
    let (recv, class) = recv_class(args, ctx)?;
    let res = resolve(ctx, recv, class)?;
    let mut st = state(&res, ctx)?;
    let count = st
        .count
        .checked_add(add.len() as i32)
        .ok_or_else(|| malformed(class, "append length overflow"))?;
    let mut units = std::mem::take(&mut st.units);
    units.extend(add);
    write_back(ctx, &res, &st, &units, count)?;
    Ok(Some(Value::Ref(res.recv)))
}

fn append_char(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let c = match args.get(1) {
        Some(Value::Int(i)) => *i as u16,
        _ => return Err(JavaFault::IncompatibleClassChangeError {
            what: "append: expected a char argument".into(),
        }),
    };
    append_units(args, ctx, vec![c])
}

fn append_bool(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let b = match args.get(1) {
        Some(Value::Int(i)) => *i != 0,
        _ => {
            return Err(JavaFault::IncompatibleClassChangeError {
                what: "append: expected a boolean argument".into(),
            })
        }
    };
    append_str_text(args, ctx, if b { "true" } else { "false" })
}

fn append_int(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.get(1) {
        Some(Value::Int(i)) => append_str_text(args, ctx, &i.to_string()),
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: "append: expected an int argument".into(),
        }),
    }
}

fn append_long(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.get(1) {
        Some(Value::Long(l)) => append_str_text(args, ctx, &l.to_string()),
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: "append: expected a long argument".into(),
        }),
    }
}

fn append_float(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.get(1) {
        Some(Value::Float(f)) => append_str_text(args, ctx, &float_to_string(*f)),
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: "append: expected a float argument".into(),
        }),
    }
}

fn append_double(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.get(1) {
        Some(Value::Double(d)) => append_str_text(args, ctx, &double_to_string(*d)),
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: "append: expected a double argument".into(),
        }),
    }
}

fn append_str(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.get(1) {
        Some(Value::Ref(JRef::NULL)) => append_str_text(args, ctx, "null"),
        _ => {
            let units = string_units(ctx, args, 1)?;
            append_units(args, ctx, units)
        }
    }
}

fn append_str_text(args: &[Value], ctx: &mut NativeCtx<'_>, s: &str) -> Result<Option<Value>, JavaFault> {
    append_units(args, ctx, bdj_vm::objects::utf16_units(s))
}

fn append_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    match args.get(1) {
        Some(Value::Ref(JRef::NULL)) => append_str_text(args, ctx, "null"),
        Some(Value::Ref(obj)) if crate::collections::is_str(ctx, *obj) => {
            let units = string_units(ctx, args, 1)?;
            append_units(args, ctx, units)
        }
        Some(Value::Ref(obj)) => {
            match ctx.call_method(*obj, "toString", "()Ljava/lang/String;", &[]) {
                Ok(Value::Ref(so)) if ctx.machine().is_str_obj(so) => {
                    let units = ctx.machine().str_units_of(so).unwrap_or_default();
                    append_units(args, ctx, units)
                }
                Ok(_) => append_str_text(args, ctx, "null"),
                // The text of `Object.toString`, for an `Object` class without that method.
                Err(JavaFault::NoSuchMethodError { .. }) => {
                    let rt = ctx.machine().runtime_type_name(*obj)?;
                    let h = ctx.identity_hash(*obj) as u32;
                    append_str_text(
                        args,
                        ctx,
                        &format!("{}@{:x}", rt.replace('/', "."), h),
                    )
                }
                Err(f) => Err(f),
            }
        }
        Some(other) => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("append(Object): cannot stringify {other:?}"),
        }),
        None => Err(JavaFault::IncompatibleClassChangeError {
            what: "append(Object): missing argument".into(),
        }),
    }
}

fn length(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let (recv, class) = recv_class(args, ctx)?;
    let res = resolve(ctx, recv, class)?;
    let st = state(&res, ctx)?;
    Ok(Some(Value::Int(st.count)))
}

fn to_string(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let (recv, class) = recv_class(args, ctx)?;
    let res = resolve(ctx, recv, class)?;
    let st = state(&res, ctx)?;
    crate::string::new_str(ctx, &st.units).map(Some)
}
