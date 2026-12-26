//! The natives of `java.lang.ClassLoader`. Each loader owns one of the machine's class scopes.

use std::sync::Arc;

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{JavaFault, Machine, NativeRegistry, Value, VmError};

use crate::io::{arg_int, arg_string, byte_array, bytes_of};
use crate::raise::throw_new;

const LOADER: &str = "java/lang/ClassLoader";

type Outcome = Result<Option<Value>, JavaFault>;

/// An embedding with applications replaces `applicationScope`.
pub fn register(reg: &mut NativeRegistry) {
    reg.register(LOADER, "open", "(I)I", |args, ctx| {
        let parent = scope_arg(args, "ClassLoader.open")?;
        Ok(Some(Value::Int(ctx.machine().open_scope(parent).0 as i32)))
    });
    reg.register(LOADER, "bind", "(ILjava/lang/ClassLoader;)V", |args, ctx| {
        let scope = scope_arg(args, "ClassLoader.bind")?;
        if let Some(Value::Ref(loader)) = args.get(1) {
            ctx.machine().set_scope_loader(scope, *loader);
        }
        Ok(None)
    });
    reg.register(LOADER, "bound", "(I)Ljava/lang/ClassLoader;", |args, ctx| {
        let scope = scope_arg(args, "ClassLoader.bound")?;
        Ok(Some(Value::Ref(ctx.machine().scope_loader(scope).unwrap_or(JRef::NULL))))
    });
    reg.register(LOADER, "serve", "(I)V", |args, ctx| {
        let scope = scope_arg(args, "ClassLoader.serve")?;
        ctx.machine().set_scope_finder(scope, Arc::new(move |machine, name| ask(machine, scope, name)));
        Ok(None)
    });
    reg.register(LOADER, "applicationScope", "()I", |_, _| Ok(Some(Value::Int(0))));
    reg.register(LOADER, "find", "(ILjava/lang/String;)Ljava/lang/Class;", find);
    reg.register(LOADER, "define", "(ILjava/lang/String;[BII)Ljava/lang/Class;", define);
    reg.register(LOADER, "scopeOf", "(Ljava/lang/Class;)I", |args, ctx| {
        Ok(Some(Value::Int(class_ref(args, ctx).map_or(0, |(scope, _)| scope.0 as i32))))
    });
    reg.register("java/lang/ClassExt", "initialize", "(Ljava/lang/Class;)V", |args, ctx| {
        if let Some((scope, name)) = class_ref(args, ctx) {
            if !name.starts_with('[') && !crate::class::is_primitive_name(&name) {
                ctx.in_scope(scope).ensure_class_initialized(&name)?;
            }
        }
        Ok(None)
    });
}

/// Have the scope's loader define a class.
fn ask(machine: &mut Machine, scope: ScopeId, name: &str) -> Result<Option<Vec<u8>>, JavaFault> {
    let Some(loader) = machine.scope_loader(scope) else { return Ok(None) };
    let wanted = machine.new_string_obj(&name.replace('/', "."))?;
    match machine.call_method(loader, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[Value::Ref(wanted)]) {
        Ok(_) => Ok(None),
        Err(VmError::Thrown(t)) if t.class_name == "java/lang/ClassNotFoundException" => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn class_ref(args: &[Value], ctx: &mut NativeCtx<'_>) -> Option<(ScopeId, String)> {
    match args.first() {
        Some(Value::Ref(class)) => ctx.machine().class_obj_ref(*class),
        _ => None,
    }
}

fn scope_arg(args: &[Value], what: &str) -> Result<ScopeId, JavaFault> {
    Ok(ScopeId(arg_int(args, 0, what)? as u32))
}

fn find(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let scope = scope_arg(args, "ClassLoader.find")?;
    let name = arg_string(ctx, args, 1, "ClassLoader.find")?.replace('.', "/");
    if name.starts_with('[') {
        return Ok(Some(Value::Ref(ctx.machine().class_object_pub_in(scope, &name)?)));
    }
    match ctx.machine().load_class_in(scope, &name).map_err(JavaFault::from) {
        Ok(class) => Ok(Some(Value::Ref(ctx.machine().class_object_pub_in(class.scope, &name)?))),
        Err(JavaFault::NoClassDefFoundError { name: missing }) if missing == name => Ok(Some(Value::Ref(JRef::NULL))),
        Err(e) => Err(e),
    }
}

fn define(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let what = "ClassLoader.defineClass";
    let scope = scope_arg(args, what)?;
    let array = byte_array(ctx, args, 2, what)?;
    let data = bytes_of(ctx, array, arg_int(args, 3, what)?, arg_int(args, 4, what)?)?;
    let name = match args.get(1) {
        Some(Value::Ref(r)) if !r.is_null() => Some(arg_string(ctx, args, 1, what)?.replace('.', "/")),
        _ => None,
    };
    match ctx.machine().define_class_in(scope, name.as_deref(), &data).map_err(JavaFault::from) {
        Ok(class) => Ok(Some(Value::Ref(ctx.machine().class_object_pub_in(scope, &class.name)?))),
        Err(JavaFault::IncompatibleClassChangeError { what }) => throw_new(ctx, "java/lang/LinkageError", Some(&what)),
        Err(e) => Err(e),
    }
}
