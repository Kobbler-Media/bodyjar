//! The `java.util` list classes, their iterators, and `EventObject`. All state is in declared Java
//! fields, so the garbage collector can trace it.

use std::sync::Arc;

use bdj_vm::lookup::FieldName;
use bdj_vm::mem::objmodel;
use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::resolve::ClassEntry;
use bdj_vm::{JavaFault, NativeRegistry, Value};

use crate::emitter::{
    ClassBuilder,
    ACCESS_ABSTRACT,
    ACCESS_INTERFACE,
    ACCESS_NATIVE,
    ACCESS_PROTECTED,
    ACCESS_PUBLIC,
};

pub const ITERATOR: &str = "java/util/Iterator";
pub const LIST_ITERATOR: &str = "java/util/ListIterator";
pub const ENUMERATION: &str = "java/util/Enumeration";
pub const COMPARATOR: &str = "java/util/Comparator";
pub const EVENT_LISTENER: &str = "java/util/EventListener";
pub const COMPARABLE: &str = "java/lang/Comparable";
pub const RANDOM_ACCESS: &str = "java/util/RandomAccess";
pub const ARRAY_LIST: &str = "java/util/ArrayList";
pub const LINKED_LIST: &str = "java/util/LinkedList";
pub const VECTOR: &str = "java/util/Vector";
pub const NODE: &str = "java/util/LinkedList$Node";
pub const EVENT_OBJECT: &str = "java/util/EventObject";

const AL_ISTR: &str = "java/util/ArrayList$Iterator";
const AL_LISTR: &str = "java/util/ArrayList$ListIterator";
const LL_ISTR: &str = "java/util/LinkedList$Iterator";
const LL_LISTR: &str = "java/util/LinkedList$ListIterator";
const V_ISTR: &str = "java/util/Vector$Iterator";
const V_LISTR: &str = "java/util/Vector$ListIterator";
const V_ENUM: &str = "java/util/Vector$1";

const DEFAULT_CAPACITY: i32 = 10;

const ELEMENT_DATA: (&str, &str) = ("elementData", "[Ljava/lang/Object;");
const SIZE: (&str, &str) = ("size", "I");
pub(crate) const MOD_COUNT: (&str, &str) = ("modCount", "I");
/// Every list's superclass, which declares its `modCount`.
pub(crate) const ABSTRACT_LIST: &str = "java/util/AbstractList";
const ELEMENT_COUNT: (&str, &str) = ("elementCount", "I");
const CAPACITY_INCREMENT: (&str, &str) = ("capacityIncrement", "I");
const FIRST: (&str, &str) = ("first", NODE_DESC);
const LAST: (&str, &str) = ("last", NODE_DESC);
const NODE_DESC: &str = "Ljava/util/LinkedList$Node;";
const ITEM: (&str, &str) = ("item", "Ljava/lang/Object;");
const NEXT: (&str, &str) = ("next", NODE_DESC);
const PREV: (&str, &str) = ("prev", NODE_DESC);
const THIS0_AL: (&str, &str) = ("this$0", "Ljava/util/ArrayList;");
const THIS0_LL: (&str, &str) = ("this$0", "Ljava/util/LinkedList;");
const THIS0_V: (&str, &str) = ("this$0", "Ljava/util/Vector;");
const AT: (&str, &str) = ("at", "I");
const GIVEN: (&str, &str) = ("given", "I");
const GIVEN_NODE: (&str, &str) = ("given", NODE_DESC);
const NEXT_NODE: (&str, &str) = ("next", NODE_DESC);
const INDEX: (&str, &str) = ("index", "I");
const CHANGES: (&str, &str) = ("changes", "I");
const SOURCE: (&str, &str) = ("source", "Ljava/lang/Object;");

pub(crate) fn icce(what: String) -> JavaFault {
    JavaFault::IncompatibleClassChangeError { what }
}

pub(crate) fn inst_recv(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    what: &str,
) -> Result<JRef, JavaFault> {
    match args.first() {
        Some(Value::Ref(obj)) if !obj.is_null() && ctx.machine().is_instance_obj(*obj) => {
            Ok(*obj)
        }
        Some(other) => Err(icce(format!("{what}: expected an instance receiver, got {other:?}"))),
        None => Err(icce(format!("{what}: missing receiver"))),
    }
}

pub(crate) fn recv_klass(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    what: &str,
) -> Result<Arc<ClassEntry>, JavaFault> {
    if ctx.machine().is_instance_obj(recv) {
        ctx.runtime_class(recv)
    } else {
        Err(icce(format!("{what}: receiver lost its instance kind")))
    }
}

/// Read one field; fails when the receiver's class does not inherit it.
pub(crate) fn fget(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    f: (&'static str, &'static str),
    owner: &'static str,
) -> Result<Value, JavaFault> {
    let m = ctx.machine();
    let off = m.field_offset(recv, &FieldName { name: f.0, descriptor: f.1, owner })?;
    m.field_get(recv, off, f.1)
}

pub(crate) fn fget_obj(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    f: (&'static str, &'static str),
    owner: &'static str,
) -> Result<Option<JRef>, JavaFault> {
    match fget(ctx, recv, f, owner)? {
        Value::Ref(r) if !r.is_null() => Ok(Some(r)),
        Value::Ref(_) => Ok(None),
        other => Err(icce(format!(
            "{}: field holds {other:?}, expected a reference",
            f.0
        ))),
    }
}

pub(crate) fn fget_int(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    f: (&'static str, &'static str),
    owner: &'static str,
) -> Result<i32, JavaFault> {
    match fget(ctx, recv, f, owner)? {
        Value::Int(i) => Ok(i),
        other => Err(icce(format!(
            "{}: field holds {other:?}, expected an int",
            f.0
        ))),
    }
}

pub(crate) fn fset(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    f: (&'static str, &'static str),
    owner: &'static str,
    v: Value,
) -> Result<(), JavaFault> {
    let m = ctx.machine();
    let off = m.field_offset(recv, &FieldName { name: f.0, descriptor: f.1, owner })?;
    m.field_set(recv, off, f.1, v)
}

pub(crate) fn fset_int(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    f: (&'static str, &'static str),
    owner: &'static str,
    v: i32,
) -> Result<(), JavaFault> {
    fset(ctx, recv, f, owner, Value::Int(v))
}

pub(crate) fn alloc(ctx: &mut NativeCtx<'_>, class: &str) -> Result<JRef, JavaFault> {
    let klass = ctx.load_class(class)?;
    let layout = ctx.instance_layout(&klass)?;
    ctx.machine().alloc_instance_obj(&klass, &layout)
}

pub(crate) fn str_value(ctx: &mut NativeCtx<'_>, s: &str) -> Result<Value, JavaFault> {
    Ok(Value::Ref(ctx.new_string(s)?))
}

pub(crate) fn as_inst(ctx: &mut NativeCtx<'_>, v: &Value) -> Option<JRef> {
    match v {
        Value::Ref(obj) if !obj.is_null() && ctx.machine().is_instance_obj(*obj) => Some(*obj),
        _ => None,
    }
}

pub(crate) fn is_inst(ctx: &mut NativeCtx<'_>, obj: JRef) -> bool {
    ctx.machine().is_instance_obj(obj)
}

pub(crate) fn is_str(ctx: &mut NativeCtx<'_>, obj: JRef) -> bool {
    ctx.machine().is_str_obj(obj)
}

pub(crate) fn is_ref_arr(ctx: &mut NativeCtx<'_>, obj: JRef) -> bool {
    ctx.machine().is_ref_arr_obj(obj)
}

pub(crate) fn ref_arr(ctx: &mut NativeCtx<'_>, v: &Value, what: &str) -> Result<JRef, JavaFault> {
    match v {
        Value::Ref(obj) if !obj.is_null() && ctx.machine().is_ref_arr_obj(*obj) => Ok(*obj),
        other => Err(icce(format!("{what}: expected an object array, got {other:?}"))),
    }
}

pub(crate) fn arr_len(ctx: &mut NativeCtx<'_>, arr: JRef) -> i32 {
    let m = ctx.machine();
    if m.is_ref_arr_obj(arr) {
        m.arr_len_of(arr).unwrap_or(0) as i32
    } else {
        0
    }
}

/// Null when `i` is out of range.
pub(crate) fn arr_get(ctx: &mut NativeCtx<'_>, arr: JRef, i: i32) -> Result<Value, JavaFault> {
    if !ctx.machine().is_ref_arr_obj(arr) {
        return Err(icce("element read: operand lost its array kind".into()));
    }
    let idx = usize::try_from(i).unwrap_or(usize::MAX);
    Ok(Value::Ref(ctx.machine().ref_slot(arr, idx as u32)?))
}

pub(crate) fn arr_set(ctx: &mut NativeCtx<'_>, arr: JRef, i: i32, v: Value) -> Result<(), JavaFault> {
    if !ctx.machine().is_ref_arr_obj(arr) {
        return Err(icce("element store: operand lost its array kind".into()));
    }
    let len = ctx.machine().arr_len_of(arr)?;
    let idx = usize::try_from(i).unwrap_or(usize::MAX);
    if idx >= len as usize {
        return Err(JavaFault::ArrayIndexOutOfBounds {
            index: i,
            length: len as i32,
        });
    }
    match v {
        Value::Ref(r) => ctx.machine().set_ref_slot(arr, idx as u32, r),
        _ => Err(icce("element store: expected a reference".into())),
    }
}

pub(crate) fn object_array(ctx: &mut NativeCtx<'_>, items: Vec<Value>) -> Result<Value, JavaFault> {
    let array = new_element_data(ctx, items.len() as i32)?;
    if let Value::Ref(r) = array {
        for (i, item) in items.into_iter().enumerate() {
            arr_set(ctx, r, i as i32, item)?;
        }
    }
    Ok(array)
}

pub(crate) fn new_element_data(ctx: &mut NativeCtx<'_>, n: i32) -> Result<Value, JavaFault> {
    let m = ctx.machine();
    let class_id = m.class_id("[Ljava/lang/Object;");
    let elem_id = m.class_id("java/lang/Object");
    let r = objmodel::alloc_ref_array(m.memory_mut(), class_id, elem_id, n)
        .map_err(bdj_vm::objects::heap_fault)?;
    Ok(Value::Ref(r))
}

fn element_data(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    owner: &'static str,
) -> Result<JRef, JavaFault> {
    let v = fget(ctx, recv, ELEMENT_DATA, owner)?;
    ref_arr(ctx, &v, "elementData")
}

pub(crate) fn values_equal(
    ctx: &mut NativeCtx<'_>,
    o: &Value,
    elem: &Value,
) -> Result<bool, JavaFault> {
    let (or_, er) = match (o, elem) {
        (Value::Ref(a), Value::Ref(b)) => (*a, *b),
        _ => return Ok(false),
    };
    match (or_.is_null(), er.is_null()) {
        (true, true) => Ok(true),
        (false, false) => {
            let (x, y) = (or_, er);
            if x == y {
                return Ok(true);
            }
            match ctx.call_method(x, "equals", "(Ljava/lang/Object;)Z", std::slice::from_ref(elem)) {
                Ok(Value::Int(i)) => Ok(i != 0),
                Err(JavaFault::NoSuchMethodError { .. }) => Ok(false),
                Err(other) => Err(other),
                Ok(other) => Err(icce(format!("equals returned {other:?}"))),
            }
        }
        _ => Ok(false),
    }
}

fn index_of(
    ctx: &mut NativeCtx<'_>,
    data: &[Value],
    o: &Value,
    from: i32,
) -> Result<i32, JavaFault> {
    for (i, e) in data.iter().enumerate().skip(usize::try_from(from).unwrap_or(0)) {
        if values_equal(ctx, o, e)? {
            return Ok(i as i32);
        }
    }
    Ok(-1)
}

/// For `ArrayList`'s get, set and remove, which the JDK words unlike [`size_shape_fault`].
fn al_range_fault(index: i32, size: i32) -> JavaFault {
    JavaFault::IndexOutOfBoundsMessage {
        what: format!("Index {index} out of bounds for length {size}"),
    }
}

/// For `ArrayList.add(int, E)` and every positional `LinkedList` method.
fn size_shape_fault(index: i32, size: i32) -> JavaFault {
    JavaFault::IndexOutOfBoundsMessage {
        what: format!("Index: {index}, Size: {size}"),
    }
}

pub(crate) fn nse_empty() -> JavaFault {
    JavaFault::NoSuchElement {
        what: String::new(),
    }
}

pub(crate) fn cme() -> JavaFault {
    JavaFault::ConcurrentModification {
        what: String::new(),
    }
}

/// The empty message becomes null in Java.
pub(crate) fn itr_ise() -> JavaFault {
    JavaFault::IllegalStateException {
        what: String::new(),
    }
}

fn alloc_node(ctx: &mut NativeCtx<'_>, item: Value) -> Result<JRef, JavaFault> {
    let n = alloc(ctx, NODE)?;
    fset(ctx, n, ITEM, NODE, item)?;
    Ok(n)
}

fn node_item(ctx: &mut NativeCtx<'_>, n: JRef) -> Result<Value, JavaFault> {
    fget(ctx, n, ITEM, NODE)
}

fn node_next(ctx: &mut NativeCtx<'_>, n: JRef) -> Result<Option<JRef>, JavaFault> {
    match fget(ctx, n, NEXT_NODE, NODE)? {
        Value::Ref(r) if !r.is_null() => Ok(Some(r)),
        Value::Ref(_) => Ok(None),
        _ => Err(icce("node next: expected a reference".into())),
    }
}

fn node_prev(ctx: &mut NativeCtx<'_>, n: JRef) -> Result<Option<JRef>, JavaFault> {
    match fget(ctx, n, PREV, NODE)? {
        Value::Ref(r) if !r.is_null() => Ok(Some(r)),
        Value::Ref(_) => Ok(None),
        _ => Err(icce("node prev: expected a reference".into())),
    }
}

