//! What `java.lang.ref.Reference` needs to hold an object without keeping it.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{NativeRegistry, Value};

use crate::io::arg_int;
use crate::string::Outcome;

const REFERENCE: &str = "java/lang/ref/Reference";

pub fn register(reg: &mut NativeRegistry) {
    reg.register(REFERENCE, "handleOf", "(Ljava/lang/Object;)I", |args, _| match args.first() {
        Some(Value::Ref(object)) => Ok(Some(Value::Int(object.0 as i32))),
        _ => Ok(Some(Value::Int(0))),
    });
    reg.register(REFERENCE, "resolve", "(II)Ljava/lang/Object;", resolve);
}

fn resolve(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    let object = JRef(arg_int(args, 0, "Reference.resolve")? as u32);
    let identity = arg_int(args, 1, "Reference.resolve")?;
    let alive = !object.is_null()
        && ctx.machine().memory().resolve(object).is_ok()
        && ctx.identity_hash(object) == identity;
    Ok(Some(Value::Ref(if alive { object } else { JRef::NULL })))
}
