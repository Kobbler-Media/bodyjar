//! `java/lang/Class`. The machine keeps one class object per name, so `==` works however the object
//! was reached. Instantiation and subtype tests are in [`crate::class_ops`], member lookup in
//! [`crate::members`].


use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::class_ref;
use crate::raise::throw_new;
use crate::emitter::{
    ClassBuilder,
    ACCESS_FINAL,
    ACCESS_NATIVE,
    ACCESS_PUBLIC,
    ACCESS_STATIC,
};

pub const CLASS: &str = "java/lang/Class";

const PRIMITIVES: &[&str] = &[
    "boolean",
    "char",
    "byte",
    "short",
    "int",
    "long",
    "float",
    "double",
    "void",
];

pub(crate) fn is_primitive_name(name: &str) -> bool {
    PRIMITIVES.contains(&name)
}

const METHODS: &[(&str, &str, bool)] = &[
    ("getName", "()Ljava/lang/String;", false),
    ("toString", "()Ljava/lang/String;", false),
    ("isArray", "()Z", false),
    ("isInterface", "()Z", false),
    ("isPrimitive", "()Z", false),
    ("getSuperclass", "()Ljava/lang/Class;", false),
    ("forName", "(Ljava/lang/String;)Ljava/lang/Class;", true),
];

pub fn class_bytes() -> Vec<u8> {
    let mut b = ClassBuilder::new();
    for &(name, desc, statics) in METHODS {
        let access =
            ACCESS_PUBLIC | ACCESS_NATIVE | if statics { ACCESS_STATIC } else { 0 };
        b.method(access, name, desc);
    }
    crate::class_ops::declare(&mut b);
    crate::members::declare(&mut b);
    crate::delegates::declare(&mut b, CLASS);
    b.build_with_interfaces(
        CLASS,
        Some("java/lang/Object"),
        ACCESS_PUBLIC | ACCESS_FINAL,
        &["java/io/Serializable"],
    )
}

/// Includes `Object.getClass`.
pub fn register(reg: &mut NativeRegistry) {
    crate::class_ops::register(reg);
    crate::members::register(reg);
    reg.register(CLASS, "getName", "()Ljava/lang/String;", get_name);
    reg.register(CLASS, "toString", "()Ljava/lang/String;", to_string);
    reg.register(CLASS, "isArray", "()Z", is_array);
    reg.register(CLASS, "isInterface", "()Z", is_interface);
    reg.register(CLASS, "isPrimitive", "()Z", is_primitive);
    reg.register(CLASS, "getSuperclass", "()Ljava/lang/Class;", get_superclass);
    reg.register(CLASS, "forName", "(Ljava/lang/String;)Ljava/lang/Class;", for_name);
    reg.register("java/lang/Object", "getClass", "()Ljava/lang/Class;", object_get_class);
}

pub(crate) fn class_name(ctx: &mut NativeCtx<'_>, args: &[Value], what: &str) -> Result<String, JavaFault> {
    match args.first() {
        Some(Value::Ref(obj)) if ctx.machine().is_class_obj(*obj) => {
            // The runtime type of a class object is `java/lang/Class`, so ask for the name it
            // stands for.
            ctx.machine()
                .class_obj_name(*obj)
                .ok_or_else(|| {
                    JavaFault::IncompatibleClassChangeError {
                        what: format!("{what}: class object lost its name"),
                    }
                })
        }
        Some(Value::Ref(other)) => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: expected a java/lang/Class, got {other:?}"),
        }),
        other => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("{what}: expected a java/lang/Class receiver, got {other:?}"),
        }),
    }
}

/// The name `Class.getName` returns: dots for slashes, and arrays keep their descriptor form.
pub(crate) fn display_name(name: &str) -> String {
    if let Some(rest) = name.strip_prefix('[') {
        format!("[{}", rest.replace('/', "."))
    } else {
        name.replace('/', ".")
    }
}

