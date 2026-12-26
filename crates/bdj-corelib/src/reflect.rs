//! Invoking the methods and constructors, and reaching the fields, that [`crate::members`] hands
//! out.
//!
//! An invoked method runs inside this native, so its thread cannot stop for a garbage collection
//! until it returns.

use std::sync::Arc;

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::{ClassEntry, ScopeId};
use bdj_vm::{JavaFault, NativeRegistry, Value, VmError};

use crate::class::{class_name, display_name};
use crate::class_ops::instance_of;
use crate::class_ref;
use crate::collections::{fget, fget_int, fget_obj, fset, is_inst, str_units};
use crate::emitter::{ACCESS_PRIVATE, ACCESS_STATIC};
use crate::raise::{returned, throw_new, thrown};
use crate::string::Outcome;
use crate::synthesis::call_exact;
use crate::wrapper::first_slot;

pub const METHOD: &str = "java/lang/reflect/Method";
pub const CONSTRUCTOR: &str = "java/lang/reflect/Constructor";
pub const FIELD: &str = "java/lang/reflect/Field";

const INVOCATION_TARGET: &str = "java/lang/reflect/InvocationTargetException";
const OBJECT: &str = "Ljava/lang/Object;";

pub fn register(reg: &mut NativeRegistry) {
    reg.register(METHOD, "invoke", "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;", invoke);
    reg.register(CONSTRUCTOR, "newInstance", "([Ljava/lang/Object;)Ljava/lang/Object;", construct);
    reg.register(FIELD, "get", "(Ljava/lang/Object;)Ljava/lang/Object;", |args, ctx| {
        let (value, desc) = read(args, ctx)?;
        boxed(ctx, value, &desc).map(Some)
    });
    reg.register(FIELD, "set", "(Ljava/lang/Object;Ljava/lang/Object;)V", |args, ctx| {
        let Some(Value::Ref(new)) = args.get(2).cloned() else {
            return Err(mismatch());
        };
        write(args, ctx, |ctx, desc| unboxed(ctx, new, desc))
    });
    for (kind, desc) in PRIMITIVES {
        reg.register(FIELD, format!("get{kind}"), format!("({OBJECT}){desc}"), move |args, ctx| {
            let (value, from) = read(args, ctx)?;
            widen(value, &from, desc).map(Some).ok_or_else(mismatch)
        });
        reg.register(FIELD, format!("set{kind}"), format!("({OBJECT}{desc})V"), move |args, ctx| {
            let new = args.get(2).cloned().ok_or_else(mismatch)?;
            write(args, ctx, |_, to| widen(new, desc, to).ok_or_else(mismatch))
        });
    }
}

/// The typed accessors' name suffixes and descriptors.
pub const PRIMITIVES: &[(&str, &str)] = &[
    ("Boolean", "Z"),
    ("Byte", "B"),
    ("Char", "C"),
    ("Short", "S"),
    ("Int", "I"),
    ("Long", "J"),
    ("Float", "F"),
    ("Double", "D"),
];

/// The value does not fit the member or element it is meant for.
pub fn mismatch() -> JavaFault {
    JavaFault::IllegalArgumentException { what: "argument type mismatch".to_string() }
}

struct Member {
    /// The declaring class's internal name, and where it resolves.
    owner: String,
    scope: ScopeId,
    name: String,
    desc: String,
    is_static: bool,
    is_private: bool,
    /// Null for a static member.
    target: JRef,
}

impl Member {
    fn offset(&self, ctx: &mut NativeCtx<'_>) -> Result<u32, JavaFault> {
        let class = ctx.runtime_class(self.target)?;
        let layout = ctx.instance_layout(&class)?;
        let slot = layout.slot_of(&self.name, &self.desc, &self.owner);
        slot.map(|slot| layout.offsets[slot]).ok_or_else(|| JavaFault::IncompatibleClassChangeError {
            what: format!("{} has no field {}.{}", class.name, self.owner, self.name),
        })
    }
}