fn node_set_next(ctx: &mut NativeCtx<'_>, n: JRef, v: Value) -> Result<(), JavaFault> {
    fset(ctx, n, NEXT_NODE, NODE, v)
}

fn node_set_prev(ctx: &mut NativeCtx<'_>, n: JRef, v: Value) -> Result<(), JavaFault> {
    fset(ctx, n, PREV, NODE, v)
}

fn ll_size(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<i32, JavaFault> {
    fget_int(ctx, recv, SIZE, LINKED_LIST)
}

fn ll_bump_mod(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<(), JavaFault> {
    let m = fget_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST)?;
    fset_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST, m.wrapping_add(1))
}

fn ll_node_at(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    i: i32,
) -> Result<Option<JRef>, JavaFault> {
    let size = ll_size(ctx, recv)?;
    if i < 0 || i >= size {
        return Err(size_shape_fault(i, size));
    }
    let first = fget_obj(ctx, recv, FIRST, LINKED_LIST)?;
    let last = fget_obj(ctx, recv, LAST, LINKED_LIST)?;
    let half = size / 2;
    if i < half {
        let mut cur = first;
        for _ in 0..i {
            cur = match cur.and_then(|n| node_next(ctx, n).ok()) {
                Some(n) => n,
                None => return Err(icce("LinkedList walk fell off the head".into())),
            };
        }
        Ok(cur)
    } else {
        let mut cur = last;
        for _ in i + 1..size {
            cur = match cur.and_then(|n| node_prev(ctx, n).ok()) {
                Some(n) => n,
                None => return Err(icce("LinkedList walk fell off the tail".into())),
            };
        }
        Ok(cur)
    }
}

fn ll_push_front(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    item: Value,
) -> Result<(), JavaFault> {
    let n = alloc_node(ctx, item)?;
    let first = fget_obj(ctx, recv, FIRST, LINKED_LIST)?;
    node_set_next(ctx, n, Value::Ref(first.unwrap_or(JRef::NULL)))?;
    if let Some(f) = &first {
        node_set_prev(ctx, *f, Value::Ref(n))?;
    }
    fset(ctx, recv, FIRST, LINKED_LIST, Value::Ref(n))?;
    let last = fget_obj(ctx, recv, LAST, LINKED_LIST)?;
    if last.is_none() {
        fset(ctx, recv, LAST, LINKED_LIST, Value::Ref(n))?;
    }
    let size = ll_size(ctx, recv)?;
    fset_int(ctx, recv, SIZE, LINKED_LIST, size + 1)?;
    ll_bump_mod(ctx, recv)
}

fn ll_push_back(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    item: Value,
) -> Result<(), JavaFault> {
    let n = alloc_node(ctx, item)?;
    let last = fget_obj(ctx, recv, LAST, LINKED_LIST)?;
    node_set_prev(ctx, n, Value::Ref(last.unwrap_or(JRef::NULL)))?;
    if let Some(l) = &last {
        node_set_next(ctx, *l, Value::Ref(n))?;
    }
    fset(ctx, recv, LAST, LINKED_LIST, Value::Ref(n))?;
    let first = fget_obj(ctx, recv, FIRST, LINKED_LIST)?;
    if first.is_none() {
        fset(ctx, recv, FIRST, LINKED_LIST, Value::Ref(n))?;
    }
    let size = ll_size(ctx, recv)?;
    fset_int(ctx, recv, SIZE, LINKED_LIST, size + 1)?;
    ll_bump_mod(ctx, recv)
}

fn ll_take_out(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    n: JRef,
) -> Result<(), JavaFault> {
    let prev = node_prev(ctx, n)?;
    let next = node_next(ctx, n)?;
    match &prev {
        Some(p) => node_set_next(ctx, *p, Value::Ref(next.unwrap_or(JRef::NULL)))?,
        None => fset(ctx, recv, FIRST, LINKED_LIST, Value::Ref(next.unwrap_or(JRef::NULL)))?,
    }
    match &next {
        Some(nx) => node_set_prev(ctx, *nx, Value::Ref(prev.unwrap_or(JRef::NULL)))?,
        None => fset(ctx, recv, LAST, LINKED_LIST, Value::Ref(prev.unwrap_or(JRef::NULL)))?,
    }
    let size = ll_size(ctx, recv)?;
    fset_int(ctx, recv, SIZE, LINKED_LIST, size - 1)?;
    ll_bump_mod(ctx, recv)
}

