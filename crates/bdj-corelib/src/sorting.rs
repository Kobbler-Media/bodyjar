//! `Collections.sort`; the class's other members are in `CollectionsExt`.

use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::collections::{arr_get, arr_len, icce, is_inst, ref_arr};
use crate::emitter::{ClassBuilder, ACCESS_FINAL, ACCESS_NATIVE, ACCESS_PUBLIC, ACCESS_STATIC};
use crate::maps::argument;

/// `java/util/Collections`.
pub const COLLECTIONS: &str = "java/util/Collections";
/// Its constants, copied from `CollectionsExt` on initialization.
pub const COLLECTIONS_STATICS: &[(&str, &str)] = &[
    ("EMPTY_LIST", "Ljava/util/List;"),
    ("EMPTY_SET", "Ljava/util/Set;"),
    ("EMPTY_MAP", "Ljava/util/Map;"),
];

const SORT: &str = "(Ljava/util/List;)V";
const SORT_WITH: &str = "(Ljava/util/List;Ljava/util/Comparator;)V";

/// Writes back through `set`, which is not a structural change, so live iterators keep working.
fn col_sort(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    cmp: Option<&Value>,
) -> Result<(), JavaFault> {
    let list = match args.first() {
        Some(Value::Ref(obj)) if is_inst(ctx, *obj) => {
            *obj
        }
        _ => return Err(JavaFault::NullPointerException),
    };
    let n = match ctx.call_method(list, "size", "()I", &[])? {
        Value::Int(n) => n,
        other => return Err(icce(format!("Collections.sort: size returned {other:?}"))),
    };
    let arr = ctx.call_method(list, "toArray", "()[Ljava/lang/Object;", &[])?;
    let a = ref_arr(ctx, &arr, "Collections.sort")?;
    if arr_len(ctx, a) != n {
        return Err(icce("Collections.sort: toArray length disagrees with size".into()));
    }
    let mut data = Vec::with_capacity(n as usize);
    for i in 0..n {
        data.push(arr_get(ctx, a, i)?);
    }
    match cmp {
        None => crate::arrays::sort_natural(ctx, &mut data)?,
        Some(c) => crate::arrays::sort_with(ctx, &mut data, c)?,
    }

    for (i, v) in data.into_iter().enumerate() {
        let set = [Value::Int(i as i32), v];
        ctx.local_frame(|ctx| ctx.call_method(list, "set", "(ILjava/lang/Object;)Ljava/lang/Object;", &set).map(drop))?;
    }
    Ok(())
}
/// The class, as `(internal name, classfile)`.
pub fn class_bytes() -> (&'static str, Vec<u8>) {
    let mut b = ClassBuilder::new();
    for desc in [SORT, SORT_WITH] {
        b.method(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_NATIVE, "sort", desc);
    }
    for (name, desc) in COLLECTIONS_STATICS {
        b.field(ACCESS_PUBLIC | ACCESS_STATIC | ACCESS_FINAL, name, desc);
    }
    crate::delegates::declare(&mut b, COLLECTIONS);
    (COLLECTIONS, b.build(COLLECTIONS, Some("java/lang/Object"), ACCESS_PUBLIC | 0x0020))
}

/// Register the natives.
pub fn register(reg: &mut NativeRegistry) {
    reg.register(COLLECTIONS, "sort", SORT, |args, ctx| col_sort(args, ctx, None).map(|()| None));
    reg.register(COLLECTIONS, "sort", SORT_WITH, |args, ctx| {
        col_sort(args, ctx, Some(&argument(args, 1))).map(|()| None)
    });
}
