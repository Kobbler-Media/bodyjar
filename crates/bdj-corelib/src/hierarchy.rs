//! Walks over a class's supertypes, each resolved in its own loading scope.

use std::sync::Arc;

use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::ClassEntry;
use bdj_vm::JavaFault;

fn load(ctx: &mut NativeCtx<'_>, from: &ClassEntry, name: &str) -> Result<Arc<ClassEntry>, JavaFault> {
    ctx.machine().load_class_in(from.scope, name).map_err(JavaFault::from)
}

/// The class, then its superclasses, then every interface they implement.
pub fn ancestors(
    ctx: &mut NativeCtx<'_>,
    klass: &Arc<ClassEntry>,
) -> Result<Vec<Arc<ClassEntry>>, JavaFault> {
    let mut out = vec![Arc::clone(klass)];
    let mut current = Arc::clone(klass);
    while let Some(name) = current.super_name.clone() {
        if out.iter().any(|e| e.name == name) {
            break;
        }
        current = load(ctx, &current, &name)?;
        out.push(Arc::clone(&current));
    }
    let mut next = 0;
    while next < out.len() {
        let entry = Arc::clone(&out[next]);
        for name in &entry.interface_names {
            if !out.iter().any(|e| e.name == *name) {
                out.push(load(ctx, &entry, name)?);
            }
        }
        next += 1;
    }
    Ok(out)
}
