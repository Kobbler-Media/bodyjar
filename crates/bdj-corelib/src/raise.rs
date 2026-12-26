//! Throwing from natives, and calling back into Java from them.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Thrown, Value, VmError};

/// Throw a new `class` from a native; for the classes `JavaFault` has no
/// variant for.
pub fn throw_new(
    ctx: &mut NativeCtx<'_>,
    class: &str,
    message: Option<&str>,
) -> Result<Option<Value>, JavaFault> {
    ctx.load_class(class)?;
    let Value::Ref(obj) = ctx.machine().materialize_throwable(class, message) else {
        return Err(JavaFault::NoClassDefFoundError { name: class.to_string() });
    };
    Err(thrown(class, obj))
}

/// What a native returns to throw an existing `Throwable`.
pub fn thrown(class: &str, obj: JRef) -> JavaFault {
    JavaFault::Thrown(Box::new(Thrown {
        class_name: class.to_string(),
        obj: Some(obj),
        trace: Vec::new(),
    }))
}

/// `None` for a void method: the VM reports one as this fault.
pub fn returned(result: Result<Value, VmError>) -> Result<Option<Value>, VmError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(VmError::Java(JavaFault::IncompatibleClassChangeError { what }))
            if what.ends_with("returned void") =>
        {
            Ok(None)
        }
        Err(e) => Err(e),
    }
}