fn ll_get_first(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<Value, JavaFault> {
    let first = fget_obj(ctx, recv, FIRST, LINKED_LIST)?;
    match first {
        Some(n) => node_item(ctx, n),
        None => Err(nse_empty()),
    }
}

fn ll_remove_first(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<Value, JavaFault> {
    let first = fget_obj(ctx, recv, FIRST, LINKED_LIST)?;
    match first {
        Some(n) => {
            let item = node_item(ctx, n)?;
            ll_take_out(ctx, recv, n)?;
            Ok(item)
        }
        None => Err(nse_empty()),
    }
}

fn ll_get_last(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<Value, JavaFault> {
    let n = fget_obj(ctx, recv, LAST, LINKED_LIST)?
        .ok_or_else(nse_empty)?;
    node_item(ctx, n)
}

fn ll_remove_last(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<Value, JavaFault> {
    let n = fget_obj(ctx, recv, LAST, LINKED_LIST)?
        .ok_or_else(nse_empty)?;
    let item = node_item(ctx, n)?;
    ll_take_out(ctx, recv, n)?;
    Ok(item)
}

fn ll_peek(ctx: &mut NativeCtx<'_>, recv: JRef, last: bool) -> Result<Value, JavaFault> {
    let f = if last { LAST } else { FIRST };
    match fget_obj(ctx, recv, f, LINKED_LIST)? {
        Some(n) => node_item(ctx, n),
        None => Ok(Value::Ref(JRef::NULL)),
    }
}

fn ll_poll(ctx: &mut NativeCtx<'_>, recv: JRef, last: bool) -> Result<Value, JavaFault> {
    let f = if last { LAST } else { FIRST };
    match fget_obj(ctx, recv, f, LINKED_LIST)? {
        Some(n) => {
            let item = node_item(ctx, n)?;
            ll_take_out(ctx, recv, n)?;
            Ok(item)
        }
        None => Ok(Value::Ref(JRef::NULL)),
    }
}

fn ll_get(ctx: &mut NativeCtx<'_>, recv: JRef, i: i32) -> Result<Value, JavaFault> {
    match ll_node_at(ctx, recv, i)? {
        Some(n) => node_item(ctx, n),
        None => Err(icce("LinkedList get: node vanished".into())),
    }
}

fn ll_set(ctx: &mut NativeCtx<'_>, recv: JRef, i: i32, v: Value) -> Result<Value, JavaFault> {
    let n = ll_node_at(ctx, recv, i)?
        .ok_or_else(|| icce("LinkedList set: node vanished".into()))?;
    let old = node_item(ctx, n)?;
    fset(ctx, n, ITEM, NODE, v)?;
    Ok(old)
}

fn ll_remove_at(ctx: &mut NativeCtx<'_>, recv: JRef, i: i32) -> Result<Value, JavaFault> {
    let n = ll_node_at(ctx, recv, i)?
        .ok_or_else(|| icce("LinkedList remove(int): node vanished".into()))?;
    let item = node_item(ctx, n)?;
    ll_take_out(ctx, recv, n)?;
    Ok(item)
}

fn ll_add_at(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    i: i32,
    v: Value,
) -> Result<(), JavaFault> {
    let size = ll_size(ctx, recv)?;
    if i < 0 || i > size {
        return Err(size_shape_fault(i, size));
    }
    if i == 0 {
        ll_push_front(ctx, recv, v)
    } else if i == size {
        ll_push_back(ctx, recv, v)
    } else {
        let succ = ll_node_at(ctx, recv, i)?
            .ok_or_else(|| icce("LinkedList add(int,E): node vanished".into()))?;
        let pred = node_prev(ctx, succ)?;
        let n = alloc_node(ctx, v)?;
        node_set_prev(ctx, n, Value::Ref(pred.unwrap_or(JRef::NULL)))?;
        node_set_next(ctx, n, Value::Ref(succ))?;
        match &pred {
            Some(p) => node_set_next(ctx, *p, Value::Ref(n))?,
            None => fset(ctx, recv, FIRST, LINKED_LIST, Value::Ref(n))?,
        }
        node_set_prev(ctx, succ, Value::Ref(n))?;
        let size = ll_size(ctx, recv)?;
        fset_int(ctx, recv, SIZE, LINKED_LIST, size + 1)?;
        ll_bump_mod(ctx, recv)
    }
}

fn ll_remove_obj(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    o: &Value,
) -> Result<bool, JavaFault> {
    let mut cur = fget_obj(ctx, recv, FIRST, LINKED_LIST)?;
    while let Some(n) = cur {
        let item = node_item(ctx, n)?;
        if values_equal(ctx, o, &item)? {
            ll_take_out(ctx, recv, n)?;
            return Ok(true);
        }
        cur = node_next(ctx, n)?;
    }
    Ok(false)
}

fn ll_index_of(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    o: &Value,
    backward: bool,
) -> Result<i32, JavaFault> {
    let (mut i, mut cur) = if backward {
        (ll_size(ctx, recv)? - 1, fget_obj(ctx, recv, LAST, LINKED_LIST)?)
    } else {
        (0, fget_obj(ctx, recv, FIRST, LINKED_LIST)?)
    };
    while let Some(n) = cur {
        let item = node_item(ctx, n)?;
        if values_equal(ctx, o, &item)? {
            return Ok(i);
        }
        (i, cur) = if backward { (i - 1, node_prev(ctx, n)?) } else { (i + 1, node_next(ctx, n)?) };
    }
    Ok(-1)
}

fn ll_elements(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<Vec<Value>, JavaFault> {
    let mut out = Vec::new();
    let mut cur = fget_obj(ctx, recv, FIRST, LINKED_LIST)?;
    while let Some(n) = cur {
        let item;
        (item, cur) = ctx.local_frame(|ctx| Ok::<_, JavaFault>((node_item(ctx, n)?, node_next(ctx, n)?)))?;
        out.push(item);
    }
    Ok(out)
}

fn ll_clone(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<Value, JavaFault> {
    let klass = recv_klass( ctx, recv, "LinkedList.clone")?;
    let layout = ctx.instance_layout(&klass)?;
    let copy = ctx.machine().alloc_instance_obj(&klass, &layout)?;
    for item in ll_elements(ctx, recv)? {
        ll_push_back(ctx,  copy,  item)?;
    }
    let m = fget_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST)?;
    fset_int(ctx, copy, MOD_COUNT, ABSTRACT_LIST, m)?;
    Ok(Value::Ref(copy))
}

fn ll_clear(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<(), JavaFault> {
    fset(ctx, recv, FIRST, LINKED_LIST, Value::Ref(JRef::NULL))?;
    fset(ctx, recv, LAST, LINKED_LIST, Value::Ref(JRef::NULL))?;
    fset_int(ctx, recv, SIZE, LINKED_LIST, 0)?;
    ll_bump_mod(ctx, recv)
}

fn al_size(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<i32, JavaFault> {
    fget_int(ctx, recv, SIZE, ARRAY_LIST)
}

fn al_bump_mod(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<(), JavaFault> {
    let m = fget_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST)?;
    fset_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST, m.wrapping_add(1))
}

/// Room for 10 at first, then half as much again.
fn al_grow_capacity(old: i32, min_capacity: i32) -> i32 {
    if old == 0 {
        return DEFAULT_CAPACITY.max(min_capacity);
    }
    let mut new = old + (old >> 1);
    if new - min_capacity < 0 {
        new = min_capacity;
    }
    new
}

fn al_grow(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    min_capacity: i32,
) -> Result<JRef, JavaFault> {
    let data = element_data(ctx, recv, ARRAY_LIST)?;
    let old = arr_len( ctx,  data);
    if old >= min_capacity {
        return Ok(data);
    }
    let new_cap = al_grow_capacity(old, min_capacity);
    let fresh = new_element_data(ctx, new_cap)?;
    let fresh_arr = ref_arr( ctx, &fresh, "grown elementData")?;
    ctx.machine().copy_ref_slots(data, 0, fresh_arr, 0, old as u32)?;
    fset(ctx, recv, ELEMENT_DATA, ARRAY_LIST, fresh)?;
    Ok(fresh_arr)
}

fn al_elements(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<Vec<Value>, JavaFault> {
    let data = element_data(ctx, recv, ARRAY_LIST)?;
    let size = al_size(ctx, recv)?;
    let mut out = Vec::with_capacity(size as usize);
    for i in 0..size {
        out.push(arr_get( ctx,  data,  i)?);
    }
    Ok(out)
}

fn al_get(ctx: &mut NativeCtx<'_>, recv: JRef, i: i32) -> Result<Value, JavaFault> {
    let size = al_size(ctx, recv)?;
    if i < 0 || i >= size {
        return Err(al_range_fault(i, size));
    }
    let data = element_data(ctx, recv, ARRAY_LIST)?;
    arr_get(ctx, data, i)
}

fn al_set(ctx: &mut NativeCtx<'_>, recv: JRef, i: i32, v: Value) -> Result<Value, JavaFault> {
    let size = al_size(ctx, recv)?;
    if i < 0 || i >= size {
        return Err(al_range_fault(i, size));
    }
    let data = element_data(ctx, recv, ARRAY_LIST)?;
    let old = arr_get( ctx,  data,  i)?;
    arr_set( ctx,  data,  i,  v)?;
    Ok(old)
}

fn al_add(ctx: &mut NativeCtx<'_>, recv: JRef, v: Value) -> Result<bool, JavaFault> {
    let size = al_size(ctx, recv)?;
    al_add_at(ctx, recv, size, v)?;
    Ok(true)
}

fn al_add_at(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    i: i32,
    v: Value,
) -> Result<(), JavaFault> {
    let size = al_size(ctx, recv)?;
    if i < 0 || i > size {
        return Err(size_shape_fault(i, size));
    }
    let data_arr = al_grow(ctx, recv, size + 1)?;
    for k in (i..size).rev() {
        let e = arr_get( ctx,  data_arr,  k)?;
        arr_set( ctx,  data_arr,  k + 1,  e)?;
    }
    arr_set( ctx,  data_arr,  i,  v)?;
    fset_int(ctx, recv, SIZE, ARRAY_LIST, size + 1)?;
    al_bump_mod(ctx, recv)
}

fn al_remove_at(ctx: &mut NativeCtx<'_>, recv: JRef, i: i32) -> Result<Value, JavaFault> {
    let size = al_size(ctx, recv)?;
    if i < 0 || i >= size {
        return Err(al_range_fault(i, size));
    }
    let data = element_data(ctx, recv, ARRAY_LIST)?;
    let removed = arr_get( ctx,  data,  i)?;
    for k in i..size - 1 {
        let e = arr_get( ctx,  data,  k + 1)?;
        arr_set( ctx,  data,  k,  e)?;
    }
    arr_set( ctx,  data,  size - 1,  Value::Ref(JRef::NULL))?;
    fset_int(ctx, recv, SIZE, ARRAY_LIST, size - 1)?;
    al_bump_mod(ctx, recv)?;
    Ok(removed)
}

fn al_remove_obj(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    o: &Value,
) -> Result<bool, JavaFault> {
    let elems = al_elements(ctx, recv)?;
    for (i, e) in elems.iter().enumerate() {
        if values_equal(ctx, o, e)? {
            al_remove_at(ctx, recv, i as i32)?;
            return Ok(true);
        }
    }
    Ok(false)
}

fn al_to_array(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    into: Option<&Value>,
) -> Result<Value, JavaFault> {
    let elems = al_elements(ctx, recv)?;
    elements_to_array(ctx, &elems, into)
}

/// `toArray()` or `toArray(into)`: a big enough `into` is reused, with a null after the last
/// element; otherwise the result is a new array of its class.
fn elements_to_array(
    ctx: &mut NativeCtx<'_>,
    elems: &[Value],
    into: Option<&Value>,
) -> Result<Value, JavaFault> {
    let size = elems.len() as i32;
    let arr = match into {
        None => {
            let fresh = new_element_data(ctx, size)?;
            ref_arr(ctx, &fresh, "toArray")?
        }
        Some(Value::Ref(JRef::NULL)) => return Err(JavaFault::NullPointerException),
        Some(a) => {
            let given = ref_arr(ctx, a, "toArray destination")?;
            let room = arr_len(ctx, given);
            if room < size {
                crate::object::array_like(ctx, given, size)?
            } else {
                if room > size {
                    arr_set(ctx, given, size, Value::Ref(JRef::NULL))?;
                }
                given
            }
        }
    };
    for (i, e) in elems.iter().enumerate() {
        if !ctx.machine().array_accepts(arr, e)? {
            return Err(JavaFault::ArrayStoreException);
        }
        arr_set(ctx, arr, i as i32, e.clone())?;
    }
    Ok(Value::Ref(arr))
}

fn al_clone(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<Value, JavaFault> {
    let klass = recv_klass( ctx, recv, "ArrayList.clone")?;
    let layout = ctx.instance_layout(&klass)?;
    let copy = ctx.machine().alloc_instance_obj(&klass, &layout)?;
    let data = element_data(ctx, recv, ARRAY_LIST)?;
    let data_len = arr_len(ctx, data);
    let fresh = new_element_data(ctx, data_len)?;
    let fresh_arr = ref_arr(ctx, &fresh, "cloned elementData")?;
    ctx.machine().copy_ref_slots(data, 0, fresh_arr, 0, data_len as u32)?;
    fset(ctx, copy, ELEMENT_DATA, ARRAY_LIST, fresh)?;
    let size = al_size(ctx, recv)?;
    fset_int(ctx, copy, SIZE, ARRAY_LIST, size)?;
    let m = fget_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST)?;
    fset_int(ctx, copy, MOD_COUNT, ABSTRACT_LIST, m)?;
    Ok(Value::Ref(copy))
}

fn al_clear(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<(), JavaFault> {
    let data = new_element_data(ctx, 0)?;
    fset(ctx, recv, ELEMENT_DATA, ARRAY_LIST, data)?;
    fset_int(ctx, recv, SIZE, ARRAY_LIST, 0)?;
    al_bump_mod(ctx, recv)
}

fn vec_size(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<i32, JavaFault> {
    fget_int(ctx, recv, ELEMENT_COUNT, VECTOR)
}

fn vec_bump_mod(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<(), JavaFault> {
    let m = fget_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST)?;
    fset_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST, m.wrapping_add(1))
}

fn vec_elements(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<Vec<Value>, JavaFault> {
    let data = element_data(ctx, recv, VECTOR)?;
    let count = vec_size(ctx, recv)?;
    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        out.push(arr_get( ctx,  data,  i)?);
    }
    Ok(out)
}

/// Grows by the capacity increment, or doubles when that is not positive.
fn vec_grow(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    min_capacity: i32,
) -> Result<JRef, JavaFault> {
    let data = element_data(ctx, recv, VECTOR)?;
    let old = arr_len( ctx,  data);
    if old >= min_capacity {
        return Ok(data);
    }
    let count = vec_size(ctx, recv)?;
    let inc = fget_int(ctx, recv, CAPACITY_INCREMENT, VECTOR)?;
    let grown = if inc > 0 {
        (count + inc).max(min_capacity)
    } else {
        (count.saturating_mul(2)).max(min_capacity).max(1)
    };
    let fresh = new_element_data(ctx, grown)?;
    let fresh_arr = ref_arr( ctx, &fresh, "grown elementData")?;
    ctx.machine().copy_ref_slots(data, 0, fresh_arr, 0, old as u32)?;
    fset(ctx, recv, ELEMENT_DATA, VECTOR, fresh)?;
    Ok(fresh_arr)
}

/// As in the JDK, a negative index is reported against the capacity, not the size.
fn vec_get(ctx: &mut NativeCtx<'_>, recv: JRef, i: i32) -> Result<Value, JavaFault> {
    let data = element_data(ctx, recv, VECTOR)?;
    let count = vec_size(ctx, recv)?;
    let cap = arr_len( ctx,  data);
    if i < 0 {
        return Err(JavaFault::ArrayIndexOutOfBounds {
            index: i,
            length: cap,
        });
    }
    if i >= count {
        return Err(JavaFault::ArrayCopyOutOfBounds {
            what: format!("Array index out of range: {i}"),
        });
    }
    arr_get( ctx,  data,  i)
}

fn vec_element_at(ctx: &mut NativeCtx<'_>, recv: JRef, i: i32) -> Result<Value, JavaFault> {
    let data = element_data(ctx, recv, VECTOR)?;
    let count = vec_size(ctx, recv)?;
    let cap = arr_len( ctx,  data);
    if i < 0 {
        return Err(JavaFault::ArrayIndexOutOfBounds {
            index: i,
            length: cap,
        });
    }
    if i >= count {
        // `ArrayCopyOutOfBounds` throws `ArrayIndexOutOfBoundsException` with this message as it
        // is.
        return Err(JavaFault::ArrayCopyOutOfBounds {
            what: format!("{i} >= {count}"),
        });
    }
    arr_get( ctx,  data,  i)
}

fn vec_add_check(i: i32, count: i32, cap: i32) -> Result<(), JavaFault> {
    if i > count {
        return Err(JavaFault::ArrayCopyOutOfBounds {
            what: format!("{i} > {count}"),
        });
    }
    if i < 0 {
        return Err(JavaFault::ArrayCopyOutOfBounds {
            what: format!(
                "arraycopy: source index {i} out of bounds for object array[{cap}]"
            ),
        });
    }
    Ok(())
}

fn vec_remove_at(ctx: &mut NativeCtx<'_>, recv: JRef, i: i32) -> Result<Value, JavaFault> {
    let data = element_data(ctx, recv, VECTOR)?;
    let count = vec_size(ctx, recv)?;
    if i >= count {
        return Err(JavaFault::ArrayCopyOutOfBounds {
            what: format!("{i} >= {count}"),
        });
    }
    if i < 0 {
        return Err(JavaFault::ArrayCopyOutOfBounds {
            what: format!("Array index out of range: {i}"),
        });
    }
    let removed = arr_get( ctx,  data,  i)?;
    for k in i..count - 1 {
        let e = arr_get( ctx,  data,  k + 1)?;
        arr_set( ctx,  data,  k,  e)?;
    }
    arr_set( ctx,  data,  count - 1,  Value::Ref(JRef::NULL))?;
    fset_int(ctx, recv, ELEMENT_COUNT, VECTOR, count - 1)?;
    vec_bump_mod(ctx, recv)?;
    Ok(removed)
}

fn vec_insert_at(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    i: i32,
    v: Value,
) -> Result<(), JavaFault> {
    let data = element_data(ctx, recv, VECTOR)?;
    let count = vec_size(ctx, recv)?;
    let cap = arr_len( ctx,  data);
    vec_add_check(i, count, cap)?;
    let data_arr = vec_grow(ctx, recv, count + 1)?;
    for k in (i..count).rev() {
        let e = arr_get( ctx,  data_arr,  k)?;
        arr_set( ctx,  data_arr,  k + 1,  e)?;
    }
    arr_set( ctx,  data_arr,  i,  v)?;
    fset_int(ctx, recv, ELEMENT_COUNT, VECTOR, count + 1)?;
    vec_bump_mod(ctx, recv)
}

fn vec_add_element(ctx: &mut NativeCtx<'_>, recv: JRef, v: Value) -> Result<(), JavaFault> {
    let count = vec_size(ctx, recv)?;
    vec_grow(ctx, recv, count + 1)?;
    let data = element_data(ctx, recv, VECTOR)?;
    arr_set( ctx,  data,  count,  v)?;
    fset_int(ctx, recv, ELEMENT_COUNT, VECTOR, count + 1)?;
    vec_bump_mod(ctx, recv)
}

fn vec_remove_element(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    o: &Value,
) -> Result<bool, JavaFault> {
    let elems = vec_elements(ctx, recv)?;
    for (i, e) in elems.iter().enumerate() {
        if values_equal(ctx, o, e)? {
            vec_remove_at(ctx, recv, i as i32)?;
            return Ok(true);
        }
    }
    Ok(false)
}

fn vec_set_size(ctx: &mut NativeCtx<'_>, recv: JRef, n: i32) -> Result<(), JavaFault> {
    let data = element_data(ctx, recv, VECTOR)?;
    let cap = arr_len( ctx,  data);
    let count = vec_size(ctx, recv)?;
    if n < 0 {
        return Err(JavaFault::ArrayIndexOutOfBounds {
            index: n,
            length: cap,
        });
    }
    if n > count {
        vec_grow(ctx, recv, n)?;
    } else {
        // Cleared so the dropped elements can be collected.
        let data = element_data(ctx, recv, VECTOR)?;
        for i in n..count {
            arr_set( ctx,  data,  i,  Value::Ref(JRef::NULL))?;
        }
    }
    fset_int(ctx, recv, ELEMENT_COUNT, VECTOR, n)?;
    vec_bump_mod(ctx, recv)
}

fn vec_trim_to_size(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<(), JavaFault> {
    let data = element_data(ctx, recv, VECTOR)?;
    let count = vec_size(ctx, recv)?;
    let fresh = new_element_data(ctx, count)?;
    let fresh_arr = ref_arr( ctx, &fresh, "trimmed elementData")?;
    ctx.machine().copy_ref_slots(data, 0, fresh_arr, 0, count as u32)?;
    fset(ctx, recv, ELEMENT_DATA, VECTOR, fresh)
}

fn vec_clone(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<Value, JavaFault> {
    let klass = recv_klass( ctx, recv, "Vector.clone")?;
    let layout = ctx.instance_layout(&klass)?;
    let copy = ctx.machine().alloc_instance_obj(&klass, &layout)?;
    let data = element_data(ctx, recv, VECTOR)?;
    let data_len = arr_len(ctx, data);
    let fresh = new_element_data(ctx, data_len)?;
    let fresh_arr = ref_arr(ctx, &fresh, "cloned elementData")?;
    ctx.machine().copy_ref_slots(data, 0, fresh_arr, 0, data_len as u32)?;
    fset(ctx, copy, ELEMENT_DATA, VECTOR, fresh)?;
    let count = vec_size(ctx, recv)?;
    fset_int(ctx, copy, ELEMENT_COUNT, VECTOR, count)?;
    let inc = fget_int(ctx, recv, CAPACITY_INCREMENT, VECTOR)?;
    fset_int(ctx, copy, CAPACITY_INCREMENT, VECTOR, inc)?;
    let m = fget_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST)?;
    fset_int(ctx, copy, MOD_COUNT, ABSTRACT_LIST, m)?;
    Ok(Value::Ref(copy))
}

fn vec_clear(ctx: &mut NativeCtx<'_>, recv: JRef) -> Result<(), JavaFault> {
    // The capacity stays, but the elements must be collectable.
    let data = element_data(ctx, recv, VECTOR)?;
    let count = vec_size(ctx, recv)?;
    for i in 0..count {
        arr_set( ctx,  data,  i,  Value::Ref(JRef::NULL))?;
    }
    fset_int(ctx, recv, ELEMENT_COUNT, VECTOR, 0)?;
    vec_bump_mod(ctx, recv)
}

fn vec_to_array(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    into: Option<&Value>,
) -> Result<Value, JavaFault> {
    let elems = vec_elements(ctx, recv)?;
    elements_to_array(ctx, &elems, into)
}

fn alloc_array_itr(
    ctx: &mut NativeCtx<'_>,
    cls: &'static str,
    this0: (&'static str, &'static str),
    list: JRef,
) -> Result<JRef, JavaFault> {
    let itr = alloc(ctx, cls)?;
    fset(ctx, itr, this0, cls, Value::Ref(list))?;
    fset_int(ctx, itr, AT, cls, 0)?;
    fset_int(ctx, itr, GIVEN, cls, -1)?;
    let m = fget_int(ctx, list, MOD_COUNT, ABSTRACT_LIST)?;
    fset_int(ctx, itr, CHANGES, cls, m)?;
    Ok(itr)
}

fn itr_check_cme(
    ctx: &mut NativeCtx<'_>,
    itr: JRef,
    cls: &'static str,
) -> Result<(), JavaFault> {
    let expected = fget_int(ctx, itr, CHANGES, cls)?;
    let list = match fget_obj(ctx, itr, this0_of(cls)?, cls)? {
        Some(l) => l,
        None => return Err(icce(format!("{cls}: iterator lost its list"))),
    };
    let actual = fget_int(ctx, list, MOD_COUNT, ABSTRACT_LIST)?;
    if expected != actual {
        return Err(cme());
    }
    Ok(())
}

fn this0_of(cls: &str) -> Result<(&str, &str), JavaFault> {
    match cls {
        AL_ISTR | AL_LISTR => Ok(THIS0_AL),
        LL_ISTR | LL_LISTR => Ok(THIS0_LL),
        V_ISTR | V_LISTR => Ok(THIS0_V),
        other => Err(icce(format!("{other}: not an iterator class"))),
    }
}

fn alloc_node_itr(
    ctx: &mut NativeCtx<'_>,
    cls: &'static str,
    list: JRef,
    start: Option<JRef>,
    next_index: Option<i32>,
) -> Result<JRef, JavaFault> {
    let itr = alloc(ctx, cls)?;
    fset(ctx, itr, THIS0_LL, cls, Value::Ref(list))?;
    fset(ctx, itr, NEXT_NODE, cls, Value::Ref(start.unwrap_or(JRef::NULL)))?;
    fset(ctx, itr, GIVEN_NODE, cls, Value::Ref(JRef::NULL))?;
    if let Some(ni) = next_index {
        fset_int(ctx, itr, INDEX, cls, ni)?;
    }
    let m = fget_int(ctx, list, MOD_COUNT, ABSTRACT_LIST)?;
    fset_int(ctx, itr, CHANGES, cls, m)?;
    Ok(itr)
}

fn ll_itr_list(
    ctx: &mut NativeCtx<'_>,
    itr: JRef,
    cls: &'static str,
) -> Result<JRef, JavaFault> {
    match fget_obj(ctx, itr, THIS0_LL, cls)? {
        Some(l) => Ok(l),
        None => Err(icce(format!("{cls}: iterator lost its list"))),
    }
}

fn ll_itr_check(
    ctx: &mut NativeCtx<'_>,
    itr: JRef,
    cls: &'static str,
) -> Result<(), JavaFault> {
    let expected = fget_int(ctx, itr, CHANGES, cls)?;
    let list = ll_itr_list(ctx, itr, cls)?;
    let actual = fget_int(ctx,  list,  MOD_COUNT,  ABSTRACT_LIST)?;
    if expected != actual {
        return Err(cme());
    }
    Ok(())
}

fn array_itr_next(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
    list_owner: &'static str,
    size_field: (&'static str, &'static str),
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "Iterator.next")?;
    itr_check_cme(ctx, itr, cls)?;
    let list = match fget_obj(ctx, itr, this0_of(cls)?, cls)? {
        Some(l) => l,
        None => return Err(icce(format!("{cls}: iterator lost its list"))),
    };
    let cursor = fget_int(ctx,  itr,  AT,  cls)?;
    let size = fget_int(ctx,  list,  size_field,  list_owner)?;
    if cursor >= size {
        return Err(nse_empty());
    }
    fset_int(ctx, itr, GIVEN, cls, cursor)?;
    fset_int(ctx, itr, AT, cls, cursor + 1)?;
    let elem = match list_element(ctx, list, list_owner, cursor)? {
        Some(v) => v,
        None => return Err(icce(format!("{cls}: element vanished"))),
    };
    Ok(Some(elem))
}

fn list_element(
    ctx: &mut NativeCtx<'_>,
    list: JRef,
    owner: &'static str,
    i: i32,
) -> Result<Option<Value>, JavaFault> {
    let data = element_data(ctx, list, owner)?;
    if i < 0 || i >= arr_len( ctx,  data) {
        return Ok(None);
    }
    Ok(Some(arr_get( ctx,  data,  i)?))
}

fn array_itr_remove(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
    vector: bool,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "Iterator.remove")?;
    let last = fget_int(ctx,  itr,  GIVEN,  cls)?;
    if last < 0 {
        return Err(itr_ise());
    }
    itr_check_cme(ctx, itr, cls)?;
    let list = match fget_obj(ctx, itr, this0_of(cls)?, cls)? {
        Some(l) => l,
        None => return Err(icce(format!("{cls}: iterator lost its list"))),
    };
    if vector {
        vec_remove_at(ctx,  list,  last)?;
    } else {
        al_remove_at(ctx,  list,  last)?;
    }
    // The iterator's own removal must not fail the next `next()`.
    fset_int(ctx, itr, AT, cls, last)?;
    fset_int(ctx, itr, GIVEN, cls, -1)?;
    let m = fget_int(ctx,  list,  MOD_COUNT,  ABSTRACT_LIST)?;
    fset_int(ctx, itr, CHANGES, cls, m)?;
    Ok(None)
}

fn li_previous(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
    list_owner: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.previous")?;
    itr_check_cme(ctx, itr, cls)?;
    let cursor = fget_int(ctx,  itr,  AT,  cls)?;
    if cursor == 0 {
        return Err(nse_empty());
    }
    let last = cursor - 1;
    fset_int(ctx, itr, AT, cls, last)?;
    fset_int(ctx, itr, GIVEN, cls, last)?;
    let list = match fget_obj(ctx, itr, this0_of(cls)?, cls)? {
        Some(l) => l,
        None => return Err(icce(format!("{cls}: iterator lost its list"))),
    };
    match list_element(ctx, list, list_owner, last)? {
        Some(v) => Ok(Some(v)),
        None => Err(icce(format!("{cls}: element vanished"))),
    }
}

fn li_set(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
    list_owner: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.set")?;
    let last = fget_int(ctx,  itr,  GIVEN,  cls)?;
    if last < 0 {
        return Err(itr_ise());
    }
    itr_check_cme(ctx, itr, cls)?;
    let list = match fget_obj(ctx, itr, this0_of(cls)?, cls)? {
        Some(l) => l,
        None => return Err(icce(format!("{cls}: iterator lost its list"))),
    };
    let v = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    if list_owner == VECTOR {
        vec_set_at(ctx,  list,  last,  v)?;
    } else {
        let data = element_data(ctx,  list,  list_owner)?;
        arr_set( ctx,  data,  last,  v)?;
    }
    Ok(None)
}

fn vec_set_at(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    i: i32,
    v: Value,
) -> Result<(), JavaFault> {
    let data = element_data(ctx, recv, VECTOR)?;
    arr_set( ctx,  data,  i,  v)
}

fn li_add(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
    vector: bool,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.add")?;
    let cursor = fget_int(ctx, itr, AT, cls)?;
    itr_check_cme(ctx, itr, cls)?;
    let list = match fget_obj(ctx, itr, this0_of(cls)?, cls)? {
        Some(l) => l,
        None => return Err(icce(format!("{cls}: iterator lost its list"))),
    };
    let v = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    if vector {
        vec_insert_at(ctx, list, cursor, v)?;
    } else {
        al_add_at(ctx, list, cursor, v)?;
    }
    fset_int(ctx, itr, AT, cls, cursor + 1)?;
    fset_int(ctx, itr, GIVEN, cls, -1)?;
    let m = fget_int(ctx,  list,  MOD_COUNT,  ABSTRACT_LIST)?;
    fset_int(ctx, itr, CHANGES, cls, m)?;
    Ok(None)
}


fn li_next_index(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.nextIndex")?;
    let c = fget_int(ctx,  itr,  AT,  cls)?;
    Ok(Some(Value::Int(c)))
}

fn li_previous_index(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.previousIndex")?;
    let cursor = fget_int(ctx, itr, AT, cls)?;
    Ok(Some(Value::Int(cursor - 1)))
}

fn array_itr_has_next(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
    list_owner: &'static str,
    size_field: (&'static str, &'static str),
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "Iterator.hasNext")?;
    let list = match fget_obj(ctx, itr, this0_of(cls)?, cls)? {
        Some(l) => l,
        None => return Err(icce(format!("{cls}: iterator lost its list"))),
    };
    let cursor = fget_int(ctx,  itr,  AT,  cls)?;
    let size = fget_int(ctx,  list,  size_field,  list_owner)?;
    // As in the JDK, only `next` checks for concurrent modification.
    Ok(Some(Value::Int(i32::from(cursor != size))))
}

fn array_itr_has_previous(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.hasPrevious")?;
    let cursor = fget_int(ctx,  itr,  AT,  cls)?;
    Ok(Some(Value::Int(i32::from(cursor != 0))))
}

fn ll_itr_next(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "Iterator.next")?;
    ll_itr_check(ctx, itr, cls)?;
    let next = fget_obj(ctx, itr, NEXT_NODE, cls)?
        .ok_or_else(nse_empty)?;
    let item = node_item(ctx, next)?;
    fset(ctx, itr, GIVEN_NODE, cls, Value::Ref(next))?;
    let nn = node_next(ctx, next)?;
    fset(ctx, itr, NEXT_NODE, cls, Value::Ref(nn.unwrap_or(JRef::NULL)))?;
    let ni = fget_int(ctx,  itr,  INDEX,  cls)?;
    fset_int(ctx, itr, INDEX, cls, ni + 1)?;
    Ok(Some(item))
}

fn ll_itr_has_next(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "Iterator.hasNext")?;
    let has = fget_obj(ctx, itr, NEXT_NODE, cls)?.is_some();
    Ok(Some(Value::Int(i32::from(has))))
}

fn ll_itr_remove(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "Iterator.remove")?;
    let last = fget_obj(ctx, itr, GIVEN_NODE, cls)?;
    let n = match last {
        Some(n) => n,
        None => return Err(itr_ise()),
    };
    ll_itr_check(ctx, itr, cls)?;
    let list = ll_itr_list(ctx, itr, cls)?;
    if fget_obj(ctx, itr, NEXT_NODE, cls)? == Some(n) {
        // `previous` returned it: the cursor is already before it.
        let after = node_next(ctx, n)?;
        fset(ctx, itr, NEXT_NODE, cls, Value::Ref(after.unwrap_or(JRef::NULL)))?;
    } else {
        let ni = fget_int(ctx,  itr,  INDEX,  cls)?;
        fset_int(ctx, itr, INDEX, cls, ni - 1)?;
    }
    ll_take_out(ctx,  list,  n)?;
    fset(ctx, itr, GIVEN_NODE, cls, Value::Ref(JRef::NULL))?;
    let m = fget_int(ctx,  list,  MOD_COUNT,  ABSTRACT_LIST)?;
    fset_int(ctx, itr, CHANGES, cls, m)?;
    Ok(None)
}

fn ll_li_previous(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.previous")?;
    ll_itr_check(ctx, itr, cls)?;
    let ni = fget_int(ctx,  itr,  INDEX,  cls)?;
    if ni == 0 {
        return Err(nse_empty());
    }
    let list = ll_itr_list(ctx, itr, cls)?;
    let next = fget_obj(ctx, itr, NEXT_NODE, cls)?;
    let target = match &next {
        Some(n) => node_prev(ctx, *n)?,
        None => fget_obj(ctx, list, LAST, LINKED_LIST)?,
    };
    let n = match target {
        Some(n) => n,
        None => return Err(icce("LinkedList ListIterator.previous fell off".into())),
    };
    let item = node_item(ctx, n)?;
    fset(ctx, itr, NEXT_NODE, cls, Value::Ref(n))?;
    fset(ctx, itr, GIVEN_NODE, cls, Value::Ref(n))?;
    fset_int(ctx, itr, INDEX, cls, ni - 1)?;
    Ok(Some(item))
}

fn ll_li_has_previous(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.hasPrevious")?;
    let ni = fget_int(ctx,  itr,  INDEX,  cls)?;
    Ok(Some(Value::Int(i32::from(ni > 0))))
}

fn ll_li_set(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.set")?;
    let last = fget_obj(ctx, itr, GIVEN_NODE, cls)?;
    let n = match last {
        Some(n) => n,
        None => return Err(itr_ise()),
    };
    ll_itr_check(ctx, itr, cls)?;
    let v = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    fset(ctx, n, ITEM, NODE, v)?;
    Ok(None)
}

fn ll_li_add(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.add")?;
    ll_itr_check(ctx, itr, cls)?;
    let list = ll_itr_list(ctx, itr, cls)?;
    let ni = fget_int(ctx,  itr,  INDEX,  cls)?;
    let v = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    ll_add_at(ctx,  list,  ni,  v)?;
    fset_int(ctx, itr, INDEX, cls, ni + 1)?;
    fset(ctx, itr, GIVEN_NODE, cls, Value::Ref(JRef::NULL))?;
    let m = fget_int(ctx,  list,  MOD_COUNT,  ABSTRACT_LIST)?;
    fset_int(ctx, itr, CHANGES, cls, m)?;
    Ok(None)
}

fn ll_li_next_index(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.nextIndex")?;
    let ni = fget_int(ctx,  itr,  INDEX,  cls)?;
    Ok(Some(Value::Int(ni)))
}

fn ll_li_previous_index(
    ctx: &mut NativeCtx<'_>,
    args: &[Value],
    cls: &'static str,
) -> Result<Option<Value>, JavaFault> {
    let itr = inst_recv( ctx, args, "ListIterator.previousIndex")?;
    let ni = fget_int(ctx,  itr,  INDEX,  cls)?;
    Ok(Some(Value::Int(ni - 1)))
}

fn al_list_iterator_at(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    at: Option<i32>,
) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "ArrayList.listIterator")?;
    let size = al_size(ctx,  recv)?;
    let i = at.unwrap_or(0);
    if i < 0 || i > size {
        return Err(size_shape_fault(i, size));
    }
    let itr = alloc_array_itr(ctx, AL_LISTR, THIS0_AL, recv)?;
    fset_int(ctx, itr, AT, AL_LISTR, i)?;
    Ok(Some(Value::Ref(itr)))
}


fn vec_list_iterator_at(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    at: Option<i32>,
) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Vector.listIterator")?;
    let count = vec_size(ctx,  recv)?;
    let i = at.unwrap_or(0);
    // `Vector` leaves the size out of this message.
    if i < 0 || i > count {
        return Err(JavaFault::IndexOutOfBoundsMessage {
            what: format!("Index: {i}"),
        });
    }
    let itr = alloc_array_itr(ctx, V_LISTR, THIS0_V, recv)?;
    fset_int(ctx, itr, AT, V_LISTR, i)?;
    Ok(Some(Value::Ref(itr)))
}