/// The `Method` or `Field` receiver, with argument 1 checked against it.
fn member(args: &[Value], ctx: &mut NativeCtx<'_>, kind: &'static str) -> Result<Member, JavaFault> {
    let Some(Value::Ref(recv)) = args.first().filter(|v| !matches!(v, Value::Ref(JRef::NULL))) else {
        return Err(JavaFault::NullPointerException);
    };
    let recv = *recv;
    let text = |ctx: &mut NativeCtx<'_>, field: &'static str| -> Result<String, JavaFault> {
        let s = fget_obj(ctx, recv, (field, "Ljava/lang/String;"), kind)?
            .ok_or(JavaFault::NullPointerException)?;
        Ok(String::from_utf16_lossy(&str_units(ctx, s)))
    };
    let name = text(ctx, "name")?;
    let desc = text(ctx, "descriptor")?;
    let class = fget(ctx, recv, ("clazz", "Ljava/lang/Class;"), kind)?;
    let scope = match &class {
        Value::Ref(r) => ctx.machine().class_obj_ref(*r).map_or(ScopeId::ROOT, |(scope, _)| scope),
        _ => ScopeId::ROOT,
    };
    let owner = class_name(ctx, &[class], kind)?;
    let modifiers = fget_int(ctx, recv, ("modifiers", "I"), kind)?;
    let is_static = modifiers & i32::from(ACCESS_STATIC) != 0;
    let is_private = modifiers & i32::from(ACCESS_PRIVATE) != 0;
    let target = match args.get(1) {
        _ if is_static || kind == CONSTRUCTOR => JRef::NULL,
        Some(Value::Ref(target)) if !target.is_null() => *target,
        _ => return Err(JavaFault::NullPointerException),
    };
    if !target.is_null() && !instance_of(ctx, target, &owner)? {
        return Err(JavaFault::IllegalArgumentException {
            what: "object is not an instance of declaring class".to_string(),
        });
    }
    Ok(Member { owner, scope, name, desc, is_static, is_private, target })
}

fn invoke(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let m = member(args, ctx, METHOD)?;
    let returns = m.desc.rsplit(')').next().unwrap_or_default();
    let mut values = arguments(ctx, &m.desc, args.get(2))?;
    let result = if m.is_static {
        ctx.machine().invoke_static_in(m.scope, &m.owner, &m.name, &m.desc, &values)
    } else if m.is_private {
        values.insert(0, Value::Ref(m.target));
        call_exact(ctx, m.scope, &m.owner, &m.name, &m.desc, &values)
    } else {
        returned(ctx.call_method_ex(m.target, &m.name, &m.desc, &values))
    };
    match result {
        Ok(Some(value)) => boxed(ctx, value, returns).map(Some),
        Ok(None) => Ok(Some(Value::Ref(JRef::NULL))),
        Err(e) => wrap_failure(ctx, e),
    }
}

/// The `Object[]` a caller supplied, as the values `desc` takes.
fn arguments(
    ctx: &mut NativeCtx<'_>,
    desc: &str,
    supplied: Option<&Value>,
) -> Result<Vec<Value>, JavaFault> {
    let supplied = match supplied {
        Some(Value::Ref(array)) if !array.is_null() => {
            let machine = ctx.machine();
            (0..machine.arr_len_of(*array)?)
                .map(|i| machine.ref_slot(*array, i))
                .collect::<Result<Vec<_>, _>>()?
        }
        _ => Vec::new(),
    };
    let (params, _) = desc[1..].split_once(')').unwrap_or_default();
    let params = split_descriptors(params);
    if params.len() != supplied.len() {
        return Err(JavaFault::IllegalArgumentException {
            what: "wrong number of arguments".to_string(),
        });
    }
    params.iter().zip(supplied).map(|(param, arg)| unboxed(ctx, arg, param)).collect()
}

fn construct(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let m = member(args, ctx, CONSTRUCTOR)?;
    let class = class_ref::load_in(ctx, m.scope, &m.owner)?;
    if class.is_abstract || class.is_interface {
        return throw_new(ctx, "java/lang/InstantiationException", Some(&display_name(&m.owner)));
    }
    let values = arguments(ctx, &m.desc, args.get(1))?;
    let object = if m.owner == bdj_vm::objects::STR_CLASS_NAME {
        ctx.new_string("")?
    } else {
        class_ref::initialize(ctx, &class)?;
        let layout = ctx.instance_layout(&class)?;
        ctx.machine().alloc_instance_obj(&class, &layout)?
    };
    match returned(ctx.call_method_ex(object, &m.name, &m.desc, &values)) {
        Ok(_) => Ok(Some(Value::Ref(object))),
        Err(e) => wrap_failure(ctx, e),
    }
}

fn wrap_failure(ctx: &mut NativeCtx<'_>, e: VmError) -> Outcome {
    let cause = match e {
        VmError::Thrown(t) => Value::Ref(t.obj.unwrap_or(JRef::NULL)),
        VmError::Java(fault) => match fault.java_class() {
            Some(class) => {
                let message = fault.java_message();
                ctx.machine().materialize_throwable(class, message.as_deref())
            }
            None => return Err(fault),
        },
        VmError::Trap(trap) => {
            return Err(JavaFault::IncompatibleClassChangeError { what: format!("{trap:?}") })
        }
    };
    let Value::Ref(wrapper) = ctx.machine().materialize_throwable(INVOCATION_TARGET, None) else {
        return Err(JavaFault::NoClassDefFoundError { name: INVOCATION_TARGET.to_string() });
    };
    fset(ctx, wrapper, ("target", "Ljava/lang/Throwable;"), INVOCATION_TARGET, cause)?;
    Err(thrown(INVOCATION_TARGET, wrapper))
}

