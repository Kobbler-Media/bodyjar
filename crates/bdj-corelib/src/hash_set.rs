//! `HashSet`: the keys of a `HashMap`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::buckets::{hash_code, HASH_MAP as TABLE};
use crate::collections::{alloc, fget_obj, fset, icce, inst_recv};
use crate::maps::{argument, bind, boolean, for_each, native_class, signatures, Method, Part};

const CLASS: &str = "java/util/HashSet";
const MAP: (&str, &str) = ("map", "Ljava/util/HashMap;");

const METHODS: &[Method] = &[
    ("<init>", "()V", |args, ctx| {
        let set = inst_recv(ctx, args, "HashSet.<init>")?;
        let map = alloc(ctx, TABLE.class)?;
        fset(ctx, set, MAP, CLASS, Value::Ref(map))?;
        Ok(None)
    }),
    ("add", "(Ljava/lang/Object;)Z", |args, ctx| {
        let map = map_of(args, ctx)?;
        boolean(add(ctx, map, argument(args, 1))?)
    }),
    ("addAll", "(Ljava/util/Collection;)Z", |args, ctx| {
        let map = map_of(args, ctx)?;
        let mut changed = false;
        for_each(ctx, &argument(args, 1), |ctx, element| {
            changed |= add(ctx, map, element)?;
            Ok(())
        })?;
        boolean(changed)
    }),
    ("toArray", "()[Ljava/lang/Object;", |args, ctx| {
        let map = map_of(args, ctx)?;
        Part::Key.to_array(ctx, map)
    }),
    ("contains", "(Ljava/lang/Object;)Z", |args, ctx| {
        let map = map_of(args, ctx)?;
        boolean(TABLE.find(ctx, map, &argument(args, 1))?.is_some())
    }),
    ("remove", "(Ljava/lang/Object;)Z", |args, ctx| {
        let map = map_of(args, ctx)?;
        boolean(TABLE.remove(ctx, map, &argument(args, 1))?.is_some())
    }),
    ("size", "()I", |args, ctx| {
        let map = map_of(args, ctx)?;
        TABLE.len(ctx, map).map(|n| Some(Value::Int(n)))
    }),
    ("isEmpty", "()Z", |args, ctx| {
        let map = map_of(args, ctx)?;
        boolean(TABLE.len(ctx, map)? == 0)
    }),
    ("clear", "()V", |args, ctx| {
        let map = map_of(args, ctx)?;
        TABLE.clear(ctx, map)?;
        Ok(None)
    }),
    ("iterator", "()Ljava/util/Iterator;", |args, ctx| {
        let map = map_of(args, ctx)?;
        Part::Key.iterator(ctx, map)
    }),
    ("hashCode", "()I", |args, ctx| {
        let map = map_of(args, ctx)?;
        let mut sum = 0i32;
        for node in TABLE.all(ctx, map)? {
            let key = TABLE.key(ctx, node)?;
            sum = sum.wrapping_add(hash_code(ctx, &key)?);
        }
        Ok(Some(Value::Int(sum)))
    }),
];

fn map_of(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<JRef, JavaFault> {
    let set = inst_recv(ctx, args, CLASS)?;
    fget_obj(ctx, set, MAP, CLASS)?.ok_or_else(|| icce("HashSet: no map".into()))
}

/// Whether the element is new. The map needs no value for it.
fn add(ctx: &mut NativeCtx<'_>, map: JRef, element: Value) -> Result<bool, JavaFault> {
    Ok(TABLE.put(ctx, map, element, Value::Ref(JRef::NULL))?.is_none())
}

/// The class, as `(internal name, classfile)`.
pub fn class_bytes() -> (&'static str, Vec<u8>) {
    let interfaces = ["java/util/Set", "java/lang/Cloneable", "java/io/Serializable"];
    native_class(CLASS, "java/util/AbstractSet", &interfaces, &[MAP], signatures(METHODS))
}

/// Register the natives.
pub fn register(reg: &mut NativeRegistry) {
    bind(reg, CLASS, METHODS);
}
