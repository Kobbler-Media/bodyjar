//! What natives share: allocating objects, reading arguments and accessing fields by name.
//!
//! A native constructor cannot chain to its superclass, so it sets the inherited fields itself.

use bdj_vm::mem::JRef;
use bdj_vm::objects::InstanceLayout;
use bdj_vm::{Machine, Value, JavaFault, VmError};

pub(crate) fn jf(e: VmError) -> JavaFault {
    e.into()
}

/// Calls a void Java method. `call_method` reports a void result as an error ending in "returned
/// void", which is success here.
pub fn call_void(
    ctx: &mut bdj_vm::native::NativeCtx<'_>,
    target: JRef,
    name: &str,
    desc: &str,
    args: &[Value],
) -> Result<(), JavaFault> {
    match ctx.call_method(target, name, desc, args) {
        Ok(_) => Ok(()),
        Err(JavaFault::IncompatibleClassChangeError { what })
            if what.ends_with("returned void") =>
        {
            Ok(())
        }
        Err(e) => Err(e),
    }
}

/// The receiver; fails when there is none.
pub fn recv(args: &[Value], what: &str) -> Result<JRef, JavaFault> {
    match args.first() {
        Some(Value::Ref(r)) => Ok(*r),
        _ => Err(JavaFault::IllegalArgumentException {
            what: format!("{what}: expected a receiver"),
        }),
    }
}

/// Null when missing.
pub fn ref_arg(args: &[Value], i: usize) -> JRef {
    match args.get(i) {
        Some(Value::Ref(r)) => *r,
        _ => JRef::NULL,
    }
}

/// 0 when missing.
pub fn int_arg(args: &[Value], i: usize) -> i32 {
    match args.get(i) {
        Some(Value::Int(v)) => *v,
        _ => 0,
    }
}

/// 0 when missing.
pub fn long_arg(args: &[Value], i: usize) -> i64 {
    match args.get(i) {
        Some(Value::Long(v)) => *v,
        _ => 0,
    }
}

/// A new object with all fields zero; no constructor runs.
pub fn alloc(machine: &mut Machine, class: &str) -> Result<JRef, JavaFault> {
    let entry = machine.load_class(class).map_err(jf)?;
    let layout = machine.instance_layout(&entry).map_err(jf)?;
    machine.alloc_instance_obj(&entry, &layout)
}

/// Looks the class up from the object: another application may have a class of the same name.
fn field_offset(
    machine: &mut Machine,
    obj: JRef,
    name: &str,
    desc: &str,
) -> Result<u32, JavaFault> {
    let entry = machine.runtime_class(obj).map_err(jf)?;
    let layout = machine.instance_layout(&entry).map_err(jf)?;
    find_offset(&layout, name, desc)
}

/// The offset of a field; an inherited one wins over one of the same name in a subclass.
pub fn find_offset(layout: &InstanceLayout, name: &str, desc: &str) -> Result<u32, JavaFault> {
    for (i, f) in layout.fields.iter().enumerate() {
        if f.name == name && f.descriptor == desc {
            return Ok(layout.offsets[i]);
        }
    }
    Err(JavaFault::IncompatibleClassChangeError {
        what: format!("no field {name} {desc} in layout"),
    })
}

/// Ignores the descriptor, so the field may have any reference type.
fn field_offset_named(machine: &mut Machine, obj: JRef, name: &str) -> Result<u32, JavaFault> {
    let entry = machine.runtime_class(obj).map_err(jf)?;
    let layout = machine.instance_layout(&entry).map_err(jf)?;
    for (i, f) in layout.fields.iter().enumerate() {
        if f.name == name {
            return Ok(layout.offsets[i]);
        }
    }
    Err(JavaFault::IncompatibleClassChangeError {
        what: format!("no field {name} in layout"),
    })
}

pub fn fget_i32(machine: &mut Machine, obj: JRef, name: &str) -> Result<i32, JavaFault> {
    let off = field_offset(machine, obj, name, "I")?;
    match machine.field_get(obj, off, "I")? {
        Value::Int(i) => Ok(i),
        other => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("field {name}: read {other:?}"),
        }),
    }
}

pub fn fget_f32(machine: &mut Machine, obj: JRef, name: &str) -> Result<f32, JavaFault> {
    let off = field_offset(machine, obj, name, "F")?;
    match machine.field_get(obj, off, "F")? {
        Value::Float(f) => Ok(f),
        other => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("field {name}: read {other:?}"),
        }),
    }
}

