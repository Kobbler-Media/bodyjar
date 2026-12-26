//! What a `java/lang/Class` object stands for, across class-loading scopes.

use std::sync::Arc;

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::{ClassEntry, ScopeId};
use bdj_vm::{JavaFault, Value};

use crate::class::{class_name, is_primitive_name};
use crate::class_ops::reference_name;

pub struct ClassRef {
    /// The internal name, array descriptor or primitive name.
    pub name: String,
    /// Where names in its declaration resolve.
    pub scope: ScopeId,
    /// The loaded class, unless it is an array or a primitive.
    pub entry: Option<Arc<ClassEntry>>,
}

/// The class a name's lookups depend on: itself, or an array's element.
fn element(name: &str) -> Option<&str> {
    let inner = name.trim_start_matches('[');
    if inner.len() == name.len() {
        (!is_primitive_name(name)).then_some(name)
    } else {
        reference_name(inner)
    }
}

/// Load `name` as code in `scope` would see it.
pub fn load_in(ctx: &mut NativeCtx<'_>, scope: ScopeId, name: &str) -> Result<Arc<ClassEntry>, JavaFault> {
    ctx.machine().load_class_in(scope, name).map_err(JavaFault::from)
}

/// The class object for a name seen from `scope`: the defining scope's own.
pub fn object_in(ctx: &mut NativeCtx<'_>, scope: ScopeId, name: &str) -> Result<JRef, JavaFault> {
    let home = match element(name) {
        Some(element) if scope != ScopeId::ROOT => load_in(ctx, scope, element)?.scope,
        _ => ScopeId::ROOT,
    };
    ctx.machine().class_object_pub_in(home, name)
}

/// The class that the class object `args[0]` stands for.
pub fn resolve(ctx: &mut NativeCtx<'_>, args: &[Value], what: &str) -> Result<ClassRef, JavaFault> {
    let name = class_name(ctx, args, what)?;
    let Some(Value::Ref(object)) = args.first().cloned() else {
        return Err(JavaFault::NullPointerException);
    };
    let Some(wanted) = element(&name).map(str::to_string) else {
        return Ok(ClassRef { name, scope: ScopeId::ROOT, entry: None });
    };
    let scope = ctx.machine().class_obj_ref(object).map_or(ScopeId::ROOT, |(scope, _)| scope);
    let entry = if wanted == name { Some(load_in(ctx, scope, &name)?) } else { None };
    Ok(ClassRef { scope: entry.as_ref().map_or(scope, |e| e.scope), name, entry })
}

pub fn initialize(ctx: &mut NativeCtx<'_>, class: &ClassEntry) -> Result<(), JavaFault> {
    ctx.in_scope(class.scope).ensure_class_initialized(&class.name)
}
