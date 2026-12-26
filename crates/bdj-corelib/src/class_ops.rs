//! `java/lang/Class`: instantiation and subtype tests.

use std::sync::Arc;

use bdj_classfile::attribute::AttributeValue;
use bdj_vm::mem::{objmodel, JRef};
use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::{find_declared_method, ClassEntry, ScopeId};
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::class::{class_name, display_name, is_primitive_name, CLASS};
use crate::class_ref::{self, ClassRef};
use crate::emitter::{ClassBuilder, ACCESS_NATIVE, ACCESS_PUBLIC};
use crate::hierarchy::ancestors;
use crate::io::arg_string;
use crate::raise::{returned, throw_new};
use crate::string::Outcome;


type Body = fn(&[Value], &mut NativeCtx<'_>) -> Outcome;

const METHODS: &[(&str, &str, Body)] = &[
    ("newInstance", "()Ljava/lang/Object;", new_instance),
    ("isInstance", "(Ljava/lang/Object;)Z", is_instance),
    ("isAssignableFrom", "(Ljava/lang/Class;)Z", is_assignable_from),
    ("getInterfaces", "()[Ljava/lang/Class;", get_interfaces),
    ("getComponentType", "()Ljava/lang/Class;", get_component_type),
    ("getModifiers", "()I", get_modifiers),
    ("getDeclaringClass", "()Ljava/lang/Class;", get_declaring_class),
    ("getDeclaredClasses", "()[Ljava/lang/Class;", get_declared_classes),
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
    reg.register("java/lang/ClassExt", "primitive", "(Ljava/lang/String;)Ljava/lang/Class;", |args, ctx| {
        let name = arg_string(ctx, args, 0, "ClassExt.primitive")?;
        ctx.class_object(&name).map(|c| Some(Value::Ref(c)))
    });
}

fn flag(yes: bool) -> Outcome {
    Ok(Some(Value::Int(i32::from(yes))))
}

fn new_instance(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let ClassRef { name, entry, .. } = class_ref::resolve(ctx, args, "Class.newInstance")?;
    let usable = entry.filter(|e| {
        !e.is_interface && !e.is_abstract && find_declared_method(e, "<init>", "()V").is_some()
    });
    let Some(entry) = usable else {
        return throw_new(ctx, "java/lang/InstantiationException", Some(&display_name(&name)));
    };
    if name == bdj_vm::objects::STR_CLASS_NAME {
        return ctx.new_string("").map(|s| Some(Value::Ref(s)));
    }
    let layout = ctx.instance_layout(&entry)?;
    let obj = ctx.machine().alloc_instance_obj(&entry, &layout)?;
    match returned(ctx.call_method_ex(obj, "<init>", "()V", &[])) {
        Ok(_) => Ok(Some(Value::Ref(obj))),
        Err(e) => Err(e.into()),
    }
}

/// Whether a value of type `from`, a type of `scope`, fits a variable of type `to`; both are
/// class names or array descriptors.
fn assignable(
    ctx: &mut NativeCtx<'_>,
    scope: ScopeId,
    from: &str,
    entry: Option<Arc<ClassEntry>>,
    to: &str,
) -> Result<bool, JavaFault> {
    if from == to {
        return Ok(true);
    }
    if is_primitive_name(from) || is_primitive_name(to) {
        return Ok(false);
    }
    if let Some(element) = from.strip_prefix('[') {
        let Some(target) = to.strip_prefix('[') else {
            return Ok(matches!(to, "java/lang/Object" | "java/lang/Cloneable" | "java/io/Serializable"));
        };
        return match (reference_name(element), reference_name(target)) {
            (Some(element), Some(target)) => assignable(ctx, scope, element, None, target),
            _ => Ok(false),
        };
    }
    if to.starts_with('[') {
        return Ok(false);
    }
    let entry = match entry {
        Some(entry) => entry,
        None => class_ref::load_in(ctx, scope, from)?,
    };
    if to == "java/lang/Object" {
        return Ok(true);
    }
    Ok(ancestors(ctx, &entry)?.iter().any(|e| e.name == to))
}

/// The class name or array descriptor in a field descriptor, or `None` for
/// a primitive.
pub fn reference_name(desc: &str) -> Option<&str> {
    if desc.starts_with('[') {
        return Some(desc);
    }
    desc.strip_prefix('L')?.strip_suffix(';')
}

fn is_instance(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let to = class_name(ctx, args, "Class.isInstance")?;
    match args.get(1) {
        Some(Value::Ref(obj)) if !obj.is_null() => flag(instance_of(ctx, *obj, &to)?),
        _ => flag(false),
    }
}

pub fn instance_of(ctx: &mut NativeCtx<'_>, obj: JRef, to: &str) -> Result<bool, JavaFault> {
    let from = ctx.machine().runtime_type_name(obj)?;
    let entry = if ctx.machine().is_instance_obj(obj) { Some(ctx.runtime_class(obj)?) } else { None };
    let machine = ctx.machine();
    let scope = machine.obj_class_id(obj).ok().and_then(|id| machine.class_scope(id)).unwrap_or(ScopeId::ROOT);
    assignable(ctx, scope, &from, entry, to)
}

fn is_assignable_from(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let to = class_name(ctx, args, "Class.isAssignableFrom")?;
    if matches!(args.get(1), Some(Value::Ref(JRef::NULL))) {
        return Err(JavaFault::NullPointerException);
    }
    let from = class_ref::resolve(ctx, args.get(1..).unwrap_or(&[]), "Class.isAssignableFrom")?;
    flag(assignable(ctx, from.scope, &from.name, from.entry, &to)?)
}

pub fn array_of(ctx: &mut NativeCtx<'_>, element: &str, items: &[JRef]) -> Result<Value, JavaFault> {
    let machine = ctx.machine();
    let array_id = machine.class_id(&format!("[L{element};"));
    let element_id = machine.class_id(element);
    let array =
        objmodel::alloc_ref_array(machine.memory_mut(), array_id, element_id, items.len() as i32)
            .map_err(bdj_vm::objects::heap_fault)?;
    for (i, item) in items.iter().enumerate() {
        machine.set_ref_slot(array, i as u32, *item)?;
    }
    Ok(Value::Ref(array))
}

/// The `Class[]` for internal names seen from `scope`.
pub fn class_array(ctx: &mut NativeCtx<'_>, scope: ScopeId, names: &[String]) -> Result<Value, JavaFault> {
    let mut classes = Vec::with_capacity(names.len());
    for name in names {
        classes.push(class_ref::object_in(ctx, scope, name)?);
    }
    array_of(ctx, CLASS, &classes)
}

fn get_interfaces(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let class = class_ref::resolve(ctx, args, "Class.getInterfaces")?;
    let names = match &class.entry {
        Some(entry) => entry.interface_names.clone(),
        None if class.name.starts_with('[') => {
            vec!["java/lang/Cloneable".to_string(), "java/io/Serializable".to_string()]
        }
        None => Vec::new(),
    };
    class_array(ctx, class.scope, &names).map(Some)
}

pub fn name_of_descriptor(desc: &str) -> &str {
    match desc {
        "Z" => "boolean",
        "B" => "byte",
        "C" => "char",
        "S" => "short",
        "I" => "int",
        "J" => "long",
        "F" => "float",
        "D" => "double",
        "V" => "void",
        _ => reference_name(desc).unwrap_or(desc),
    }
}

pub fn descriptor_of_class(name: &str) -> String {
    match name {
        "boolean" => "Z".to_string(),
        "byte" => "B".to_string(),
        "char" => "C".to_string(),
        "short" => "S".to_string(),
        "int" => "I".to_string(),
        "long" => "J".to_string(),
        "float" => "F".to_string(),
        "double" => "D".to_string(),
        "void" => "V".to_string(),
        array if array.starts_with('[') => array.to_string(),
        class => format!("L{class};"),
    }
}

fn get_component_type(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let class = class_ref::resolve(ctx, args, "Class.getComponentType")?;
    let component = match class.name.strip_prefix('[') {
        Some(element) => class_ref::object_in(ctx, class.scope, name_of_descriptor(element))?,
        None => JRef::NULL,
    };
    Ok(Some(Value::Ref(component)))
}

fn get_modifiers(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    const ACC_SUPER: i32 = 0x20;
    const ACCESS: i32 = 0x7;
    const PUBLIC: i32 = 0x1;
    const FINAL_ABSTRACT: i32 = 0x410;
    let class = class_ref::resolve(ctx, args, "Class.getModifiers")?;
    let element = class.name.trim_start_matches('[');
    if element.len() < class.name.len() {
        // An array is as accessible as what it holds.
        let access = match element.strip_prefix('L').and_then(|n| n.strip_suffix(';')) {
            Some(name) => match get_modifiers(&[Value::Ref(class_ref::object_in(ctx, class.scope, name)?)], ctx)? {
                Some(Value::Int(m)) => m & ACCESS,
                _ => PUBLIC,
            },
            None => PUBLIC,
        };
        return Ok(Some(Value::Int(access | FINAL_ABSTRACT)));
    }
    let modifiers = class.entry.map_or(PUBLIC | FINAL_ABSTRACT, |e| {
        let own = nesting(&e).into_iter().find(|n| n.inner == e.name);
        let flags = own.map_or(e.cf.access_flags().bits(), |n| n.flags);
        i32::from(flags) & !ACC_SUPER
    });
    Ok(Some(Value::Int(modifiers)))
}

struct Nested {
    inner: String,
    /// None for a local or anonymous class.
    outer: Option<String>,
    flags: u16,
}

/// The rows of the `InnerClasses` attribute.
fn nesting(class: &ClassEntry) -> Vec<Nested> {
    let pool = class.cf.constant_pool();
    class
        .cf
        .attributes()
        .iter()
        .filter_map(|a| match a.value() {
            AttributeValue::InnerClasses(rows) => Some(rows),
            _ => None,
        })
        .flatten()
        .filter_map(|row| {
            Some(Nested {
                inner: pool.class_name(row.inner_class_info_index())?.to_string(),
                outer: pool.class_name(row.outer_class_info_index()).map(str::to_string),
                flags: row.inner_class_access_flags(),
            })
        })
        .collect()
}

fn get_declaring_class(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let class = class_ref::resolve(ctx, args, "Class.getDeclaringClass")?;
    let outer = class
        .entry
        .and_then(|e| nesting(&e).into_iter().find(|n| n.inner == e.name))
        .and_then(|n| n.outer);
    let outer = match outer {
        Some(name) => class_ref::object_in(ctx, class.scope, &name)?,
        None => JRef::NULL,
    };
    Ok(Some(Value::Ref(outer)))
}

fn get_declared_classes(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let class = class_ref::resolve(ctx, args, "Class.getDeclaredClasses")?;
    let inner: Vec<String> = class.entry.iter().flat_map(|e| nesting(e)).filter(|n| n.outer.as_ref() == Some(&class.name)).map(|n| n.inner).collect();
    class_array(ctx, class.scope, &inner).map(Some)
}