fn get_name(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let name = class_name(ctx, args, "Class.getName")?;
    let disp = display_name(&name);
    Ok(Some(Value::Ref(_new_string(ctx, &disp)?)))
}

fn to_string(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let name = class_name(ctx, args, "Class.toString")?;
    // Java prints a primitive without the `class` prefix.
    let s = if PRIMITIVES.contains(&name.as_str()) {
        name.clone()
    } else {
        let interface = class_ref::resolve(ctx, args, "Class.toString")
            .is_ok_and(|c| c.entry.is_some_and(|e| e.is_interface));
        let kind = if interface {
            "interface"
        } else {
            "class"
        };
        format!("{kind} {}", display_name(&name))
    };
    Ok(Some(Value::Ref(_new_string(ctx, &s)?)))
}

fn is_array(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let name = class_name(ctx, args, "Class.isArray")?;
    Ok(Some(Value::Int(name.starts_with('[') as i32)))
}

fn is_interface(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let class = class_ref::resolve(ctx, args, "Class.isInterface")?;
    Ok(Some(Value::Int(i32::from(class.entry.is_some_and(|e| e.is_interface)))))
}

fn is_primitive(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let name = class_name(ctx, args, "Class.isPrimitive")?;
    Ok(Some(Value::Int(PRIMITIVES.contains(&name.as_str()) as i32)))
}

fn get_superclass(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let class = class_ref::resolve(ctx, args, "Class.getSuperclass")?;
    let name = match &class.entry {
        Some(entry) if entry.is_interface => None,
        Some(entry) => entry.super_name.clone(),
        None => class.name.starts_with('[').then(|| "java/lang/Object".to_string()),
    };
    let superclass = match name {
        Some(name) => class_ref::object_in(ctx, class.scope, &name)?,
        None => JRef::NULL,
    };
    Ok(Some(Value::Ref(superclass)))
}

fn for_name_arg(ctx: &mut NativeCtx<'_>, args: &[Value]) -> Result<String, JavaFault> {
    match args.first() {
        Some(Value::Ref(obj)) if crate::collections::is_str(ctx, *obj) => {
            Ok(bdj_vm::objects::str_from_utf16(&crate::collections::str_units(
                ctx, *obj,
            )))
        }
        other => Err(JavaFault::IncompatibleClassChangeError {
            what: format!("Class.forName: expected a String argument, got {other:?}"),
        }),
    }
}

fn for_name(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let dotted = for_name_arg(ctx, args)?;
    let internal = if let Some(rest) = dotted.strip_prefix('[') {
        format!("[{}", rest.replace('.', "/"))
    } else {
        dotted.replace('.', "/")
    };
    // Arrays and primitives have class objects without being loaded.
    if !internal.starts_with('[') && !is_primitive_name(&internal) {
        match ctx.load_class(&internal) {
            Err(JavaFault::NoClassDefFoundError { name }) if name == internal => {
                return throw_new(ctx, "java/lang/ClassNotFoundException", Some(&dotted));
            }
            loaded => {
                let loaded = loaded?;
                class_ref::initialize(ctx, &loaded)?
            }
        }
    }
    let obj = ctx.class_object(&internal)?;
    Ok(Some(Value::Ref(obj)))
}

fn runtime_class_name(ctx: &mut NativeCtx<'_>, args: &[Value]) -> Result<String, JavaFault> {
    let recv = match args.first() {
        Some(Value::Ref(obj)) => *obj,
        other => {
            return Err(JavaFault::IncompatibleClassChangeError {
                what: format!("Object.getClass: expected a receiver, got {other:?}"),
            })
        }
    };
    ctx.machine().runtime_type_name(recv)
}

fn object_get_class(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let name = runtime_class_name(ctx, args)?;
    let obj = ctx.class_object(&name)?;
    Ok(Some(Value::Ref(obj)))
}

fn _new_string(ctx: &mut NativeCtx<'_>, s: &str) -> Result<JRef, JavaFault> {
    ctx.new_string(s)
}