fn ll_list_iterator_at(
    args: &[Value],
    ctx: &mut NativeCtx<'_>,
    at: Option<i32>,
) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "LinkedList.listIterator")?;
    let size = ll_size(ctx,  recv)?;
    let i = at.unwrap_or(0);
    if i < 0 || i > size {
        return Err(size_shape_fault(i, size));
    }
    let start = if i == size {
        None
    } else {
        ll_node_at(ctx,  recv,  i)?
    };
    let itr = alloc_node_itr(ctx, LL_LISTR, recv, start, Some(i))?;
    Ok(Some(Value::Ref(itr)))
}


fn enum_has_more(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let e = inst_recv( ctx, args, "Enumeration.hasMoreElements")?;
    let v = match fget_obj(ctx, e, THIS0_V, V_ENUM)? {
        Some(v) => v,
        None => return Err(icce("Vector$1: enumeration lost its vector".into())),
    };
    let cursor = fget_int(ctx,  e,  AT,  V_ENUM)?;
    let count = vec_size(ctx,  v)?;
    // The enumeration is live: it sees elements added after `elements()`.
    Ok(Some(Value::Int(i32::from(cursor < count))))
}

fn enum_next(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let e = inst_recv( ctx, args, "Enumeration.nextElement")?;
    let v = match fget_obj(ctx, e, THIS0_V, V_ENUM)? {
        Some(v) => v,
        None => return Err(icce("Vector$1: enumeration lost its vector".into())),
    };
    let cursor = fget_int(ctx,  e,  AT,  V_ENUM)?;
    let count = vec_size(ctx,  v)?;
    if cursor >= count {
        return Err(JavaFault::NoSuchElement {
            what: "Vector Enumeration".to_string(),
        });
    }
    fset_int(ctx, e, AT, V_ENUM, cursor + 1)?;
    let data = element_data(ctx,  v,  VECTOR)?;
    arr_get( ctx,  data,  cursor).map(Some)
}

