//! `java/lang/Class`: finding methods, constructors and fields.

use std::sync::Arc;

use bdj_classfile::attribute::AttributeValue;
use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::{ClassEntry, MethodData};
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::class::{class_name, display_name, CLASS};
use crate::class_ops::{array_of, class_array, descriptor_of_class, name_of_descriptor};
use crate::class_ref;
use crate::collections::{alloc, fset};
use crate::emitter::{ClassBuilder, ACCESS_NATIVE, ACCESS_PUBLIC};
use crate::hierarchy::ancestors;
use crate::io::arg_string;
use crate::raise::throw_new;
use crate::reflect::{split_descriptors, CONSTRUCTOR, FIELD, METHOD};
use crate::string::Outcome;

const CLASS_DESC: &str = "Ljava/lang/Class;";
const CLASSES_DESC: &str = "[Ljava/lang/Class;";
const STRING_DESC: &str = "Ljava/lang/String;";
const INIT: &str = "<init>";

type Body = fn(&[Value], &mut NativeCtx<'_>) -> Outcome;

const METHODS: &[(&str, &str, Body)] = &[
    ("getMethod", "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;", |a, c| {
        get_method(a, c, false)
    }),
    ("getDeclaredMethod", "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;", |a, c| {
        get_method(a, c, true)
    }),
    ("getMethods", "()[Ljava/lang/reflect/Method;", |a, c| get_methods(a, c, false)),
    ("getDeclaredMethods", "()[Ljava/lang/reflect/Method;", |a, c| get_methods(a, c, true)),
    ("getConstructor", "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;", |a, c| {
        get_constructor(a, c, false)
    }),
    ("getDeclaredConstructor", "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;", |a, c| {
        get_constructor(a, c, true)
    }),
    ("getConstructors", "()[Ljava/lang/reflect/Constructor;", |a, c| get_constructors(a, c, false)),
    ("getDeclaredConstructors", "()[Ljava/lang/reflect/Constructor;", |a, c| get_constructors(a, c, true)),
    ("getField", "(Ljava/lang/String;)Ljava/lang/reflect/Field;", |a, c| get_field(a, c, false)),
    ("getDeclaredField", "(Ljava/lang/String;)Ljava/lang/reflect/Field;", |a, c| get_field(a, c, true)),
    ("getFields", "()[Ljava/lang/reflect/Field;", |a, c| get_fields(a, c, false)),
    ("getDeclaredFields", "()[Ljava/lang/reflect/Field;", |a, c| get_fields(a, c, true)),
];

pub fn declare(b: &mut ClassBuilder) {
    for (name, desc, _) in METHODS {
        b.method(ACCESS_PUBLIC | ACCESS_NATIVE, name, desc);
    }
}

pub fn register(reg: &mut NativeRegistry) {
    for &(name, desc, body) in METHODS {
        reg.register(CLASS, name, desc, body);
    }
}

/// The classes a lookup searches: the receiver alone, or all it inherits from.
fn searched(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    declared: bool,
) -> Result<Vec<Arc<ClassEntry>>, JavaFault> {
    match class_ref::resolve(ctx, args, "Class member lookup")?.entry {
        Some(entry) if declared => Ok(vec![entry]),
        Some(entry) => {
            let mut all = ancestors(ctx, &entry)?;
            all.retain(|e| !(entry.is_interface && e.name == "java/lang/Object"));
            Ok(all)
        }
        None => Ok(Vec::new()),
    }
}

fn visible(flags: u16, declared: bool) -> bool {
    declared || flags & ACCESS_PUBLIC != 0
}

/// The names in the `Class[]` at `args[i]`; null means none.
fn parameter_names(ctx: &mut NativeCtx<'_>, args: &[Value], i: usize) -> Result<Vec<String>, JavaFault> {
    let Some(Value::Ref(array)) = args.get(i).filter(|v| !matches!(v, Value::Ref(JRef::NULL))) else {
        return Ok(Vec::new());
    };
    let mut names = Vec::new();
    for at in 0..ctx.machine().arr_len_of(*array)? {
        let class = ctx.machine().ref_slot(*array, at)?;
        names.push(class_name(ctx, &[Value::Ref(class)], "a parameter type")?);
    }
    Ok(names)
}

fn missing(ctx: &mut NativeCtx<'_>, args: &[Value], name: &str, parameters: &[String]) -> Outcome {
    let class = class_name(ctx, args, "Class")?;
    let shown: Vec<String> = parameters.iter().map(|n| display_name(n)).collect();
    let message = format!("{}.{name}({})", display_name(&class), shown.join(", "));
    throw_new(ctx, "java/lang/NoSuchMethodException", Some(&message))
}

fn parameter_prefix(parameters: &[String]) -> String {
    format!("({})", parameters.iter().map(|n| descriptor_of_class(n)).collect::<String>())
}

fn get_method(args: &[Value], ctx: &mut NativeCtx<'_>, declared: bool) -> Outcome {
    let name = arg_string(ctx, args, 1, "Class.getMethod")?;
    let parameters = parameter_names(ctx, args, 2)?;
    let prefix = parameter_prefix(&parameters);
    for owner in searched(ctx, args, declared)? {
        let found = owner.methods.iter().find(|m| {
            m.name == name
                && !name.starts_with('<')
                && m.descriptor.starts_with(&prefix)
                && visible(m.access_flags, declared)
        });
        if let Some(method) = found {
            return executable(ctx, &owner, method, METHOD).map(|m| Some(Value::Ref(m)));
        }
    }
    missing(ctx, args, &name, &parameters)
}

fn get_methods(args: &[Value], ctx: &mut NativeCtx<'_>, declared: bool) -> Outcome {
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut found = Vec::new();
    for owner in searched(ctx, args, declared)? {
        for method in &owner.methods {
            let key = (method.name.clone(), method.descriptor.clone());
            if method.name.starts_with('<') || !visible(method.access_flags, declared) || seen.contains(&key) {
                continue;
            }
            found.push(executable(ctx, &owner, method, METHOD)?);
            seen.push(key);
        }
    }
    array_of(ctx, METHOD, &found).map(Some)
}

fn get_constructor(args: &[Value], ctx: &mut NativeCtx<'_>, declared: bool) -> Outcome {
    let parameters = parameter_names(ctx, args, 1)?;
    let prefix = parameter_prefix(&parameters);
    for owner in searched(ctx, args, true)? {
        let found = owner.methods.iter().find(|m| {
            m.name == INIT && m.descriptor.starts_with(&prefix) && visible(m.access_flags, declared)
        });
        if let Some(constructor) = found {
            return executable(ctx, &owner, constructor, CONSTRUCTOR).map(|c| Some(Value::Ref(c)));
        }
    }
    missing(ctx, args, INIT, &parameters)
}

fn get_constructors(args: &[Value], ctx: &mut NativeCtx<'_>, declared: bool) -> Outcome {
    let mut found = Vec::new();
    for owner in searched(ctx, args, true)? {
        for method in owner.methods.iter().filter(|m| m.name == INIT && visible(m.access_flags, declared)) {
            found.push(executable(ctx, &owner, method, CONSTRUCTOR)?);
        }
    }
    array_of(ctx, CONSTRUCTOR, &found).map(Some)
}

fn executable(
    ctx: &mut NativeCtx<'_>,
    owner: &ClassEntry,
    method: &MethodData,
    kind: &'static str,
) -> Result<JRef, JavaFault> {
    let object = alloc(ctx, kind)?;
    set_member(ctx, object, kind, owner, &method.name, &method.descriptor, method.access_flags)?;
    let (parameters, returns) = method.descriptor[1..].split_once(')').unwrap_or_default();
    let names: Vec<String> =
        split_descriptors(parameters).into_iter().map(|d| name_of_descriptor(d).to_string()).collect();
    let parameters = class_array(ctx, owner.scope, &names)?;
    fset(ctx, object, ("parameterTypes", CLASSES_DESC), kind, parameters)?;
    let thrown = class_array(ctx, owner.scope, &declared_exceptions(owner, method))?;
    fset(ctx, object, ("exceptionTypes", CLASSES_DESC), kind, thrown)?;
    if kind == METHOD {
        let returns = class_ref::object_in(ctx, owner.scope, name_of_descriptor(returns))?;
        fset(ctx, object, ("returnType", CLASS_DESC), kind, Value::Ref(returns))?;
    }
    Ok(object)
}

fn declared_exceptions(owner: &ClassEntry, method: &MethodData) -> Vec<String> {
    let pool = owner.cf.constant_pool();
    owner
        .cf
        .method(&method.name, &method.descriptor)
        .into_iter()
        .flat_map(|m| m.attributes())
        .filter_map(|a| match a.value() {
            AttributeValue::Exceptions(thrown) => Some(thrown.classes()),
            _ => None,
        })
        .flatten()
        .filter_map(|&class| pool.class_name(class).map(str::to_string))
        .collect()
}

fn get_field(args: &[Value], ctx: &mut NativeCtx<'_>, declared: bool) -> Outcome {
    let name = arg_string(ctx, args, 1, "Class.getField")?;
    for owner in searched(ctx, args, declared)? {
        let found = field_rows(&owner, declared).into_iter().find(|f| f.name == name);
        if let Some(field) = found {
            return field_object(ctx, &owner, &field).map(|f| Some(Value::Ref(f)));
        }
    }
    throw_new(ctx, "java/lang/NoSuchFieldException", Some(&name))
}

fn get_fields(args: &[Value], ctx: &mut NativeCtx<'_>, declared: bool) -> Outcome {
    let mut found = Vec::new();
    for owner in searched(ctx, args, declared)? {
        for field in field_rows(&owner, declared) {
            found.push(field_object(ctx, &owner, &field)?);
        }
    }
    array_of(ctx, FIELD, &found).map(Some)
}

struct FieldRow {
    name: String,
    desc: String,
    flags: u16,
}

fn field_rows(owner: &ClassEntry, declared: bool) -> Vec<FieldRow> {
    let pool = owner.cf.constant_pool();
    owner
        .cf
        .fields()
        .iter()
        .filter(|f| visible(f.access_flags(), declared))
        .filter_map(|f| {
            Some(FieldRow {
                name: pool.utf8(f.name_index())?.to_string(),
                desc: pool.utf8(f.descriptor_index())?.to_string(),
                flags: f.access_flags(),
            })
        })
        .collect()
}

fn field_object(ctx: &mut NativeCtx<'_>, owner: &ClassEntry, field: &FieldRow) -> Result<JRef, JavaFault> {
    let object = alloc(ctx, FIELD)?;
    set_member(ctx, object, FIELD, owner, &field.name, &field.desc, field.flags)?;
    let ty = class_ref::object_in(ctx, owner.scope, name_of_descriptor(&field.desc))?;
    fset(ctx, object, ("type", CLASS_DESC), FIELD, Value::Ref(ty))?;
    Ok(object)
}

fn set_member(
    ctx: &mut NativeCtx<'_>,
    object: JRef,
    kind: &'static str,
    owner: &ClassEntry,
    name: &str,
    desc: &str,
    flags: u16,
) -> Result<(), JavaFault> {
    let class = ctx.machine().class_object_pub_in(owner.scope, &owner.name)?;
    let name = ctx.intern_string(name)?;
    let desc = ctx.intern_string(desc)?;
    fset(ctx, object, ("clazz", CLASS_DESC), kind, Value::Ref(class))?;
    fset(ctx, object, ("name", STRING_DESC), kind, Value::Ref(name))?;
    fset(ctx, object, ("descriptor", STRING_DESC), kind, Value::Ref(desc))?;
    fset(ctx, object, ("modifiers", "I"), kind, Value::Int(i32::from(flags)))
}
