//! `Hashtable` and its enumerations. The views are in `HashtableExt`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::buckets::HASHTABLE as TABLE;
use crate::collections::{alloc, fget_int, fget_obj, fset, fset_int, icce, inst_recv};
use crate::maps::{argument, bind, boolean, native_class, or_null, signatures, Method, MAP_INTERFACES};

type Field = (&'static str, &'static str);

const ENUMERATION: &str = "java/util/Hashtable$Elements";
const SLOTS: Field = ("slots", "[Ljava/util/Hashtable$Entry;");
const COMING: Field = ("coming", "Ljava/util/Hashtable$Entry;");
const STEP: Field = ("step", "I");
const OF_KEYS: Field = ("ofKeys", "Z");

const METHODS: &[Method] = &[
    ("<init>", "()V", init),
    ("put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", |args, ctx| {
        let table = inst_recv(ctx, args, "Hashtable.put")?;
        let value = argument(args, 2);
        if matches!(value, Value::Ref(JRef::NULL)) {
            return Err(JavaFault::NullPointerException);
        }
        or_null(TABLE.put(ctx, table, argument(args, 1), value)?)
    }),
    ("get", "(Ljava/lang/Object;)Ljava/lang/Object;", |args, ctx| {
        let table = inst_recv(ctx, args, "Hashtable.get")?;
        match TABLE.find(ctx, table, &argument(args, 1))? {
            Some(node) => TABLE.value(ctx, node).map(Some),
            None => or_null(None),
        }
    }),
    ("remove", "(Ljava/lang/Object;)Ljava/lang/Object;", |args, ctx| {
        let table = inst_recv(ctx, args, "Hashtable.remove")?;
        or_null(TABLE.remove(ctx, table, &argument(args, 1))?)
    }),
    ("contains", "(Ljava/lang/Object;)Z", contains_value),
    ("containsValue", "(Ljava/lang/Object;)Z", contains_value),
    ("containsKey", "(Ljava/lang/Object;)Z", |args, ctx| {
        let table = inst_recv(ctx, args, "Hashtable.containsKey")?;
        boolean(TABLE.find(ctx, table, &argument(args, 1))?.is_some())
    }),
    ("size", "()I", |args, ctx| {
        let table = inst_recv(ctx, args, "Hashtable.size")?;
        TABLE.len(ctx, table).map(|n| Some(Value::Int(n)))
    }),
    ("isEmpty", "()Z", |args, ctx| {
        let table = inst_recv(ctx, args, "Hashtable.isEmpty")?;
        boolean(TABLE.len(ctx, table)? == 0)
    }),
    ("clear", "()V", |args, ctx| {
        let table = inst_recv(ctx, args, "Hashtable.clear")?;
        TABLE.clear(ctx, table)?;
        Ok(None)
    }),
    ("keys", "()Ljava/util/Enumeration;", |args, ctx| enumerate(args, ctx, true)),
    ("elements", "()Ljava/util/Enumeration;", |args, ctx| enumerate(args, ctx, false)),
];

const ENUMERATION_METHODS: &[Method] = &[
    ("hasMoreElements", "()Z", |args, ctx| {
        let this = inst_recv(ctx, args, "Enumeration.hasMoreElements")?;
        boolean(coming(ctx, this)?.is_some())
    }),
    ("nextElement", "()Ljava/lang/Object;", |args, ctx| {
        let this = inst_recv(ctx, args, "Enumeration.nextElement")?;
        let Some(node) = coming(ctx, this)? else {
            return Err(JavaFault::NoSuchElement { what: "Hashtable Enumerator".into() });
        };
        let after = TABLE.following(ctx, node)?;
        fset(ctx, this, COMING, ENUMERATION, Value::Ref(after.unwrap_or(JRef::NULL)))?;
        if fget_int(ctx, this, OF_KEYS, ENUMERATION)? != 0 {
            TABLE.key(ctx, node).map(Some)
        } else {
            TABLE.value(ctx, node).map(Some)
        }
    }),
];

fn init(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let table = inst_recv(ctx, args, "Hashtable.<init>")?;
    TABLE.init(ctx, table)?;
    Ok(None)
}

fn contains_value(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let table = inst_recv(ctx, args, "Hashtable.contains")?;
    let value = argument(args, 1);
    if matches!(value, Value::Ref(JRef::NULL)) {
        return Err(JavaFault::NullPointerException);
    }
    boolean(TABLE.key_of(ctx, table, &value)?.is_some())
}

/// Keeps the array it starts with, and so goes on over that one when the table grows.
fn enumerate(args: &[Value], ctx: &mut NativeCtx<'_>, keys: bool) -> Result<Option<Value>, JavaFault> {
    let table = inst_recv(ctx, args, "Hashtable.elements")?;
    let slots = TABLE.array(ctx, table)?.ok_or_else(|| icce("Hashtable: no table".into()))?;
    let e = alloc(ctx, ENUMERATION)?;
    fset(ctx, e, SLOTS, ENUMERATION, Value::Ref(slots))?;
    fset_int(ctx, e, OF_KEYS, ENUMERATION, i32::from(keys))?;
    Ok(Some(Value::Ref(e)))
}

/// The next node, looked for only when asked: until then an entry put into a later slot is found.
fn coming(ctx: &mut NativeCtx<'_>, this: JRef) -> Result<Option<JRef>, JavaFault> {
    if let Some(node) = fget_obj(ctx, this, COMING, ENUMERATION)? {
        return Ok(Some(node));
    }
    let Some(slots) = fget_obj(ctx, this, SLOTS, ENUMERATION)? else { return Ok(None) };
    let step = fget_int(ctx, this, STEP, ENUMERATION)?;
    let (node, step) = TABLE.walk_on(ctx, slots, step)?;
    fset_int(ctx, this, STEP, ENUMERATION, step)?;
    fset(ctx, this, COMING, ENUMERATION, Value::Ref(node.unwrap_or(JRef::NULL)))?;
    Ok(node)
}

/// Every class here, as `(internal name, classfile)`.
pub fn class_bytes() -> Vec<(&'static str, Vec<u8>)> {
    let object = "java/lang/Object";
    let walk = [SLOTS, COMING, STEP, OF_KEYS];
    vec![
        native_class(TABLE.class, "java/util/Dictionary", MAP_INTERFACES, &TABLE.fields(), signatures(METHODS)),
        native_class(TABLE.node, object, &[], &TABLE.node_fields(), std::iter::empty()),
        native_class(ENUMERATION, object, &["java/util/Enumeration"], &walk, signatures(ENUMERATION_METHODS)),
    ]
}

/// Register the natives.
pub fn register(reg: &mut NativeRegistry) {
    bind(reg, TABLE.class, METHODS);
    bind(reg, ENUMERATION, ENUMERATION_METHODS);
    reg.register("java/util/HashtableExt", "reset", "(Ljava/util/Hashtable;)V", init);
}