fn event_ctor(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "EventObject.<init>")?;
    let src = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    if matches!(src, Value::Ref(JRef::NULL)) {
        return Err(JavaFault::IllegalArgumentException {
            what: "null source".to_string(),
        });
    }
    fset(ctx, recv, SOURCE, EVENT_OBJECT, src)?;
    Ok(None)
}

fn event_get_source(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "EventObject.getSource")?;
    Ok(Some(fget(ctx,  recv,  SOURCE,  EVENT_OBJECT)?))
}

fn event_to_string(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "EventObject.toString")?;
    let klass = recv_klass( ctx,  recv,  "EventObject.toString")?;
    let src = fget_obj(ctx, recv, SOURCE, EVENT_OBJECT)?;
    let rendered = match &src {
        Some(s) => match ctx.call_method(*s, "toString", "()Ljava/lang/String;", &[]) {
            Ok(Value::Ref(sv)) => bdj_vm::objects::str_from_utf16(&str_units(ctx, sv)),
            Ok(_) => "null".to_string(),
            Err(JavaFault::NoSuchMethodError { .. }) => {
                let dot = klass.name.replace('/', ".");
                format!("{dot}@{:x}", ctx.identity_hash(*s) as u32)
            }
            Err(other) => return Err(other),
        },
        None => "null".to_string(),
    };
    let dot = klass.name.replace('/', ".");
    str_value(ctx, &format!("{dot}[source={rendered}]")).map(Some)
}

/// Empty when the object is not a string.
pub(crate) fn str_units(ctx: &mut NativeCtx<'_>, obj: JRef) -> Vec<u16> {
    ctx.machine().str_units_of(obj).unwrap_or_default()
}

fn al_ctor_empty(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "ArrayList.<init>()V")?;
    let data = new_element_data(ctx, 0)?;
    fset(ctx, recv, ELEMENT_DATA, ARRAY_LIST, data)?;
    fset_int(ctx, recv, SIZE, ARRAY_LIST, 0)?;
    fset_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST, 0)?;
    Ok(None)
}

fn al_ctor_int(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "ArrayList.<init>(I)V")?;
    let n = i32_at(args, 1, "ArrayList.<init>(I)V")?;
    if n < 0 {
        return Err(JavaFault::IllegalArgumentException {
            what: format!("Illegal Capacity: {n}"),
        });
    }
    let data = new_element_data(ctx, n)?;
    fset(ctx, recv, ELEMENT_DATA, ARRAY_LIST, data)?;
    fset_int(ctx, recv, SIZE, ARRAY_LIST, 0)?;
    fset_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST, 0)?;
    Ok(None)
}

fn ll_ctor_empty(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "LinkedList.<init>()V")?;
    fset_int(ctx, recv, SIZE, LINKED_LIST, 0)?;
    Ok(None)
}

fn vec_ctor_int(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Vector.<init>(I)V")?;
    let n = i32_at(args, 1, "Vector.<init>(I)V")?;
    if n < 0 {
        return Err(JavaFault::IllegalArgumentException {
            what: format!("Illegal Capacity: {n}"),
        });
    }
    let data = new_element_data(ctx, n)?;
    fset(ctx, recv, ELEMENT_DATA, VECTOR, data)?;
    fset_int(ctx, recv, ELEMENT_COUNT, VECTOR, 0)?;
    fset_int(ctx, recv, CAPACITY_INCREMENT, VECTOR, 0)?;
    fset_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST, 0)?;
    Ok(None)
}

fn vec_ctor_int_int(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Vector.<init>(II)V")?;
    let n = i32_at(args, 1, "Vector.<init>(II)V")?;
    let inc = i32_at(args, 2, "Vector.<init>(II)V")?;
    if n < 0 {
        return Err(JavaFault::IllegalArgumentException {
            what: format!("Illegal Capacity: {n}"),
        });
    }
    // A zero or negative increment means the capacity doubles.
    let data = new_element_data(ctx, n)?;
    fset(ctx, recv, ELEMENT_DATA, VECTOR, data)?;
    fset_int(ctx, recv, ELEMENT_COUNT, VECTOR, 0)?;
    fset_int(ctx, recv, CAPACITY_INCREMENT, VECTOR, inc)?;
    fset_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST, 0)?;
    Ok(None)
}

fn vec_ctor_collection(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Vector.<init>(Collection)V")?;
    let coll = args.get(1).cloned().unwrap_or(Value::Ref(JRef::NULL));
    if as_inst( ctx, &coll).is_none() {
        return Err(JavaFault::NullPointerException);
    }
    let size = match crate::maps::call_obj(ctx, &coll, "size", "()I", &[])? {
        Value::Int(n) => n.max(0),
        _ => 0,
    };
    let data = new_element_data(ctx, size)?;
    fset(ctx, recv, ELEMENT_DATA, VECTOR, data)?;
    fset_int(ctx, recv, ELEMENT_COUNT, VECTOR, 0)?;
    fset_int(ctx, recv, CAPACITY_INCREMENT, VECTOR, 0)?;
    fset_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST, 0)?;
    let it = ctx.call_method(
        match &coll {
            Value::Ref(c) => *c,
            _ => unreachable!(),
        },
        "iterator",
        "()Ljava/util/Iterator;",
        &[],
    )?;
    let it_ref = match &it {
        Value::Ref(o) => *o,
        _ => {
            return Err(JavaFault::NullPointerException);
        }
    };
    loop {
        let has = ctx.call_method(it_ref, "hasNext", "()Z", &[])?;
        if !matches!(has, Value::Int(1)) {
            break;
        }
        let e = ctx.call_method(it_ref, "next", "()Ljava/lang/Object;", &[])?;
        vec_add_element(ctx,  recv,  e)?;
    }
    Ok(None)
}

macro_rules! entry {
    ($name:ident, $what:expr, $body:expr) => {
        fn $name(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
            let recv = inst_recv( ctx, args, $what)?;
            let f = $body;
            f(args, recv, ctx).map(Some)
        }
    };
}

pub(crate) fn arg_at(args: &[Value], i: usize) -> Value {
    args.get(i).cloned().unwrap_or(Value::Ref(JRef::NULL))
}

pub(crate) fn i32_at(args: &[Value], i: usize, what: &str) -> Result<i32, JavaFault> {
    match args.get(i) {
        Some(Value::Int(v)) => Ok(*v),
        Some(other) => Err(icce(format!("{what}: arg {i} is {other:?}, want int"))),
        None => Err(icce(format!("{what}: missing arg {i}"))),
    }
}

entry!(al_add_e, "ArrayList.add", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    al_add(&mut *c, r, arg_at(args, 1)).map(|b| Value::Int(i32::from(b)))
});
entry!(al_get_e, "ArrayList.get", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    al_get(&mut *c, r, i32_at(args, 1, "ArrayList.get")?)
});
entry!(al_set_e, "ArrayList.set", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    al_set(&mut *c, r, i32_at(args, 1, "ArrayList.set")?, arg_at(args, 2))
});
entry!(al_add_at_e, "ArrayList.add(int,Object)", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    al_add_at(&mut *c, r, i32_at(args, 1, "ArrayList.add(int,Object)")?, arg_at(args, 2))
        .map(|()| Value::Ref(JRef::NULL))
});
entry!(al_remove_at_e, "ArrayList.remove(int)", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    al_remove_at(&mut *c, r, i32_at(args, 1, "ArrayList.remove(int)")?)
});
entry!(al_remove_e, "ArrayList.remove(Object)", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    al_remove_obj(&mut *c, r, &arg_at(args, 1)).map(|b| Value::Int(i32::from(b)))
});
entry!(al_size_e, "ArrayList.size", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| al_size(&mut *c, r).map(Value::Int));
entry!(al_is_empty_e, "ArrayList.isEmpty", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    al_size(&mut *c, r).map(|s| Value::Int(i32::from(s == 0)))
});
entry!(al_clear_e, "ArrayList.clear", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| al_clear(&mut *c, r).map(|()| Value::Ref(JRef::NULL)));
entry!(al_contains_e, "ArrayList.contains", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let o = al_elements(&mut *c, r)?;
    index_of(&mut *c, &o, &arg_at(args, 1), 0).map(|i| Value::Int(i32::from(i >= 0)))
});
entry!(al_index_of_e, "ArrayList.indexOf", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let o = al_elements(&mut *c, r)?;
    index_of(&mut *c, &o, &arg_at(args, 1), 0).map(Value::Int)
});
entry!(al_last_index_of_e, "ArrayList.lastIndexOf", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let o = al_elements(&mut *c, r)?;
    let needle = arg_at(args, 1);
    let mut found = -1;
    for (i, e) in o.iter().enumerate() {
        if values_equal(&mut *c, &needle, e)? {
            found = i as i32;
        }
    }
    Ok(Value::Int(found))
});
entry!(al_to_array_e, "ArrayList.toArray", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    al_to_array(&mut *c, r, Some(&arg_at(args, 1)))
});
entry!(al_clone_e, "ArrayList.clone", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| al_clone(&mut *c, r));
entry!(al_iterator_e, "ArrayList.iterator", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let itr = alloc_array_itr(&mut *c, AL_ISTR, THIS0_AL, r)?;
    Ok(Value::Ref(itr))
});