/// Reads a `boolean` field as 0 or 1.
pub fn fget_bool(machine: &mut Machine, obj: JRef, name: &str) -> Result<i32, JavaFault> {
    let off = field_offset(machine, obj, name, "Z")?;
    match machine.field_get(obj, off, "Z")? {
        Value::Int(i) => Ok(i),
        other => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("field {name}: read {other:?}"),
        }),
    }
}

/// Reads a reference field of any type.
pub fn fget_ref(machine: &mut Machine, obj: JRef, name: &str) -> Result<JRef, JavaFault> {
    let off = field_offset_named(machine, obj, name)?;
    match machine.field_get(obj, off, "Ljava/lang/Object;")? {
        Value::Ref(r) => Ok(r),
        other => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("field {name}: read {other:?}"),
        }),
    }
}

pub fn fget_i64(machine: &mut Machine, obj: JRef, name: &str) -> Result<i64, JavaFault> {
    let off = field_offset(machine, obj, name, "J")?;
    match machine.field_get(obj, off, "J")? {
        Value::Long(l) => Ok(l),
        other => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("field {name}: read {other:?}"),
        }),
    }
}

pub fn fset(
    machine: &mut Machine,
    obj: JRef,
    name: &str,
    desc: &str,
    v: Value,
) -> Result<(), JavaFault> {
    let off = field_offset(machine, obj, name, desc)?;
    machine.field_set(obj, off, desc, v)
}

/// Sets the source of an `EventObject`; like its constructor, this rejects null.
pub fn set_source(machine: &mut Machine, obj: JRef, source: JRef) -> Result<(), JavaFault> {
    if source.is_null() {
        return Err(JavaFault::IllegalArgumentException {
            what: "null source".to_string(),
        });
    }
    fset(
        machine,
        obj,
        "source",
        "Ljava/lang/Object;",
        Value::Ref(source),
    )
}

pub fn exception_ctor_empty(
    args: &[Value],
    ctx: &mut bdj_vm::native::NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    bdj_corelib::throwable::ctor_native("empty")(args, ctx)
}

pub fn exception_ctor_msg(
    args: &[Value],
    ctx: &mut bdj_vm::native::NativeCtx<'_>,
) -> Result<Option<Value>, JavaFault> {
    bdj_corelib::throwable::ctor_native("msg")(args, ctx)
}

/// The text of a `String` argument; `None` when null or missing.
pub fn string_arg(machine: &mut Machine, v: Option<&Value>) -> Result<Option<String>, JavaFault> {
    match v {
        Some(Value::Ref(r)) if !r.is_null() => {
            let units = machine.str_units_of(*r)?;
            Ok(Some(bdj_vm::objects::str_from_utf16(&units)))
        }
        _ => Ok(None),
    }
}

/// Calls a method without arguments that returns a `String`; `None` for a null target or result.
pub fn call_string(
    ctx: &mut bdj_vm::native::NativeCtx<'_>,
    target: JRef,
    name: &str,
    desc: &str,
) -> Result<Option<String>, JavaFault> {
    if target.is_null() {
        return Ok(None);
    }
    match ctx.call_method(target, name, desc, &[])? {
        Value::Ref(r) => Ok(natutil_string(ctx.machine(), r)?),
        _ => Ok(None),
    }
}

/// The text of a Java string, with unpaired surrogates replaced; `None` for null.
pub fn natutil_string(machine: &mut Machine, r: JRef) -> Result<Option<String>, JavaFault> {
    if r.is_null() {
        return Ok(None);
    }
    let units = machine.str_units_of(r)?;
    Ok(Some(bdj_vm::objects::str_from_utf16(&units)))
}

/// Creates an exception, runs its constructor and throws it; never returns `Ok`.
pub fn raise(
    ctx: &mut bdj_vm::native::NativeCtx<'_>,
    class: &str,
    init_desc: &str,
    args: &[Value],
) -> Result<(), JavaFault> {
    let entry = ctx.load_class(class)?;
    let layout = ctx.instance_layout(&entry)?;
    let obj = ctx.machine().alloc_instance_obj(&entry, &layout)?;
    call_void(ctx, obj, "<init>", init_desc, args)?;
    Err(bdj_corelib::raise::thrown(class, obj))
}