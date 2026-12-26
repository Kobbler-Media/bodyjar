//! `HashMap` with its views and their iterator.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::buckets::{hash_code, HASH_MAP as TABLE};
use crate::collections::{
    alloc, cme, fget, fget_int, fget_obj, fset, fset_int, icce, inst_recv, itr_ise, object_array,
    values_equal,
};
use crate::emitter::{ClassBuilder, ACCESS_NATIVE, ACCESS_PUBLIC};

type Native = fn(&[Value], &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault>;
type Field = (&'static str, &'static str);

/// A native method: name, descriptor and body.
pub(crate) type Method = (&'static str, &'static str, Native);

const MAP: &str = "java/util/Map";
const MAP_ENTRY: &str = "java/util/Map$Entry";
const VIEW_ITERATOR: &str = "java/util/HashMap$ViewIterator";
const NULL: Value = Value::Ref(JRef::NULL);

/// The interfaces of both kinds of table.
pub(crate) const MAP_INTERFACES: &[&str] = &[MAP, "java/lang/Cloneable", "java/io/Serializable"];

const OWNER: Field = ("map", "Ljava/util/HashMap;");
const COMING: Field = ("coming", "Ljava/util/HashMap$Node;");
const GIVEN: Field = ("given", "Ljava/util/HashMap$Node;");
const STEP: Field = ("step", "I");
const CHANGES: Field = ("changes", "I");
const PART: Field = ("part", "I");

/// What a view or an iterator shows of each node.
#[derive(Clone, Copy)]
pub(crate) enum Part {
    Key,
    Value,
    Entry,
}

struct View {
    class: &'static str,
    superclass: &'static str,
    interface: &'static str,
    /// The field of the map that keeps the view, so that `keySet() == keySet()`.
    kept: Field,
    part: Part,
}

static VIEWS: [View; 3] = [
    View {
        class: "java/util/HashMap$KeySet",
        superclass: "java/util/AbstractSet",
        interface: "java/util/Set",
        kept: ("keySet", "Ljava/util/Set;"),
        part: Part::Key,
    },
    View {
        class: "java/util/HashMap$Values",
        superclass: "java/util/AbstractCollection",
        interface: "java/util/Collection",
        kept: ("values", "Ljava/util/Collection;"),
        part: Part::Value,
    },
    View {
        class: "java/util/HashMap$EntrySet",
        superclass: "java/util/AbstractSet",
        interface: "java/util/Set",
        kept: ("entrySet", "Ljava/util/Set;"),
        part: Part::Entry,
    },
];

pub(crate) fn argument(args: &[Value], i: usize) -> Value {
    args.get(i).cloned().unwrap_or(NULL)
}

pub(crate) fn boolean(b: bool) -> Result<Option<Value>, JavaFault> {
    Ok(Some(Value::Int(i32::from(b))))
}

pub(crate) fn or_null(v: Option<Value>) -> Result<Option<Value>, JavaFault> {
    Ok(Some(v.unwrap_or(NULL)))
}

pub(crate) fn call_obj(
    ctx: &mut NativeCtx<'_>,
    o: &Value,
    name: &str,
    desc: &str,
    args: &[Value],
) -> Result<Value, JavaFault> {
    match o {
        Value::Ref(JRef::NULL) => Err(JavaFault::NullPointerException),
        Value::Ref(obj) => ctx.call_method(*obj, name, desc, args),
        other => Err(icce(format!("{name}: receiver is {other:?}, want an object"))),
    }
}

/// Runs `f` on each element of a Java collection.
pub(crate) fn for_each(
    ctx: &mut NativeCtx<'_>,
    collection: &Value,
    mut f: impl FnMut(&mut NativeCtx<'_>, Value) -> Result<(), JavaFault>,
) -> Result<(), JavaFault> {
    let elements = call_obj(ctx, collection, "iterator", "()Ljava/util/Iterator;", &[])?;
    while let Value::Int(1) = call_obj(ctx, &elements, "hasNext", "()Z", &[])? {
        ctx.local_frame(|ctx| {
            let element = call_obj(ctx, &elements, "next", "()Ljava/lang/Object;", &[])?;
            f(ctx, element)
        })?;
    }
    Ok(())
}

/// The key and value of a `Map.Entry`; None for anything else.
fn entry_parts(ctx: &mut NativeCtx<'_>, o: &Value) -> Result<Option<(Value, Value)>, JavaFault> {
    if matches!(o, Value::Ref(JRef::NULL)) || !ctx.value_assignable(o, MAP_ENTRY)? {
        return Ok(None);
    }
    let key = call_obj(ctx, o, "getKey", "()Ljava/lang/Object;", &[])?;
    let value = call_obj(ctx, o, "getValue", "()Ljava/lang/Object;", &[])?;
    Ok(Some((key, value)))
}

fn node_hash_code(ctx: &mut NativeCtx<'_>, node: JRef) -> Result<i32, JavaFault> {
    let (key, value) = (TABLE.key(ctx, node)?, TABLE.value(ctx, node)?);
    Ok(hash_code(ctx, &key)? ^ hash_code(ctx, &value)?)
}

impl Part {
    fn of(self, ctx: &mut NativeCtx<'_>, node: JRef) -> Result<Value, JavaFault> {
        match self {
            Part::Key => TABLE.key(ctx, node),
            Part::Value => TABLE.value(ctx, node),
            Part::Entry => Ok(Value::Ref(node)),
        }
    }

    /// The key under which the map has `o` as this part.
    fn key_of(self, ctx: &mut NativeCtx<'_>, map: JRef, o: Value) -> Result<Option<Value>, JavaFault> {
        match self {
            Part::Key => Ok(TABLE.find(ctx, map, &o)?.map(|_| o)),
            Part::Value => TABLE.key_of(ctx, map, &o),
            Part::Entry => {
                let Some((key, value)) = entry_parts(ctx, &o)? else { return Ok(None) };
                let Some(node) = TABLE.find(ctx, map, &key)? else { return Ok(None) };
                let held = TABLE.value(ctx, node)?;
                Ok(values_equal(ctx, &held, &value)?.then_some(key))
            }
        }
    }

    pub(crate) fn to_array(self, ctx: &mut NativeCtx<'_>, map: JRef) -> Result<Option<Value>, JavaFault> {
        let nodes = TABLE.all(ctx, map)?;
        let parts = nodes.into_iter().map(|n| self.of(ctx, n)).collect::<Result<Vec<_>, _>>()?;
        object_array(ctx, parts).map(Some)
    }

    pub(crate) fn iterator(self, ctx: &mut NativeCtx<'_>, map: JRef) -> Result<Option<Value>, JavaFault> {
        let it = alloc(ctx, VIEW_ITERATOR)?;
        fset(ctx, it, OWNER, VIEW_ITERATOR, Value::Ref(map))?;
        fset_int(ctx, it, PART, VIEW_ITERATOR, self as i32)?;
        look_ahead(ctx, it, map, None)?;
        sync(ctx, it, map)?;
        Ok(Some(Value::Ref(it)))
    }
}

/// Finds the node that comes after `node`.
fn look_ahead(ctx: &mut NativeCtx<'_>, it: JRef, map: JRef, node: Option<JRef>) -> Result<(), JavaFault> {
    let mut coming = match node {
        Some(node) => TABLE.following(ctx, node)?,
        None => None,
    };
    if let (None, Some(array)) = (coming, TABLE.array(ctx, map)?) {
        let step = fget_int(ctx, it, STEP, VIEW_ITERATOR)?;
        let (found, step) = TABLE.walk_on(ctx, array, step)?;
        fset_int(ctx, it, STEP, VIEW_ITERATOR, step)?;
        coming = found;
    }
    fset(ctx, it, COMING, VIEW_ITERATOR, Value::Ref(coming.unwrap_or(JRef::NULL)))
}

/// Takes the map as it is now for the one the iterator walks.
fn sync(ctx: &mut NativeCtx<'_>, it: JRef, map: JRef) -> Result<(), JavaFault> {
    let changes = TABLE.changes(ctx, map)?;
    fset_int(ctx, it, CHANGES, VIEW_ITERATOR, changes)
}

/// The iterator's map, unless something else has changed it.
fn unchanged_map(ctx: &mut NativeCtx<'_>, it: JRef) -> Result<JRef, JavaFault> {
    let map = owner(ctx, it, VIEW_ITERATOR)?;
    if TABLE.changes(ctx, map)? != fget_int(ctx, it, CHANGES, VIEW_ITERATOR)? {
        return Err(cme());
    }
    Ok(map)
}

/// The map a view or an iterator belongs to.
fn owner(ctx: &mut NativeCtx<'_>, of: JRef, class: &'static str) -> Result<JRef, JavaFault> {
    fget_obj(ctx, of, OWNER, class)?.ok_or_else(|| icce(format!("{class}: no map")))
}

const ITERATOR_METHODS: &[Method] = &[
    ("hasNext", "()Z", |args, ctx| {
        let it = inst_recv(ctx, args, "iterator.hasNext")?;
        boolean(fget_obj(ctx, it, COMING, VIEW_ITERATOR)?.is_some())
    }),
    ("next", "()Ljava/lang/Object;", |args, ctx| {
        let it = inst_recv(ctx, args, "iterator.next")?;
        let map = unchanged_map(ctx, it)?;
        let Some(node) = fget_obj(ctx, it, COMING, VIEW_ITERATOR)? else {
            return Err(JavaFault::NoSuchElement { what: String::new() });
        };
        fset(ctx, it, GIVEN, VIEW_ITERATOR, Value::Ref(node))?;
        look_ahead(ctx, it, map, Some(node))?;
        let part = match fget_int(ctx, it, PART, VIEW_ITERATOR)? {
            0 => Part::Key,
            1 => Part::Value,
            _ => Part::Entry,
        };
        part.of(ctx, node).map(Some)
    }),
    ("remove", "()V", |args, ctx| {
        let it = inst_recv(ctx, args, "iterator.remove")?;
        let node = fget_obj(ctx, it, GIVEN, VIEW_ITERATOR)?.ok_or_else(itr_ise)?;
        let map = unchanged_map(ctx, it)?;
        fset(ctx, it, GIVEN, VIEW_ITERATOR, NULL)?;
        let key = TABLE.key(ctx, node)?;
        TABLE.remove(ctx, map, &key)?;
        sync(ctx, it, map)?;
        Ok(None)
    }),
];

const NODE_METHODS: &[Method] = &[
    ("getKey", "()Ljava/lang/Object;", |args, ctx| {
        let node = inst_recv(ctx, args, "HashMap$Node.getKey")?;
        TABLE.key(ctx, node).map(Some)
    }),
    ("getValue", "()Ljava/lang/Object;", |args, ctx| {
        let node = inst_recv(ctx, args, "HashMap$Node.getValue")?;
        TABLE.value(ctx, node).map(Some)
    }),
    ("setValue", "(Ljava/lang/Object;)Ljava/lang/Object;", |args, ctx| {
        let node = inst_recv(ctx, args, "HashMap$Node.setValue")?;
        let old = TABLE.value(ctx, node)?;
        TABLE.set_value(ctx, node, argument(args, 1))?;
        Ok(Some(old))
    }),
    ("equals", "(Ljava/lang/Object;)Z", |args, ctx| {
        let node = inst_recv(ctx, args, "HashMap$Node.equals")?;
        let Some((key, value)) = entry_parts(ctx, &argument(args, 1))? else { return boolean(false) };
        let (my_key, my_value) = (TABLE.key(ctx, node)?, TABLE.value(ctx, node)?);
        boolean(values_equal(ctx, &my_key, &key)? && values_equal(ctx, &my_value, &value)?)
    }),
    ("hashCode", "()I", |args, ctx| {
        let node = inst_recv(ctx, args, "HashMap$Node.hashCode")?;
        node_hash_code(ctx, node).map(|h| Some(Value::Int(h)))
    }),
];

const MAP_METHODS: &[Method] = &[
    // The first entry makes the table.
    ("<init>", "()V", |_, _| Ok(None)),
    ("put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", |args, ctx| {
        let map = inst_recv(ctx, args, "HashMap.put")?;
        or_null(TABLE.put(ctx, map, argument(args, 1), argument(args, 2))?)
    }),
    ("get", "(Ljava/lang/Object;)Ljava/lang/Object;", |args, ctx| {
        let map = inst_recv(ctx, args, "HashMap.get")?;
        match TABLE.find(ctx, map, &argument(args, 1))? {
            Some(node) => TABLE.value(ctx, node).map(Some),
            None => or_null(None),
        }
    }),
    ("remove", "(Ljava/lang/Object;)Ljava/lang/Object;", |args, ctx| {
        let map = inst_recv(ctx, args, "HashMap.remove")?;
        or_null(TABLE.remove(ctx, map, &argument(args, 1))?)
    }),
    ("containsKey", "(Ljava/lang/Object;)Z", |args, ctx| {
        let map = inst_recv(ctx, args, "HashMap.containsKey")?;
        boolean(TABLE.find(ctx, map, &argument(args, 1))?.is_some())
    }),
    ("containsValue", "(Ljava/lang/Object;)Z", |args, ctx| {
        let map = inst_recv(ctx, args, "HashMap.containsValue")?;
        boolean(TABLE.key_of(ctx, map, &argument(args, 1))?.is_some())
    }),
    ("size", "()I", |args, ctx| {
        let map = inst_recv(ctx, args, "HashMap.size")?;
        TABLE.len(ctx, map).map(|n| Some(Value::Int(n)))
    }),
    ("isEmpty", "()Z", |args, ctx| {
        let map = inst_recv(ctx, args, "HashMap.isEmpty")?;
        boolean(TABLE.len(ctx, map)? == 0)
    }),
    ("clear", "()V", |args, ctx| {
        let map = inst_recv(ctx, args, "HashMap.clear")?;
        TABLE.clear(ctx, map)?;
        Ok(None)
    }),
    ("putAll", "(Ljava/util/Map;)V", |args, ctx| {
        let map = inst_recv(ctx, args, "HashMap.putAll")?;
        let entries = call_obj(ctx, &argument(args, 1), "entrySet", "()Ljava/util/Set;", &[])?;
        for_each(ctx, &entries, |ctx, e| {
            let key = call_obj(ctx, &e, "getKey", "()Ljava/lang/Object;", &[])?;
            let value = call_obj(ctx, &e, "getValue", "()Ljava/lang/Object;", &[])?;
            TABLE.put(ctx, map, key, value).map(drop)
        })?;
        Ok(None)
    }),
    ("keySet", "()Ljava/util/Set;", |args, ctx| VIEWS[0].get(args, ctx)),
    ("values", "()Ljava/util/Collection;", |args, ctx| VIEWS[1].get(args, ctx)),
    ("entrySet", "()Ljava/util/Set;", |args, ctx| VIEWS[2].get(args, ctx)),
    ("hashCode", "()I", |args, ctx| {
        let map = inst_recv(ctx, args, "HashMap.hashCode")?;
        let mut sum = 0i32;
        for node in TABLE.all(ctx, map)? {
            sum = sum.wrapping_add(node_hash_code(ctx, node)?);
        }
        Ok(Some(Value::Int(sum)))
    }),
];

type ViewNative = fn(&View, &mut NativeCtx<'_>, JRef, Value) -> Result<Option<Value>, JavaFault>;

const VIEW_METHODS: &[(&str, &str, ViewNative)] = &[
    ("size", "()I", |_, ctx, map, _| TABLE.len(ctx, map).map(|n| Some(Value::Int(n)))),
    ("isEmpty", "()Z", |_, ctx, map, _| boolean(TABLE.len(ctx, map)? == 0)),
    ("contains", "(Ljava/lang/Object;)Z", |view, ctx, map, o| boolean(view.part.key_of(ctx, map, o)?.is_some())),
    ("iterator", "()Ljava/util/Iterator;", |view, ctx, map, _| view.part.iterator(ctx, map)),
    ("add", "(Ljava/lang/Object;)Z", |_, _, _, _| Err(JavaFault::UnsupportedOperation { what: String::new() })),
    ("remove", "(Ljava/lang/Object;)Z", |view, ctx, map, o| match view.part.key_of(ctx, map, o)? {
        Some(key) => boolean(TABLE.remove(ctx, map, &key)?.is_some()),
        None => boolean(false),
    }),
    ("clear", "()V", |_, ctx, map, _| {
        TABLE.clear(ctx, map)?;
        Ok(None)
    }),
    ("toArray", "()[Ljava/lang/Object;", |view, ctx, map, _| view.part.to_array(ctx, map)),
];

impl View {
    fn get(&self, args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
        let map = inst_recv(ctx, args, "HashMap view")?;
        let kept = fget(ctx, map, self.kept, TABLE.class)?;
        if !matches!(kept, Value::Ref(JRef::NULL)) {
            return Ok(Some(kept));
        }
        let view = alloc(ctx, self.class)?;
        fset(ctx, view, OWNER, self.class, Value::Ref(map))?;
        fset(ctx, map, self.kept, TABLE.class, Value::Ref(view))?;
        Ok(Some(Value::Ref(view)))
    }
}

/// A class whose methods are all native, with what `delegates` adds.
pub(crate) fn native_class(
    name: &'static str,
    superclass: &str,
    interfaces: &[&str],
    fields: &[Field],
    methods: impl Iterator<Item = (&'static str, &'static str)>,
) -> (&'static str, Vec<u8>) {
    let mut b = ClassBuilder::new();
    for (field, desc) in fields {
        b.field(0, field, desc);
    }
    for (method, desc) in methods {
        b.method(ACCESS_PUBLIC | ACCESS_NATIVE, method, desc);
    }
    crate::delegates::declare(&mut b, name);
    let access = ACCESS_PUBLIC | 0x0020; // ACC_SUPER
    (name, b.build_with_interfaces(name, Some(superclass), access, interfaces))
}

pub(crate) fn signatures(methods: &'static [Method]) -> impl Iterator<Item = (&'static str, &'static str)> {
    methods.iter().map(|m| (m.0, m.1))
}

pub(crate) fn bind(reg: &mut NativeRegistry, class: &'static str, methods: &'static [Method]) {
    for &(name, desc, f) in methods {
        reg.register(class, name, desc, f);
    }
}

/// Every class here, as `(internal name, classfile)`.
pub fn class_bytes() -> Vec<(&'static str, Vec<u8>)> {
    let object = "java/lang/Object";
    let mut fields = TABLE.fields().to_vec();
    fields.extend(VIEWS.iter().map(|v| v.kept));
    let walk = [OWNER, COMING, GIVEN, STEP, CHANGES, PART];
    let mut out = vec![
        native_class(TABLE.class, "java/util/AbstractMap", MAP_INTERFACES, &fields, signatures(MAP_METHODS)),
        native_class(TABLE.node, object, &[MAP_ENTRY], &TABLE.node_fields(), signatures(NODE_METHODS)),
        native_class(VIEW_ITERATOR, object, &["java/util/Iterator"], &walk, signatures(ITERATOR_METHODS)),
    ];
    out.extend(VIEWS.iter().map(|v| {
        native_class(v.class, v.superclass, &[v.interface], &[OWNER], VIEW_METHODS.iter().map(|m| (m.0, m.1)))
    }));
    out
}

/// Register the natives.
pub fn register(reg: &mut NativeRegistry) {
    bind(reg, TABLE.class, MAP_METHODS);
    bind(reg, TABLE.node, NODE_METHODS);
    bind(reg, VIEW_ITERATOR, ITERATOR_METHODS);
    for view in &VIEWS {
        for &(name, desc, f) in VIEW_METHODS {
            reg.register(view.class, name, desc, move |args, ctx| {
                let this = inst_recv(ctx, args, view.class)?;
                let map = owner(ctx, this, view.class)?;
                f(view, ctx, map, argument(args, 1))
            });
        }
    }
}
