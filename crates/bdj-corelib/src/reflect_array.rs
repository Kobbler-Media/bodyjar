use bdj_vm::mem::{objmodel, JRef};
use bdj_vm::native::NativeCtx;
use bdj_vm::objects::PrimType;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::class_ops::{descriptor_of_class, reference_name};
use crate::class_ref;
use crate::io::arg_int;
use crate::reflect::{boxed, mismatch, unboxed, widen, PRIMITIVES};
use crate::string::Outcome;

const ARRAY: &str = "java/lang/reflect/Array";
const OBJECT: &str = "Ljava/lang/Object;";

pub fn register(reg: &mut NativeRegistry) {
    reg.register(ARRAY, "getLength", "(Ljava/lang/Object;)I", |args, ctx| {
        let (array, _) = array(args, ctx)?;
        Ok(Some(Value::Int(ctx.machine().arr_len_of(array)? as i32)))
    });
    reg.register(ARRAY, "newInstance", "(Ljava/lang/Class;I)Ljava/lang/Object;", new_instance);
    reg.register(ARRAY, "get", "(Ljava/lang/Object;I)Ljava/lang/Object;", |args, ctx| {
        let (value, desc) = read(args, ctx)?;
        boxed(ctx, value, &desc).map(Some)
    });
    reg.register(ARRAY, "set", "(Ljava/lang/Object;ILjava/lang/Object;)V", |args, ctx| {
        let Some(Value::Ref(new)) = args.get(2).cloned() else {
            return Err(mismatch());
        };
        write(args, ctx, |ctx, desc| unboxed(ctx, new, desc))
    });
    for (kind, desc) in PRIMITIVES {
        reg.register(ARRAY, format!("get{kind}"), format!("({OBJECT}I){desc}"), move |args, ctx| {
            let (value, from) = read(args, ctx)?;
            widen(value, &from, desc).map(Some).ok_or_else(mismatch)
        });
        reg.register(ARRAY, format!("set{kind}"), format!("({OBJECT}I{desc})V"), move |args, ctx| {
            let new = args.get(2).cloned().ok_or_else(mismatch)?;
            write(args, ctx, |_, to| widen(new, desc, to).ok_or_else(mismatch))
        });
    }
}

/// Argument 0 as an array, and its element descriptor.
fn array(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<(JRef, String), JavaFault> {
    let Some(Value::Ref(array)) = args.first().filter(|v| !matches!(v, Value::Ref(JRef::NULL))) else {
        return Err(JavaFault::NullPointerException);
    };
    match ctx.machine().runtime_type_name(*array)?.strip_prefix('[') {
        Some(element) => Ok((*array, element.to_string())),
        None => Err(JavaFault::IllegalArgumentException { what: "Argument is not an array".to_string() }),
    }
}

/// The array, its element descriptor and argument 1 checked as an index.
fn place(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<(JRef, String, i32), JavaFault> {
    let (array, desc) = array(args, ctx)?;
    let index = arg_int(args, 1, "Array index")?;
    let length = ctx.machine().arr_len_of(array)? as i32;
    if !(0..length).contains(&index) {
        return Err(JavaFault::ArrayIndexOutOfBounds { index, length });
    }
    Ok((array, desc, index))
}

fn primitive(desc: &str) -> Option<PrimType> {
    PrimType::from_letter(*desc.as_bytes().first()?)
}

fn read(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<(Value, String), JavaFault> {
    let (array, desc, index) = place(args, ctx)?;
    let value = match primitive(&desc) {
        Some(kind) => kind.load_raw(ctx.machine().prim_word(array, index)?),
        None => Value::Ref(ctx.machine().ref_slot(array, index as u32)?),
    };
    Ok((value, desc))
}

fn write(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    new: impl FnOnce(&mut NativeCtx<'_>, &str) -> Result<Value, JavaFault>,
) -> Outcome {
    let (array, desc, index) = place(args, ctx)?;
    let value = new(ctx, &desc)?;
    match (primitive(&desc), value) {
        (Some(kind), value) => ctx.machine().set_prim_word(array, index, kind.store_raw(&value)?)?,
        (None, Value::Ref(item)) => ctx.machine().set_ref_slot(array, index as u32, item)?,
        (None, _) => return Err(mismatch()),
    }
    Ok(None)
}

fn new_instance(args: &[Value], ctx: &mut NativeCtx<'_>) -> Outcome {
    if matches!(args.first(), Some(Value::Ref(JRef::NULL))) {
        return Err(JavaFault::NullPointerException);
    }
    let class = class_ref::resolve(ctx, args, "Array.newInstance")?;
    let length = arg_int(args, 1, "Array.newInstance")?;
    if class.name == "void" {
        return Err(JavaFault::IllegalArgumentException { what: String::new() });
    }
    let element = descriptor_of_class(&class.name);
    let machine = ctx.machine();
    let array_id = machine.class_id_in(class.scope, &format!("[{element}"));
    let array = if element.len() == 1 {
        objmodel::alloc_prim_array(machine.memory_mut(), array_id, length)
    } else {
        let element_id = machine.class_id_in(class.scope, reference_name(&element).unwrap_or(&element));
        objmodel::alloc_ref_array(machine.memory_mut(), array_id, element_id, length)
    };
    array.map(|a| Some(Value::Ref(a))).map_err(bdj_vm::objects::heap_fault)
}
