//! What `java.io`'s object streams need that reflection does not offer.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::class_ref;
use crate::string::Outcome;
use crate::synthesis::call_exact;

const DESCRIPTOR: &str = "java/io/ObjectStreamClass";

pub fn register(reg: &mut NativeRegistry) {
    reg.register(DESCRIPTOR, "allocate", "(Ljava/lang/Class;)Ljava/lang/Object;", allocate);
    reg.register(DESCRIPTOR, "construct", "(Ljava/lang/Class;Ljava/lang/Object;)V", construct);
    reg.register("java/io/DefaultSuid", "hasStaticInitializer", "(Ljava/lang/Class;)Z", |args, ctx| {
        let class = class_ref::resolve(ctx, args, "hasStaticInitializer")?;
        let has = class.entry.is_some_and(|c| c.methods.iter().any(|m| m.name == "<clinit>"));
        Ok(Some(Value::Int(i32::from(has))))
    });
}

/// An object no constructor has seen.
fn allocate(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let class = class_ref::resolve(ctx, args, "ObjectStreamClass.allocate")?;
    let entry = class.entry.ok_or(JavaFault::InstantiationError { what: class.name })?;
    class_ref::initialize(ctx, &entry)?;
    let layout = ctx.instance_layout(&entry)?;
    ctx.machine().alloc_instance_obj(&entry, &layout).map(|o| Some(Value::Ref(o)))
}

fn construct(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let class = class_ref::resolve(ctx, args, "ObjectStreamClass.construct")?;
    let object = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    match call_exact(ctx, class.scope, &class.name, "<init>", "()V", &[object]) {
        Ok(_) => Ok(None),
        Err(e) => Err(e.into()),
    }
}