entry!(ll_add_e, "LinkedList.add", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_push_back(&mut *c, r, arg_at(args, 1)).map(|()| Value::Int(1))
});
entry!(ll_add_first_e, "LinkedList.addFirst", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_push_front(&mut *c, r, arg_at(args, 1)).map(|()| Value::Ref(JRef::NULL))
});
entry!(ll_add_last_e, "LinkedList.addLast", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_push_back(&mut *c, r, arg_at(args, 1)).map(|()| Value::Ref(JRef::NULL))
});
entry!(ll_offer_e, "LinkedList.offer", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_push_back(&mut *c, r, arg_at(args, 1)).map(|()| Value::Int(1))
});
entry!(ll_offer_first_e, "LinkedList.offerFirst", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_push_front(&mut *c, r, arg_at(args, 1)).map(|()| Value::Int(1))
});
entry!(ll_offer_last_e, "LinkedList.offerLast", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_push_back(&mut *c, r, arg_at(args, 1)).map(|()| Value::Int(1))
});
entry!(ll_push_e, "LinkedList.push", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_push_front(&mut *c, r, arg_at(args, 1)).map(|()| Value::Ref(JRef::NULL))
});
entry!(ll_get_first_e, "LinkedList.getFirst", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_get_first(&mut *c, r));
entry!(ll_get_last_e, "LinkedList.getLast", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_get_last(&mut *c, r));
entry!(ll_element_e, "LinkedList.element", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_get_first(&mut *c, r));
entry!(ll_peek_e, "LinkedList.peek", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_peek(&mut *c, r, false));
entry!(ll_peek_first_e, "LinkedList.peekFirst", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_peek(&mut *c, r, false));
entry!(ll_peek_last_e, "LinkedList.peekLast", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_peek(&mut *c, r, true));
entry!(ll_poll_e, "LinkedList.poll", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_poll(&mut *c, r, false));
entry!(ll_poll_first_e, "LinkedList.pollFirst", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_poll(&mut *c, r, false));
entry!(ll_poll_last_e, "LinkedList.pollLast", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_poll(&mut *c, r, true));
entry!(ll_pop_e, "LinkedList.pop", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_remove_first(&mut *c, r));
entry!(ll_remove_first_e, "LinkedList.removeFirst", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_remove_first(&mut *c, r));
entry!(ll_remove_last_e, "LinkedList.removeLast", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_remove_last(&mut *c, r));
entry!(ll_remove_e, "LinkedList.remove(Object)", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_remove_obj(&mut *c, r, &arg_at(args, 1)).map(|b| Value::Int(i32::from(b)))
});
entry!(ll_remove_at_e, "LinkedList.remove(int)", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_remove_at(&mut *c, r, i32_at(args, 1, "LinkedList.remove(int)")?)
});
entry!(ll_get_e, "LinkedList.get", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_get(&mut *c, r, i32_at(args, 1, "LinkedList.get")?));
entry!(ll_set_e, "LinkedList.set", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_set(&mut *c, r, i32_at(args, 1, "LinkedList.set")?, arg_at(args, 2))
});
entry!(ll_add_at_e, "LinkedList.add(int,Object)", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_add_at(&mut *c, r, i32_at(args, 1, "LinkedList.add(int,Object)")?, arg_at(args, 2))
        .map(|()| Value::Ref(JRef::NULL))
});
entry!(ll_size_e, "LinkedList.size", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_size(&mut *c, r).map(Value::Int));
entry!(ll_is_empty_e, "LinkedList.isEmpty", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    ll_size(&mut *c, r).map(|s| Value::Int(i32::from(s == 0)))
});
entry!(ll_clear_e, "LinkedList.clear", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_clear(&mut *c, r).map(|()| Value::Ref(JRef::NULL)));
entry!(ll_contains_e, "LinkedList.contains", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let o = ll_elements(&mut *c, r)?;
    index_of(&mut *c, &o, &arg_at(args, 1), 0).map(|i| Value::Int(i32::from(i >= 0)))
});
entry!(ll_index_of_e, "LinkedList.indexOf", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let o = arg_at(args, 1);
    ll_index_of(&mut *c, r, &o, false).map(Value::Int)
});
entry!(ll_last_index_of_e, "LinkedList.lastIndexOf", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let o = arg_at(args, 1);
    ll_index_of(&mut *c, r, &o, true).map(Value::Int)
});
entry!(ll_to_array_e, "LinkedList.toArray", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let elems = ll_elements(&mut *c, r)?;
    elements_to_array(c, &elems, Some(&arg_at(args, 1)))
});
entry!(ll_clone_e, "LinkedList.clone", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| ll_clone(&mut *c, r));
entry!(ll_iterator_e, "LinkedList.iterator", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let first = fget_obj(&mut *c, r, FIRST, LINKED_LIST)?;
    let itr = alloc_node_itr(&mut *c, LL_ISTR, r, first, None)?;
    Ok(Value::Ref(itr))
});

entry!(vec_add_element_e, "Vector.addElement", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    vec_add_element(&mut *c, r, arg_at(args, 1)).map(|()| Value::Ref(JRef::NULL))
});
entry!(vec_add_e, "Vector.add", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    vec_add_element(&mut *c, r, arg_at(args, 1)).map(|()| Value::Int(1))
});
entry!(vec_get_e, "Vector.get", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| vec_get(&mut *c, r, i32_at(args, 1, "Vector.get")?));
entry!(vec_set_e, "Vector.set", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let i = i32_at(args, 1, "Vector.set")?;
    let old = vec_get(&mut *c, r, i)?;
    vec_set_at(&mut *c, r, i, arg_at(args, 2))?;
    Ok(old)
});
entry!(vec_element_at_e, "Vector.elementAt", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    vec_element_at(&mut *c, r, i32_at(args, 1, "Vector.elementAt")?)
});
entry!(vec_remove_element_e, "Vector.removeElement", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    vec_remove_element(&mut *c, r, &arg_at(args, 1)).map(|b| Value::Int(i32::from(b)))
});
entry!(vec_remove_at_e, "Vector.removeElementAt", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    vec_remove_at(&mut *c, r, i32_at(args, 1, "Vector.removeElementAt")?).map(|_| Value::Ref(JRef::NULL))
});
entry!(vec_remove_e, "Vector.remove(Object)", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    vec_remove_element(&mut *c, r, &arg_at(args, 1)).map(|b| Value::Int(i32::from(b)))
});
entry!(vec_insert_at_e, "Vector.insertElementAt", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    // Here the index comes second: `insertElementAt(Object, int)`.
    vec_insert_at(&mut *c, r, i32_at(args, 2, "Vector.insertElementAt")?, arg_at(args, 1))
        .map(|()| Value::Ref(JRef::NULL))
});
entry!(vec_add_at_e, "Vector.add(int,Object)", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    vec_insert_at(&mut *c, r, i32_at(args, 1, "Vector.add(int,Object)")?, arg_at(args, 2))
        .map(|()| Value::Int(1))
});
entry!(vec_size_e, "Vector.size", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| vec_size(&mut *c, r).map(Value::Int));
entry!(vec_is_empty_e, "Vector.isEmpty", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    vec_size(&mut *c, r).map(|s| Value::Int(i32::from(s == 0)))
});
entry!(vec_capacity_e, "Vector.capacity", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let d = element_data(&mut *c, r, VECTOR)?;
    Ok(Value::Int(arr_len(&mut *c, d)))
});
entry!(vec_set_size_e, "Vector.setSize", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    vec_set_size(&mut *c, r, i32_at(args, 1, "Vector.setSize")?).map(|()| Value::Ref(JRef::NULL))
});
entry!(vec_trim_e, "Vector.trimToSize", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| vec_trim_to_size(&mut *c, r).map(|()| Value::Ref(JRef::NULL)));
entry!(vec_clear_e, "Vector.clear", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| vec_clear(&mut *c, r).map(|()| Value::Ref(JRef::NULL)));
entry!(vec_contains_e, "Vector.contains", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let o = vec_elements(&mut *c, r)?;
    index_of(&mut *c, &o, &arg_at(args, 1), 0).map(|i| Value::Int(i32::from(i >= 0)))
});
entry!(vec_index_of_e, "Vector.indexOf", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let o = vec_elements(&mut *c, r)?;
    index_of(&mut *c, &o, &arg_at(args, 1), 0).map(Value::Int)
});
entry!(vec_clone_e, "Vector.clone", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| vec_clone(&mut *c, r));
entry!(vec_elements_e, "Vector.elements", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let e = alloc(&mut *c, V_ENUM)?;
    fset(&mut *c,  e,  THIS0_V,  V_ENUM,  Value::Ref(r))?;
    fset_int(&mut *c,  e,  AT,  V_ENUM,  0)?;
    Ok(Value::Ref(e))
});
entry!(vec_to_array_e, "Vector.toArray", |args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    vec_to_array(&mut *c, r, Some(&arg_at(args, 1)))
});
entry!(vec_iterator_e, "Vector.iterator", |_args: &[Value], r: JRef, c: &mut NativeCtx<'_>| {
    let itr = alloc_array_itr(&mut *c, V_ISTR, THIS0_V, r)?;
    Ok(Value::Ref(itr))
});

fn al_add_all_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "ArrayList.addAll")?;
    let arg_obj = coll_arg(ctx, args, "ArrayList.addAll")?;
    let added = add_all_arg(ctx, recv, "java/util/ArrayList", arg_obj, true, |c, r, v| {
        al_add(c, r, v)
    })?;
    Ok(Some(Value::Int(i32::from(added))))
}

fn ll_add_all_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "LinkedList.addAll")?;
    let arg_obj = coll_arg(ctx, args, "LinkedList.addAll")?;
    // In the JDK an empty argument leaves `LinkedList`'s modCount alone but bumps the others'.
    let added = add_all_arg(ctx, recv, "java/util/LinkedList", arg_obj, false, |c, r, v| {
        ll_push_back(c, r, v).map(|()| true)
    })?;
    Ok(Some(Value::Int(i32::from(added))))
}

fn vec_add_all_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    let recv = inst_recv( ctx, args, "Vector.addAll")?;
    let arg_obj = coll_arg(ctx, args, "Vector.addAll")?;
    let added = add_all_arg(ctx, recv, "java/util/Vector", arg_obj, true, |c, r, v| {
        vec_add_element(c, r, v).map(|()| true)
    })?;
    Ok(Some(Value::Int(i32::from(added))))
}

fn coll_arg(ctx: &mut NativeCtx<'_>, args: &[Value], what: &str) -> Result<JRef, JavaFault> {
    match &arg_at(args, 1) {
        Value::Ref(obj) if is_inst(ctx, *obj) => {
            Ok(*obj)
        }
        Value::Ref(JRef::NULL) => Err(JavaFault::NullPointerException),
        other => Err(icce(format!(
            "{what}: argument is {other:?}, want a Collection"
        ))),
    }
}

/// As in the JDK, lists copy from the argument's `toArray`, so a list can be added to itself.
/// `HashSet.addAll` iterates instead.
fn add_all_arg(
    ctx: &mut NativeCtx<'_>,
    recv: JRef,
    owner: &'static str,
    arg_obj: JRef,
    bump: bool,
    add: fn(&mut NativeCtx<'_>, JRef, Value) -> Result<bool, JavaFault>,
) -> Result<bool, JavaFault> {
    let arr = ctx.call_method(arg_obj, "toArray", "()[Ljava/lang/Object;", &[])?;
    let arr_obj = match &arr {
        Value::Ref(obj) if is_ref_arr(ctx, *obj) => {
            *obj
        }
        other => {
            return Err(icce(format!(
                "{owner}.addAll: argument's toArray is {other:?}, want an array"
            )))
        }
    };
    let mut added = 0;
    let n = arr_len( ctx,  arr_obj);
    for i in 0..n {
        let e = arr_get( ctx,  arr_obj,  i)?;
        if add(ctx, recv, e)? {
            added += 1;
        }
    }
    if bump || added > 0 {
        let m = fget_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST)?;
        fset_int(ctx, recv, MOD_COUNT, ABSTRACT_LIST, m.wrapping_add(1))?;
    }
    Ok(added > 0)
}

fn enum_has_more_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    enum_has_more(args, ctx)
}
fn enum_next_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    enum_next(args, ctx)
}
fn event_ctor_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    event_ctor(args, ctx)
}
fn event_get_source_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    event_get_source(args, ctx)
}
fn event_to_string_e(args: &[Value], ctx: &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault> {
    event_to_string(args, ctx)
}

/// `(name, extended interface or Object, methods)`.
type IfaceSpec = (&'static str, &'static str, Vec<(&'static str, &'static str)>);

fn interface_specs() -> Vec<IfaceSpec> {
    vec![
        (
            ITERATOR,
            "java/lang/Object",
            vec![("hasNext", "()Z"), ("next", "()Ljava/lang/Object;"), ("remove", "()V")],
        ),
        (
            LIST_ITERATOR,
            ITERATOR,
            vec![
                ("hasPrevious", "()Z"),
                ("previous", "()Ljava/lang/Object;"),
                ("previousIndex", "()I"),
                ("nextIndex", "()I"),
                ("set", "(Ljava/lang/Object;)V"),
                ("add", "(Ljava/lang/Object;)V"),
            ],
        ),
        (
            ENUMERATION,
            "java/lang/Object",
            vec![
                ("hasMoreElements", "()Z"),
                ("nextElement", "()Ljava/lang/Object;"),
            ],
        ),
        (
            COMPARATOR,
            "java/lang/Object",
            vec![("compare", "(Ljava/lang/Object;Ljava/lang/Object;)I")],
        ),
        (EVENT_LISTENER, "java/lang/Object", vec![]),
        (RANDOM_ACCESS, "java/lang/Object", vec![]),
        (COMPARABLE, "java/lang/Object", vec![("compareTo", "(Ljava/lang/Object;)I")]),
    ]
}

/// An interface's superclass is Object; the interface it extends goes in the interface table (JVMS
/// 4.1).
fn emit_interfaces() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = Vec::new();
    for (name, sup, methods) in interface_specs() {
        let mut b = ClassBuilder::new();
        for (mname, mdesc) in &methods {
            b.method(ACCESS_PUBLIC | ACCESS_ABSTRACT, mname, mdesc);
        }
        let extended: Vec<&str> = if sup == "java/lang/Object" {
            Vec::new()
        } else {
            vec![sup]
        };
        out.push((
            name,
            b.build_with_interfaces(
                name,
                Some("java/lang/Object"),
                ACCESS_PUBLIC | ACCESS_INTERFACE | ACCESS_ABSTRACT | 0x0020,
                &extended,
            ),
        ));
    }
    out
}

