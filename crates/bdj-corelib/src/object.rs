//! `java/lang/Object`. `bdj-vm` registers its monitor, identity and `toString` natives, and
//! `class.rs` registers `getClass`.

use bdj_vm::mem::{objmodel, JRef};
use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::ScopeId;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::emitter::{ClassBuilder, CodeBody, ACCESS_NATIVE, ACCESS_PROTECTED, ACCESS_PUBLIC};
use crate::raise::throw_new;

pub const OBJECT: &str = "java/lang/Object";

const CLONE_DESC: &str = "()Ljava/lang/Object;";

pub fn class_bytes() -> Vec<u8> {
    const RETURN: u8 = 0xb1;
    let mut b = ClassBuilder::new();
    b.method_with_code(ACCESS_PUBLIC, "<init>", "()V", CodeBody::new(vec![RETURN], 0, 1));
    b.method_with_code(ACCESS_PROTECTED, "finalize", "()V", CodeBody::new(vec![RETURN], 0, 1));
    b.method(ACCESS_PROTECTED | ACCESS_NATIVE, "clone", CLONE_DESC);
    for (name, desc) in [
        ("wait", "()V"),
        ("wait", "(J)V"),
        ("wait", "(JI)V"),
        ("notify", "()V"),
        ("notifyAll", "()V"),
        ("getClass", "()Ljava/lang/Class;"),
        ("hashCode", "()I"),
        ("equals", "(Ljava/lang/Object;)Z"),
        ("toString", "()Ljava/lang/String;"),
    ] {
        b.method(ACCESS_PUBLIC | ACCESS_NATIVE, name, desc);
    }
    b.build(OBJECT, None, ACCESS_PUBLIC)
}

/// Register `clone` and the helper behind `java/util/Shallow`.
pub fn register(reg: &mut NativeRegistry) {
    reg.register(OBJECT, "clone", CLONE_DESC, object_clone);
    reg.register("java/util/Shallow", "copy", "(Ljava/lang/Object;)Ljava/lang/Object;", |args, ctx| {
        match args.first() {
            Some(Value::Ref(obj)) if !obj.is_null() => shallow_copy(ctx, *obj).map(|r| Some(Value::Ref(r))),
            _ => Err(JavaFault::NullPointerException),
        }
    });
}

fn object_clone(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let Some(Value::Ref(recv)) = args.first().cloned() else {
        return Err(JavaFault::NullPointerException);
    };
    if ctx.machine().is_instance_obj(recv) && !is_cloneable(ctx, recv)? {
        let name = ctx.dotted_type_name(recv);
        return throw_new(ctx, "java/lang/CloneNotSupportedException", Some(&name));
    }
    shallow_copy(ctx, recv).map(|r| Some(Value::Ref(r)))
}

/// Walks the loaded entries rather than asking by name, so an application
/// class resolves in its own scope.
fn is_cloneable(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<bool, JavaFault> {
    let klass = ctx.runtime_class(recv)?;
    crate::hierarchy::ancestors(ctx, &klass)
        .map(|all| all.iter().any(|entry| entry.name == "java/lang/Cloneable"))
}

/// A new object of the receiver's class with the same fields or elements.
pub fn shallow_copy(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<JRef, JavaFault> {
    let machine = ctx.machine();
    if machine.is_prim_arr_obj(recv) || machine.is_ref_arr_obj(recv) {
        return copy_array(ctx, recv);
    }
    if !machine.is_instance_obj(recv) {
        return Err(JavaFault::IncompatibleClassChangeError {
            what: "clone of a String or Class object".to_string(),
        });
    }
    let klass = ctx.runtime_class(recv)?;
    let layout = ctx.instance_layout(&klass)?;
    let machine = ctx.machine();
    let copy = machine.alloc_instance_obj(&klass, &layout)?;
    for (field, &offset) in layout.fields.iter().zip(&layout.offsets) {
        let value = machine.field_get(recv, offset, &field.descriptor)?;
        machine.field_set(copy, offset, &field.descriptor, value)?;
    }
    Ok(copy)
}

fn copy_array(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<JRef, JavaFault> {
    let machine = ctx.machine();
    let len = machine.arr_len_of(recv)? as i32;
    let class_id = machine.obj_class_id(recv)?;
    if machine.is_prim_arr_obj(recv) {
        let words = machine.prim_words(recv, 0, len)?;
        let copy = objmodel::alloc_prim_array(machine.memory_mut(), class_id, len)
            .map_err(bdj_vm::objects::heap_fault)?;
        machine.set_prim_words(copy, 0, &words)?;
        return Ok(copy);
    }
    let copy = array_like(ctx, recv, len)?;
    let machine = ctx.machine();
    machine.copy_ref_slots(recv, 0, copy, 0, len as u32)?;
    Ok(copy)
}

/// A new reference array of `like`'s class.
pub fn array_like(ctx: &mut NativeCtx<'_>, like: JRef, len: i32) -> Result<JRef, JavaFault> {
    let machine = ctx.machine();
    let class_id = machine.obj_class_id(like)?;
    let element = machine.ref_arr_elem_name(like)?;
    let scope = machine.class_scope(class_id).unwrap_or(ScopeId::ROOT);
    let element_id = machine.class_id_in(scope, &element);
    objmodel::alloc_ref_array(machine.memory_mut(), class_id, element_id, len)
        .map_err(bdj_vm::objects::heap_fault)
}
