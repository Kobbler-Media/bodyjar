//! The `compareTo(Object)` methods javac generates for a `Comparable` class, for the ones built
//! natively. Each checks its argument's class, then compares.


use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::arrays::{double_key, float_key};

const BRIDGE_DESC: &str = "(Ljava/lang/Object;)I";

fn ord_i32(o: std::cmp::Ordering) -> i32 {
    match o {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

fn cce(from: &str, to: &str) -> JavaFault {
    JavaFault::ClassCastException {
        from: Some(from.replace('/', ".")),
        to: to.replace('/', "."),
    }
}

fn recv_inst(ctx: &mut NativeCtx<'_>, args: &[Value]) -> Result<JRef, JavaFault> {
    match args.first() {
        Some(Value::Ref(obj)) if crate::collections::is_inst(ctx, *obj) => {
            Ok(*obj)
        }
        _ => Err(JavaFault::IncompatibleClassChangeError {
            what: "bridge receiver is not an instance".to_string(),
        }),
    }
}

/// The `value` field, which a box class declares first.
fn value_slot(ctx: &mut NativeCtx<'_>, obj: JRef) -> Result<Value, JavaFault> {
    let klass = ctx.runtime_class(obj)?;
    let layout = ctx.instance_layout(&klass)?;
    match (layout.fields.first(), layout.offsets.first()) {
        (Some(f), Some(&off)) => ctx.machine().field_get(obj, off, &f.descriptor),
        _ => Ok(Value::Int(0)),
    }
}

fn arg_boxed(ctx: &mut NativeCtx<'_>, args: &[Value], class: &str) -> Result<Value, JavaFault> {
    match args.get(1) {
        Some(Value::Ref(obj)) if !obj.is_null() => {
            let ok = ctx.machine().is_instance_obj(*obj)
                && ctx.machine().runtime_type_name(*obj).ok().as_deref() == Some(class);
            if !ok {
                return Err(cce(class, class));
            }
            value_slot(ctx, *obj)
        }
        Some(Value::Ref(JRef::NULL)) => Err(JavaFault::NullPointerException),
        Some(other) => Err(cce(&format!("{other:?}"), class)),
        None => Err(cce(class, class)),
    }
}

fn int_box(ctx: &mut NativeCtx<'_>, args: &[Value], class: &str) -> Result<Option<Value>, JavaFault> {
    let recv = recv_inst(ctx, args)?;
    let this = value_slot(ctx, recv)?;
    let that = arg_boxed(ctx, args, class)?;
    match (this, that) {
        (Value::Int(a), Value::Int(b)) => Ok(Some(Value::Int(ord_i32(a.cmp(&b))))),
        _ => Err(cce(class, class)),
    }
}

fn integer_cmp_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    int_box(ctx, args, "java/lang/Integer")
}

fn byte_cmp_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    int_box(ctx, args, "java/lang/Byte")
}

fn short_cmp_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    int_box(ctx, args, "java/lang/Short")
}

fn long_cmp_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = recv_inst(ctx, args)?;
    let this = value_slot(ctx, recv)?;
    let that = arg_boxed(ctx, args, "java/lang/Long")?;
    match (this, that) {
        (Value::Long(a), Value::Long(b)) => Ok(Some(Value::Int(ord_i32(a.cmp(&b))))),
        _ => Err(cce("java/lang/Long", "java/lang/Long")),
    }
}

fn double_cmp_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = recv_inst(ctx, args)?;
    let this = value_slot(ctx, recv)?;
    let that = arg_boxed(ctx, args, "java/lang/Double")?;
    match (this, that) {
        (Value::Double(a), Value::Double(b)) => {
            Ok(Some(Value::Int(ord_i32(double_key(a.to_bits()).cmp(&double_key(b.to_bits()))))))
        }
        _ => Err(cce("java/lang/Double", "java/lang/Double")),
    }
}

fn float_cmp_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = recv_inst(ctx, args)?;
    let this = value_slot(ctx, recv)?;
    let that = arg_boxed(ctx, args, "java/lang/Float")?;
    match (this, that) {
        (Value::Float(a), Value::Float(b)) => {
            Ok(Some(Value::Int(ord_i32(float_key(a.to_bits()).cmp(&float_key(b.to_bits()))))))
        }
        _ => Err(cce("java/lang/Float", "java/lang/Float")),
    }
}

/// The difference between the two, not just its sign.
fn character_cmp_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = recv_inst(ctx, args)?;
    let this = value_slot(ctx, recv)?;
    let that = arg_boxed(ctx, args, "java/lang/Character")?;
    match (this, that) {
        (Value::Int(a), Value::Int(b)) => {
            Ok(Some(Value::Int((a as u16) as i32 - (b as u16) as i32)))
        }
        _ => Err(cce("java/lang/Character", "java/lang/Character")),
    }
}

fn string_cmp_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = match args.first() {
        Some(Value::Ref(obj)) if crate::collections::is_str(ctx, *obj) => *obj,
        _ => {
            return Err(cce("java/lang/String", "java/lang/String"));
        }
    };
    let a = crate::collections::str_units(ctx, recv);
    let b = match args.get(1) {
        Some(Value::Ref(obj)) if crate::collections::is_str(ctx, *obj) => {
            crate::collections::str_units(ctx, *obj)
        }
        Some(Value::Ref(JRef::NULL)) => return Err(JavaFault::NullPointerException),
        _ => return Err(cce("java/lang/String", "java/lang/String")),
    };
    for (x, y) in a.iter().zip(b.iter()) {
        if x != y {
            return Ok(Some(Value::Int(*x as i32 - *y as i32)));
        }
    }
    Ok(Some(Value::Int(a.len() as i32 - b.len() as i32)))
}

fn boolean_cmp_object(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = recv_inst(ctx, args)?;
    let this = value_slot(ctx, recv)?;
    let that = arg_boxed(ctx, args, "java/lang/Boolean")?;
    match (this, that) {
        (Value::Int(a), Value::Int(b)) => {
            let (a, b) = (a != 0, b != 0);
            let ord = if a == b {
                std::cmp::Ordering::Equal
            } else if a {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Less
            };
            Ok(Some(Value::Int(ord_i32(ord))))
        }
        _ => Err(cce("java/lang/Boolean", "java/lang/Boolean")),
    }
}

/// The classes declare the methods in their own modules.
pub fn register(reg: &mut NativeRegistry) {
    reg.register("java/lang/String", "compareTo", BRIDGE_DESC, string_cmp_object);
    reg.register("java/lang/Integer", "compareTo", BRIDGE_DESC, integer_cmp_object);
    reg.register("java/lang/Byte", "compareTo", BRIDGE_DESC, byte_cmp_object);
    reg.register("java/lang/Short", "compareTo", BRIDGE_DESC, short_cmp_object);
    reg.register("java/lang/Long", "compareTo", BRIDGE_DESC, long_cmp_object);
    reg.register("java/lang/Double", "compareTo", BRIDGE_DESC, double_cmp_object);
    reg.register("java/lang/Float", "compareTo", BRIDGE_DESC, float_cmp_object);
    reg.register("java/lang/Character", "compareTo", BRIDGE_DESC, character_cmp_object);
    reg.register("java/lang/Boolean", "compareTo", BRIDGE_DESC, boolean_cmp_object);
}