/// `(name, superclass, interfaces, methods, fields)`.
type ClassTable = (
    &'static str,
    &'static str,
    Vec<&'static str>,
    Vec<(&'static str, &'static str)>,
    Vec<(&'static str, &'static str)>,
);

fn class_method_tables() -> Vec<ClassTable> {
    let al = vec![
        ("<init>", "()V"),
        ("<init>", "(I)V"),
        ("add", "(Ljava/lang/Object;)Z"),
        ("add", "(ILjava/lang/Object;)V"),
        ("addAll", "(Ljava/util/Collection;)Z"),
        ("get", "(I)Ljava/lang/Object;"),
        ("set", "(ILjava/lang/Object;)Ljava/lang/Object;"),
        ("remove", "(Ljava/lang/Object;)Z"),
        ("remove", "(I)Ljava/lang/Object;"),
        ("size", "()I"),
        ("isEmpty", "()Z"),
        ("clear", "()V"),
        ("contains", "(Ljava/lang/Object;)Z"),
        ("indexOf", "(Ljava/lang/Object;)I"),
        ("lastIndexOf", "(Ljava/lang/Object;)I"),
        ("iterator", "()Ljava/util/Iterator;"),
        ("listIterator", "()Ljava/util/ListIterator;"),
        ("listIterator", "(I)Ljava/util/ListIterator;"),
        ("toArray", "()[Ljava/lang/Object;"),
        ("toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;"),
        ("clone", "()Ljava/lang/Object;"),
    ];
    let ll = vec![
        ("<init>", "()V"),
        ("add", "(Ljava/lang/Object;)Z"),
        ("add", "(ILjava/lang/Object;)V"),
        ("addAll", "(Ljava/util/Collection;)Z"),
        ("addFirst", "(Ljava/lang/Object;)V"),
        ("addLast", "(Ljava/lang/Object;)V"),
        ("offer", "(Ljava/lang/Object;)Z"),
        ("offerFirst", "(Ljava/lang/Object;)Z"),
        ("offerLast", "(Ljava/lang/Object;)Z"),
        ("push", "(Ljava/lang/Object;)V"),
        ("pop", "()Ljava/lang/Object;"),
        ("getFirst", "()Ljava/lang/Object;"),
        ("getLast", "()Ljava/lang/Object;"),
        ("element", "()Ljava/lang/Object;"),
        ("peek", "()Ljava/lang/Object;"),
        ("peekFirst", "()Ljava/lang/Object;"),
        ("peekLast", "()Ljava/lang/Object;"),
        ("poll", "()Ljava/lang/Object;"),
        ("pollFirst", "()Ljava/lang/Object;"),
        ("pollLast", "()Ljava/lang/Object;"),
        ("removeFirst", "()Ljava/lang/Object;"),
        ("removeLast", "()Ljava/lang/Object;"),
        ("remove", "(Ljava/lang/Object;)Z"),
        ("remove", "(I)Ljava/lang/Object;"),
        ("get", "(I)Ljava/lang/Object;"),
        ("set", "(ILjava/lang/Object;)Ljava/lang/Object;"),
        ("size", "()I"),
        ("isEmpty", "()Z"),
        ("clear", "()V"),
        ("contains", "(Ljava/lang/Object;)Z"),
        ("indexOf", "(Ljava/lang/Object;)I"),
        ("lastIndexOf", "(Ljava/lang/Object;)I"),
        ("iterator", "()Ljava/util/Iterator;"),
        ("listIterator", "()Ljava/util/ListIterator;"),
        ("listIterator", "(I)Ljava/util/ListIterator;"),
        ("toArray", "()[Ljava/lang/Object;"),
        ("toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;"),
        ("clone", "()Ljava/lang/Object;"),
    ];
    let v = vec![
        ("<init>", "()V"),
        ("<init>", "(I)V"),
        ("<init>", "(II)V"),
        ("<init>", "(Ljava/util/Collection;)V"),
        ("addElement", "(Ljava/lang/Object;)V"),
        ("add", "(Ljava/lang/Object;)Z"),
        ("add", "(ILjava/lang/Object;)V"),
        ("addAll", "(Ljava/util/Collection;)Z"),
        ("get", "(I)Ljava/lang/Object;"),
        ("set", "(ILjava/lang/Object;)Ljava/lang/Object;"),
        ("elementAt", "(I)Ljava/lang/Object;"),
        ("removeElement", "(Ljava/lang/Object;)Z"),
        ("removeElementAt", "(I)V"),
        ("remove", "(Ljava/lang/Object;)Z"),
        ("insertElementAt", "(Ljava/lang/Object;I)V"),
        ("size", "()I"),
        ("isEmpty", "()Z"),
        ("capacity", "()I"),
        ("setSize", "(I)V"),
        ("trimToSize", "()V"),
        ("clear", "()V"),
        ("contains", "(Ljava/lang/Object;)Z"),
        ("indexOf", "(Ljava/lang/Object;)I"),
        ("elements", "()Ljava/util/Enumeration;"),
        ("toArray", "()[Ljava/lang/Object;"),
        ("toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;"),
        ("clone", "()Ljava/lang/Object;"),
        ("iterator", "()Ljava/util/Iterator;"),
        ("listIterator", "()Ljava/util/ListIterator;"),
        ("listIterator", "(I)Ljava/util/ListIterator;"),
    ];
    let itr_common = vec![("next", "()Ljava/lang/Object;"), ("hasNext", "()Z"), ("remove", "()V")];
    let li_extra: [(&str, &str); 6] = [
        ("hasPrevious", "()Z"),
        ("previous", "()Ljava/lang/Object;"),
        ("nextIndex", "()I"),
        ("previousIndex", "()I"),
        ("set", "(Ljava/lang/Object;)V"),
        ("add", "(Ljava/lang/Object;)V"),
    ];
    let mut li_all = itr_common.clone();
    li_all.extend(li_extra);
    let enum_m = vec![("hasMoreElements", "()Z"), ("nextElement", "()Ljava/lang/Object;")];
    let event_m = vec![
        ("<init>", "(Ljava/lang/Object;)V"),
        ("getSource", "()Ljava/lang/Object;"),
        ("toString", "()Ljava/lang/String;"),
    ];

    vec![
        (ARRAY_LIST, ABSTRACT_LIST, vec!["java/util/List", "java/util/RandomAccess", "java/lang/Cloneable", "java/io/Serializable"], al, vec![
            (ELEMENT_DATA.0, ELEMENT_DATA.1),
            (SIZE.0, SIZE.1),
        ]),
        (LINKED_LIST, "java/util/AbstractSequentialList", vec!["java/util/List", "java/lang/Cloneable", "java/io/Serializable"], ll, vec![
            ("size", "I"),
            (FIRST.0, FIRST.1),
            (LAST.0, LAST.1),
        ]),
        (VECTOR, ABSTRACT_LIST, vec!["java/util/List", "java/util/RandomAccess", "java/lang/Cloneable", "java/io/Serializable"], v, vec![
            (ELEMENT_DATA.0, ELEMENT_DATA.1),
            (ELEMENT_COUNT.0, ELEMENT_COUNT.1),
            (CAPACITY_INCREMENT.0, CAPACITY_INCREMENT.1),
        ]),
        (NODE, "java/lang/Object", vec![], vec![], vec![
            (ITEM.0, ITEM.1),
            (NEXT.0, NEXT.1),
            (PREV.0, PREV.1),
        ]),
        (AL_ISTR, "java/lang/Object", vec!["java/util/Iterator"], itr_common.clone(), vec![
            (THIS0_AL.0, THIS0_AL.1),
            (AT.0, AT.1),
            (GIVEN.0, GIVEN.1),
            (CHANGES.0, CHANGES.1),
        ]),
        (AL_LISTR, "java/lang/Object", vec!["java/util/Iterator", "java/util/ListIterator"], li_all.clone(), vec![
            (THIS0_AL.0, THIS0_AL.1),
            (AT.0, AT.1),
            (GIVEN.0, GIVEN.1),
            (CHANGES.0, CHANGES.1),
        ]),
        (V_ISTR, "java/lang/Object", vec!["java/util/Iterator"], itr_common.clone(), vec![
            (THIS0_V.0, THIS0_V.1),
            (AT.0, AT.1),
            (GIVEN.0, GIVEN.1),
            (CHANGES.0, CHANGES.1),
        ]),
        (V_LISTR, "java/lang/Object", vec!["java/util/Iterator", "java/util/ListIterator"], li_all.clone(), vec![
            (THIS0_V.0, THIS0_V.1),
            (AT.0, AT.1),
            (GIVEN.0, GIVEN.1),
            (CHANGES.0, CHANGES.1),
        ]),
        (LL_ISTR, "java/lang/Object", vec!["java/util/Iterator", "java/util/ListIterator"], li_all.clone(), vec![
            (THIS0_LL.0, THIS0_LL.1),
            (NEXT_NODE.0, NEXT_NODE.1),
            (GIVEN_NODE.0, GIVEN_NODE.1),
            (INDEX.0, INDEX.1),
            (CHANGES.0, CHANGES.1),
        ]),
        (LL_LISTR, "java/lang/Object", vec!["java/util/Iterator", "java/util/ListIterator"], li_all.clone(), vec![
            (THIS0_LL.0, THIS0_LL.1),
            (NEXT_NODE.0, NEXT_NODE.1),
            (GIVEN_NODE.0, GIVEN_NODE.1),
            (INDEX.0, INDEX.1),
            (CHANGES.0, CHANGES.1),
        ]),
        (V_ENUM, "java/lang/Object", vec!["java/util/Enumeration"], enum_m, vec![
            (THIS0_V.0, THIS0_V.1),
            (AT.0, AT.1),
        ]),
        (EVENT_OBJECT, "java/lang/Object", vec!["java/io/Serializable"], event_m, vec![
            (SOURCE.0, SOURCE.1),
        ]),
    ]
}

/// Every class and interface here, as `(internal name, classfile)`.
pub fn class_bytes() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = emit_interfaces();
    for (name, sup, ifaces, methods, fields) in class_method_tables() {
        let mut b = ClassBuilder::new();
        for &(fname, fdesc) in &fields {
            // The fields the API shows to subclasses.
            let shown = name == VECTOR || name == EVENT_OBJECT;
            b.field(if shown { ACCESS_PROTECTED } else { 0 }, fname, fdesc);
        }
        for (mname, mdesc) in &methods {
            b.method(ACCESS_PUBLIC | ACCESS_NATIVE, mname, mdesc);
        }
        crate::delegates::declare(&mut b, name);
        let access = ACCESS_PUBLIC | 0x0020; // ACC_SUPER
        out.push((name, b.build_with_interfaces(name, Some(sup), access, &ifaces)));
    }
    out
}