pub fn split_descriptors(mut params: &str) -> Vec<&str> {
    let mut out = Vec::new();
    while !params.is_empty() {
        let dims = params.len() - params.trim_start_matches('[').len();
        let end = match params.as_bytes().get(dims) {
            Some(b'L') => params.find(';').map_or(params.len(), |i| i + 1),
            _ => dims + 1,
        };
        let (first, rest) = params.split_at(end.min(params.len()));
        out.push(first);
        params = rest;
    }
    out
}

fn is_primitive(desc: &str) -> bool {
    desc.len() == 1
}

/// An identity or widening primitive conversion (JLS 5.1.2).
pub fn widen(value: Value, from: &str, to: &str) -> Option<Value> {
    if from == to {
        return Some(value);
    }
    let order = |d: &str| "BSIJFD".find(d);
    let widens = match from {
        "C" => matches!(to, "I" | "J" | "F" | "D"),
        _ => order(from)? < order(to)?,
    };
    if !widens {
        return None;
    }
    Some(match (value, to) {
        (Value::Int(v), "S" | "I") => Value::Int(v),
        (Value::Int(v), "J") => Value::Long(i64::from(v)),
        (Value::Int(v), "F") => Value::Float(v as f32),
        (Value::Int(v), "D") => Value::Double(f64::from(v)),
        (Value::Long(v), "F") => Value::Float(v as f32),
        (Value::Long(v), "D") => Value::Double(v as f64),
        (Value::Float(v), "D") => Value::Double(f64::from(v)),
        _ => return None,
    })
}

/// Each primitive descriptor's wrapper class.
pub const BOXES: &[(&str, &str)] = &[
    ("Z", "java/lang/Boolean"),
    ("B", "java/lang/Byte"),
    ("C", "java/lang/Character"),
    ("S", "java/lang/Short"),
    ("I", "java/lang/Integer"),
    ("J", "java/lang/Long"),
    ("F", "java/lang/Float"),
    ("D", "java/lang/Double"),
];

/// `obj` as a value of type `desc`, unboxed if that is a primitive.
pub fn unboxed(ctx: &mut NativeCtx<'_>, obj: JRef, desc: &str) -> Result<Value, JavaFault> {
    if !is_primitive(desc) {
        let class = desc.strip_prefix('L').and_then(|d| d.strip_suffix(';')).unwrap_or(desc);
        if !obj.is_null() && !instance_of(ctx, obj, class)? {
            return Err(mismatch());
        }
        return Ok(Value::Ref(obj));
    }
    if obj.is_null() {
        return Err(mismatch());
    }
    if !is_inst(ctx, obj) {
        return Err(mismatch());
    }
    let class = ctx.machine().runtime_type_name(obj)?;
    let from = BOXES.iter().find(|(_, c)| *c == class).ok_or_else(mismatch)?.0;
    let value = first_slot(ctx, obj)?.ok_or_else(mismatch)?;
    widen(value, from, desc).ok_or_else(mismatch)
}

pub fn boxed(ctx: &mut NativeCtx<'_>, value: Value, desc: &str) -> Result<Value, JavaFault> {
    let Some((_, class)) = BOXES.iter().find(|(d, _)| *d == desc) else {
        return Ok(value);
    };
    match ctx.machine().invoke_static(class, "valueOf", &format!("({desc})L{class};"), &[value]) {
        Ok(Some(object)) => Ok(object),
        Ok(None) => Ok(Value::Ref(JRef::NULL)),
        Err(e) => Err(e.into()),
    }
}

fn static_slot(ctx: &mut NativeCtx<'_>, m: &Member) -> Result<(Arc<ClassEntry>, usize), JavaFault> {
    let class = class_ref::load_in(ctx, m.scope, &m.owner)?;
    class_ref::initialize(ctx, &class)?;
    let slot = class.static_fields.iter().find(|f| f.name == m.name && f.descriptor == m.desc).map(|f| f.slot);
    match slot {
        Some(slot) => Ok((class, usize::from(slot))),
        None => Err(JavaFault::NoSuchFieldError {
            owner: m.owner.clone(),
            name: m.name.clone(),
            descriptor: m.desc.clone(),
        }),
    }
}

fn read(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<(Value, String), JavaFault> {
    let m = member(args, ctx, FIELD)?;
    let value = if m.is_static {
        let (class, slot) = static_slot(ctx, &m)?;
        class.statics.get(slot).ok_or_else(mismatch)?
    } else {
        let offset = m.offset(ctx)?;
        ctx.machine().field_get(m.target, offset, &m.desc)?
    };
    Ok((value, m.desc))
}

fn write(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    new: impl FnOnce(&mut NativeCtx<'_>, &str) -> Result<Value, JavaFault>,
) -> Outcome {
    let m = member(args, ctx, FIELD)?;
    let value = new(ctx, &m.desc)?;
    if m.is_static {
        let (class, slot) = static_slot(ctx, &m)?;
        class.statics.set(slot, &value);
    } else {
        let offset = m.offset(ctx)?;
        ctx.machine().field_set(m.target, offset, &m.desc, value)?;
    }
    Ok(None)
}