/// Every method in `class_method_tables` needs one, or calling it throws
/// `UnsatisfiedLinkError`.
pub fn register(reg: &mut NativeRegistry) {
    type F = fn(&[Value], &mut NativeCtx<'_>) -> Result<Option<Value>, JavaFault>;
    let mut bind: Vec<(&str, &str, &str, F)> = Vec::new();

    macro_rules! bind_all {
        ($class:expr, [ $(($m:expr, $d:expr, $f:expr)),* $(,)? ]) => { $(
            bind.push(($class, $m, $d, $f));
        )* };
    }

    bind_all!(ARRAY_LIST, [
        ("<init>", "()V", al_ctor_empty as F),
        ("<init>", "(I)V", al_ctor_int as F),
        ("add", "(Ljava/lang/Object;)Z", al_add_e as F),
        ("addAll", "(Ljava/util/Collection;)Z", al_add_all_e as F),
        ("add", "(ILjava/lang/Object;)V", al_add_at_e as F),
        ("get", "(I)Ljava/lang/Object;", al_get_e as F),
        ("set", "(ILjava/lang/Object;)Ljava/lang/Object;", al_set_e as F),
        ("remove", "(Ljava/lang/Object;)Z", al_remove_e as F),
        ("remove", "(I)Ljava/lang/Object;", al_remove_at_e as F),
        ("size", "()I", al_size_e as F),
        ("isEmpty", "()Z", al_is_empty_e as F),
        ("clear", "()V", al_clear_e as F),
        ("contains", "(Ljava/lang/Object;)Z", al_contains_e as F),
        ("indexOf", "(Ljava/lang/Object;)I", al_index_of_e as F),
        ("lastIndexOf", "(Ljava/lang/Object;)I", al_last_index_of_e as F),
        ("iterator", "()Ljava/util/Iterator;", al_iterator_e as F),
        ("listIterator", "()Ljava/util/ListIterator;", |args, c| al_list_iterator_at(args, c, None)),
        ("listIterator", "(I)Ljava/util/ListIterator;", |args, c| {
            let i = i32_at(args, 1, "ArrayList.listIterator(int)")?;
            al_list_iterator_at(args, c, Some(i))
        }),
        ("toArray", "()[Ljava/lang/Object;", |args, c| {
            let r = inst_recv(c, args, "ArrayList.toArray")?;
            al_to_array(c,  r,  None).map(Some)
        }),
        ("toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;", al_to_array_e as F),
        ("clone", "()Ljava/lang/Object;", al_clone_e as F),
    ]);
    bind_all!(LINKED_LIST, [
        ("<init>", "()V", ll_ctor_empty as F),
        ("add", "(Ljava/lang/Object;)Z", ll_add_e as F),
        ("addAll", "(Ljava/util/Collection;)Z", ll_add_all_e as F),
        ("add", "(ILjava/lang/Object;)V", ll_add_at_e as F),
        ("addFirst", "(Ljava/lang/Object;)V", ll_add_first_e as F),
        ("addLast", "(Ljava/lang/Object;)V", ll_add_last_e as F),
        ("offer", "(Ljava/lang/Object;)Z", ll_offer_e as F),
        ("offerFirst", "(Ljava/lang/Object;)Z", ll_offer_first_e as F),
        ("offerLast", "(Ljava/lang/Object;)Z", ll_offer_last_e as F),
        ("push", "(Ljava/lang/Object;)V", ll_push_e as F),
        ("pop", "()Ljava/lang/Object;", ll_pop_e as F),
        ("getFirst", "()Ljava/lang/Object;", ll_get_first_e as F),
        ("getLast", "()Ljava/lang/Object;", ll_get_last_e as F),
        ("element", "()Ljava/lang/Object;", ll_element_e as F),
        ("peek", "()Ljava/lang/Object;", ll_peek_e as F),
        ("peekFirst", "()Ljava/lang/Object;", ll_peek_first_e as F),
        ("peekLast", "()Ljava/lang/Object;", ll_peek_last_e as F),
        ("poll", "()Ljava/lang/Object;", ll_poll_e as F),
        ("pollFirst", "()Ljava/lang/Object;", ll_poll_first_e as F),
        ("pollLast", "()Ljava/lang/Object;", ll_poll_last_e as F),
        ("removeFirst", "()Ljava/lang/Object;", ll_remove_first_e as F),
        ("removeLast", "()Ljava/lang/Object;", ll_remove_last_e as F),
        ("remove", "(Ljava/lang/Object;)Z", ll_remove_e as F),
        ("remove", "(I)Ljava/lang/Object;", ll_remove_at_e as F),
        ("get", "(I)Ljava/lang/Object;", ll_get_e as F),
        ("set", "(ILjava/lang/Object;)Ljava/lang/Object;", ll_set_e as F),
        ("size", "()I", ll_size_e as F),
        ("isEmpty", "()Z", ll_is_empty_e as F),
        ("clear", "()V", ll_clear_e as F),
        ("contains", "(Ljava/lang/Object;)Z", ll_contains_e as F),
        ("indexOf", "(Ljava/lang/Object;)I", ll_index_of_e as F),
        ("lastIndexOf", "(Ljava/lang/Object;)I", ll_last_index_of_e as F),
        ("iterator", "()Ljava/util/Iterator;", ll_iterator_e as F),
        ("listIterator", "()Ljava/util/ListIterator;", |args, c| ll_list_iterator_at(args, c, None)),
        ("listIterator", "(I)Ljava/util/ListIterator;", |args, c| {
            let i = i32_at(args, 1, "LinkedList.listIterator(int)")?;
            ll_list_iterator_at(args, c, Some(i))
        }),
        ("toArray", "()[Ljava/lang/Object;", |args, c| {
            let r = inst_recv(c, args, "LinkedList.toArray")?;
            let o = ll_elements(c,  r)?;
            let out = new_element_data(c, o.len() as i32)?;
            let out_arr = ref_arr(c, &out, "toArray")?;
            for (i, e) in o.iter().enumerate() {
                arr_set(c, out_arr, i as i32, e.clone())?;
            }
            Ok(Some(out))
        }),
        ("toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;", ll_to_array_e as F),
        ("clone", "()Ljava/lang/Object;", ll_clone_e as F),
    ]);
    bind.push((VECTOR, "<init>", "()V", |args, c| {
        let recv = inst_recv(c, args, "Vector.<init>()V")?;
        let data = new_element_data(c, DEFAULT_CAPACITY)?;
        fset(c,  recv,  ELEMENT_DATA,  VECTOR,  data)?;
        fset_int(c,  recv,  ELEMENT_COUNT,  VECTOR,  0)?;
        fset_int(c,  recv,  CAPACITY_INCREMENT,  VECTOR,  0)?;
        fset_int(c,  recv,  MOD_COUNT,  ABSTRACT_LIST,  0)?;
        Ok(None)
    }));
    bind.push((VECTOR, "<init>", "(I)V", vec_ctor_int as F));
    bind.push((VECTOR, "<init>", "(II)V", vec_ctor_int_int as F));
    bind.push((VECTOR, "<init>", "(Ljava/util/Collection;)V", vec_ctor_collection as F));
    bind.push((VECTOR, "addElement", "(Ljava/lang/Object;)V", vec_add_element_e as F));
    bind.push((VECTOR, "add", "(Ljava/lang/Object;)Z", vec_add_e as F));
    bind.push((VECTOR, "addAll", "(Ljava/util/Collection;)Z", vec_add_all_e as F));
    bind.push((VECTOR, "add", "(ILjava/lang/Object;)V", vec_add_at_e as F));
    bind.push((VECTOR, "get", "(I)Ljava/lang/Object;", vec_get_e as F));
    bind.push((VECTOR, "set", "(ILjava/lang/Object;)Ljava/lang/Object;", vec_set_e as F));
    bind.push((VECTOR, "elementAt", "(I)Ljava/lang/Object;", vec_element_at_e as F));
    bind.push((VECTOR, "removeElement", "(Ljava/lang/Object;)Z", vec_remove_element_e as F));
    bind.push((VECTOR, "removeElementAt", "(I)V", vec_remove_at_e as F));
    bind.push((VECTOR, "remove", "(Ljava/lang/Object;)Z", vec_remove_e as F));
    bind.push((VECTOR, "insertElementAt", "(Ljava/lang/Object;I)V", vec_insert_at_e as F));
    bind.push((VECTOR, "size", "()I", vec_size_e as F));
    bind.push((VECTOR, "isEmpty", "()Z", vec_is_empty_e as F));
    bind.push((VECTOR, "capacity", "()I", vec_capacity_e as F));
    bind.push((VECTOR, "setSize", "(I)V", vec_set_size_e as F));
    bind.push((VECTOR, "trimToSize", "()V", vec_trim_e as F));
    bind.push((VECTOR, "clear", "()V", vec_clear_e as F));
    bind.push((VECTOR, "contains", "(Ljava/lang/Object;)Z", vec_contains_e as F));
    bind.push((VECTOR, "indexOf", "(Ljava/lang/Object;)I", vec_index_of_e as F));
    bind.push((VECTOR, "elements", "()Ljava/util/Enumeration;", vec_elements_e as F));
    bind.push((VECTOR, "toArray", "()[Ljava/lang/Object;", |args, c| {
        let r = inst_recv(c, args, "Vector.toArray")?;
        vec_to_array(c,  r,  None).map(Some)
    }));
    bind.push((VECTOR, "toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;", vec_to_array_e as F));
    bind.push((VECTOR, "clone", "()Ljava/lang/Object;", vec_clone_e as F));
    bind.push((VECTOR, "iterator", "()Ljava/util/Iterator;", vec_iterator_e as F));
    bind.push((VECTOR, "listIterator", "()Ljava/util/ListIterator;", |args, c| vec_list_iterator_at(args, c, None)));
    bind.push((VECTOR, "listIterator", "(I)Ljava/util/ListIterator;", |args, c| {
        let i = i32_at(args, 1, "Vector.listIterator(int)")?;
        vec_list_iterator_at(args, c, Some(i))
    }));

    bind.push((AL_ISTR, "next", "()Ljava/lang/Object;", |a, c| array_itr_next(c, a, AL_ISTR, ARRAY_LIST, SIZE)));
    bind.push((AL_ISTR, "hasNext", "()Z", |a, c| array_itr_has_next(c, a, AL_ISTR, ARRAY_LIST, SIZE)));
    bind.push((AL_ISTR, "remove", "()V", |a, c| array_itr_remove(c, a, AL_ISTR, false)));
    bind.push((AL_LISTR, "next", "()Ljava/lang/Object;", |a, c| array_itr_next(c, a, AL_LISTR, ARRAY_LIST, SIZE)));
    bind.push((AL_LISTR, "hasNext", "()Z", |a, c| array_itr_has_next(c, a, AL_LISTR, ARRAY_LIST, SIZE)));
    bind.push((AL_LISTR, "remove", "()V", |a, c| array_itr_remove(c, a, AL_LISTR, false)));
    bind.push((AL_LISTR, "hasPrevious", "()Z", |a, c| array_itr_has_previous(c, a, AL_LISTR)));
    bind.push((AL_LISTR, "previous", "()Ljava/lang/Object;", |a, c| li_previous(c, a, AL_LISTR, ARRAY_LIST)));
    bind.push((AL_LISTR, "nextIndex", "()I", |a, c| li_next_index(c, a, AL_LISTR)));
    bind.push((AL_LISTR, "previousIndex", "()I", |a, c| li_previous_index(c, a, AL_LISTR)));
    bind.push((AL_LISTR, "set", "(Ljava/lang/Object;)V", |a, c| li_set(c, a, AL_LISTR, ARRAY_LIST)));
    bind.push((AL_LISTR, "add", "(Ljava/lang/Object;)V", |a, c| li_add(c, a, AL_LISTR, false)));
    bind.push((V_ISTR, "next", "()Ljava/lang/Object;", |a, c| array_itr_next(c, a, V_ISTR, VECTOR, ELEMENT_COUNT)));
    bind.push((V_ISTR, "hasNext", "()Z", |a, c| array_itr_has_next(c, a, V_ISTR, VECTOR, ELEMENT_COUNT)));
    bind.push((V_ISTR, "remove", "()V", |a, c| array_itr_remove(c, a, V_ISTR, true)));
    bind.push((V_LISTR, "next", "()Ljava/lang/Object;", |a, c| array_itr_next(c, a, V_LISTR, VECTOR, ELEMENT_COUNT)));
    bind.push((V_LISTR, "hasNext", "()Z", |a, c| array_itr_has_next(c, a, V_LISTR, VECTOR, ELEMENT_COUNT)));
    bind.push((V_LISTR, "remove", "()V", |a, c| array_itr_remove(c, a, V_LISTR, true)));
    bind.push((V_LISTR, "hasPrevious", "()Z", |a, c| array_itr_has_previous(c, a, V_LISTR)));
    bind.push((V_LISTR, "previous", "()Ljava/lang/Object;", |a, c| li_previous(c, a, V_LISTR, VECTOR)));
    bind.push((V_LISTR, "nextIndex", "()I", |a, c| li_next_index(c, a, V_LISTR)));
    bind.push((V_LISTR, "previousIndex", "()I", |a, c| li_previous_index(c, a, V_LISTR)));
    bind.push((V_LISTR, "set", "(Ljava/lang/Object;)V", |a, c| li_set(c, a, V_LISTR, VECTOR)));
    bind.push((V_LISTR, "add", "(Ljava/lang/Object;)V", |a, c| li_add(c, a, V_LISTR, true)));
    bind.push((LL_ISTR, "next", "()Ljava/lang/Object;", |a, c| ll_itr_next(c, a, LL_ISTR)));
    bind.push((LL_ISTR, "hasNext", "()Z", |a, c| ll_itr_has_next(c, a, LL_ISTR)));
    bind.push((LL_ISTR, "remove", "()V", |a, c| ll_itr_remove(c, a, LL_ISTR)));
    bind.push((LL_ISTR, "hasPrevious", "()Z", |a, c| ll_li_has_previous(c, a, LL_ISTR)));
    bind.push((LL_ISTR, "previous", "()Ljava/lang/Object;", |a, c| ll_li_previous(c, a, LL_ISTR)));
    bind.push((LL_ISTR, "nextIndex", "()I", |a, c| ll_li_next_index(c, a, LL_ISTR)));
    bind.push((LL_ISTR, "previousIndex", "()I", |a, c| ll_li_previous_index(c, a, LL_ISTR)));
    bind.push((LL_ISTR, "set", "(Ljava/lang/Object;)V", |a, c| ll_li_set(c, a, LL_ISTR)));
    bind.push((LL_ISTR, "add", "(Ljava/lang/Object;)V", |a, c| ll_li_add(c, a, LL_ISTR)));
    bind.push((LL_LISTR, "next", "()Ljava/lang/Object;", |a, c| ll_itr_next(c, a, LL_LISTR)));
    bind.push((LL_LISTR, "hasNext", "()Z", |a, c| ll_itr_has_next(c, a, LL_LISTR)));
    bind.push((LL_LISTR, "remove", "()V", |a, c| ll_itr_remove(c, a, LL_LISTR)));
    bind.push((LL_LISTR, "hasPrevious", "()Z", |a, c| ll_li_has_previous(c, a, LL_LISTR)));
    bind.push((LL_LISTR, "previous", "()Ljava/lang/Object;", |a, c| ll_li_previous(c, a, LL_LISTR)));
    bind.push((LL_LISTR, "nextIndex", "()I", |a, c| ll_li_next_index(c, a, LL_LISTR)));
    bind.push((LL_LISTR, "previousIndex", "()I", |a, c| ll_li_previous_index(c, a, LL_LISTR)));
    bind.push((LL_LISTR, "set", "(Ljava/lang/Object;)V", |a, c| ll_li_set(c, a, LL_LISTR)));
    bind.push((LL_LISTR, "add", "(Ljava/lang/Object;)V", |a, c| ll_li_add(c, a, LL_LISTR)));
    bind.push((V_ENUM, "hasMoreElements", "()Z", enum_has_more_e as F));
    bind.push((V_ENUM, "nextElement", "()Ljava/lang/Object;", enum_next_e as F));
    bind.push((EVENT_OBJECT, "<init>", "(Ljava/lang/Object;)V", event_ctor_e as F));
    bind.push((EVENT_OBJECT, "getSource", "()Ljava/lang/Object;", event_get_source_e as F));
    bind.push((EVENT_OBJECT, "toString", "()Ljava/lang/String;", event_to_string_e as F));

    for (class, name, desc, f) in bind {
        reg.register(class, name, desc, f);
    }
}
