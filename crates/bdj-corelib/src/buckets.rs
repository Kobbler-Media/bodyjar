//! The table of chained nodes behind `HashMap` and `Hashtable`.
//!
//! Applications may depend on the order in which the two list their entries, so the length of the table, the
//! end of a chain that takes new nodes and the direction of a walk are those a JDK was seen to use.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::collections::{
    alloc, arr_get, arr_len, arr_set, fget, fget_int, fget_obj, fset, fset_int, icce, values_equal, MOD_COUNT,
};

type Field = (&'static str, &'static str);

const HASH: Field = ("hash", "I");
const KEY: Field = ("key", "Ljava/lang/Object;");
const VALUE: Field = ("value", "Ljava/lang/Object;");
const NULL: Value = Value::Ref(JRef::NULL);

/// What sets the two classes apart.
pub(crate) struct Table {
    pub(crate) class: &'static str,
    pub(crate) node: &'static str,
    pub(crate) nodes: Field,
    pub(crate) size: Field,
    pub(crate) next: Field,
    /// Slots of a new table.
    slots: i32,
    order: Order,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    /// `HashMap`: slots upwards, the oldest node of a chain first. Takes null.
    Rising,
    /// `Hashtable`: slots downwards, the newest node of a chain first. Refuses null.
    Falling,
}

pub(crate) static HASH_MAP: Table = Table {
    class: "java/util/HashMap",
    node: "java/util/HashMap$Node",
    nodes: ("table", "[Ljava/util/HashMap$Node;"),
    size: ("size", "I"),
    next: ("next", "[Ljava/util/HashMap$Node;"),
    slots: 16,
    order: Order::Rising,
};

pub(crate) static HASHTABLE: Table = Table {
    class: "java/util/Hashtable",
    node: "java/util/Hashtable$Entry",
    nodes: ("table", "[Ljava/util/Hashtable$Entry;"),
    size: ("count", "I"),
    next: ("next", "[Ljava/util/Hashtable$Entry;"),
    slots: 11,
    order: Order::Falling,
};

/// Where a key is, or would be.
struct Place {
    slot: i32,
    /// The node of the chain before it, or the last if the key is missing.
    before: Option<JRef>,
    node: Option<JRef>,
}

/// The `hashCode()` of any object, and 0 for null.
pub(crate) fn hash_code(ctx: &mut NativeCtx<'_>, v: &Value) -> Result<i32, JavaFault> {
    match v {
        Value::Ref(JRef::NULL) => Ok(0),
        Value::Ref(object) => match ctx.call_method(*object, "hashCode", "()I", &[])? {
            Value::Int(h) => Ok(h),
            other => Err(icce(format!("hashCode returned {other:?}"))),
        },
        other => Err(icce(format!("a key is {other:?}, want an object or null"))),
    }
}

impl Table {
    pub(crate) fn fields(&self) -> [Field; 3] {
        [self.nodes, self.size, MOD_COUNT]
    }

    pub(crate) fn node_fields(&self) -> [Field; 4] {
        [HASH, KEY, VALUE, self.next]
    }

    pub(crate) fn key(&self, ctx: &mut NativeCtx<'_>, node: JRef) -> Result<Value, JavaFault> {
        fget(ctx, node, KEY, self.node)
    }

    pub(crate) fn value(&self, ctx: &mut NativeCtx<'_>, node: JRef) -> Result<Value, JavaFault> {
        fget(ctx, node, VALUE, self.node)
    }

    pub(crate) fn set_value(&self, ctx: &mut NativeCtx<'_>, node: JRef, v: Value) -> Result<(), JavaFault> {
        fset(ctx, node, VALUE, self.node, v)
    }

    /// The node after this one in its chain.
    pub(crate) fn following(&self, ctx: &mut NativeCtx<'_>, node: JRef) -> Result<Option<JRef>, JavaFault> {
        fget_obj(ctx, node, self.next, self.node)
    }

    fn link(&self, ctx: &mut NativeCtx<'_>, node: JRef, next: Option<JRef>) -> Result<(), JavaFault> {
        fset(ctx, node, self.next, self.node, Value::Ref(next.unwrap_or(JRef::NULL)))
    }

    pub(crate) fn len(&self, ctx: &mut NativeCtx<'_>, map: JRef) -> Result<i32, JavaFault> {
        fget_int(ctx, map, self.size, self.class)
    }

    /// Counts the changes that a running iterator must not miss.
    pub(crate) fn changes(&self, ctx: &mut NativeCtx<'_>, map: JRef) -> Result<i32, JavaFault> {
        fget_int(ctx, map, MOD_COUNT, self.class)
    }

    fn resized(&self, ctx: &mut NativeCtx<'_>, map: JRef, by: i32) -> Result<(), JavaFault> {
        let (size, changes) = (self.len(ctx, map)?, self.changes(ctx, map)?);
        fset_int(ctx, map, self.size, self.class, size + by)?;
        fset_int(ctx, map, MOD_COUNT, self.class, changes.wrapping_add(1))
    }

    /// The array, unless the map has not needed one yet.
    pub(crate) fn array(&self, ctx: &mut NativeCtx<'_>, map: JRef) -> Result<Option<JRef>, JavaFault> {
        let array = fget_obj(ctx, map, self.nodes, self.class)?;
        Ok(array.filter(|&a| arr_len(ctx, a) > 0))
    }

    fn new_array(&self, ctx: &mut NativeCtx<'_>, map: JRef, slots: i32) -> Result<JRef, JavaFault> {
        let machine = ctx.machine();
        let (array, node) = (machine.class_id(self.nodes.1), machine.class_id(self.node));
        let array = bdj_vm::mem::objmodel::alloc_ref_array(machine.memory_mut(), array, node, slots)
            .map_err(bdj_vm::objects::heap_fault)?;
        fset(ctx, map, self.nodes, self.class, Value::Ref(array))?;
        Ok(array)
    }

    /// An empty map with a table of its own.
    pub(crate) fn init(&self, ctx: &mut NativeCtx<'_>, map: JRef) -> Result<(), JavaFault> {
        self.new_array(ctx, map, self.slots)?;
        fset_int(ctx, map, self.size, self.class, 0)?;
        fset_int(ctx, map, MOD_COUNT, self.class, 0)
    }

    pub(crate) fn clear(&self, ctx: &mut NativeCtx<'_>, map: JRef) -> Result<(), JavaFault> {
        if let Some(array) = self.array(ctx, map)? {
            for slot in 0..arr_len(ctx, array) {
                arr_set(ctx, array, slot, NULL)?;
            }
        }
        let size = self.len(ctx, map)?;
        self.resized(ctx, map, -size)
    }

    /// The hash kept in a node. `HashMap` folds the high half into the low one, which picks the slot.
    fn hash(&self, ctx: &mut NativeCtx<'_>, key: &Value) -> Result<i32, JavaFault> {
        if self.order == Order::Falling && matches!(key, Value::Ref(JRef::NULL)) {
            return Err(JavaFault::NullPointerException);
        }
        let h = hash_code(ctx, key)?;
        Ok(if self.order == Order::Rising { h ^ (h as u32 >> 16) as i32 } else { h })
    }

    fn slot(&self, hash: i32, slots: i32) -> i32 {
        // The length is a power of two when all 32 bits count.
        let bits = if self.order == Order::Rising { hash as u32 } else { hash as u32 & i32::MAX as u32 };
        (bits % slots as u32) as i32
    }

    fn head(&self, ctx: &mut NativeCtx<'_>, array: JRef, slot: i32) -> Result<Option<JRef>, JavaFault> {
        match arr_get(ctx, array, slot)? {
            Value::Ref(node) => Ok((!node.is_null()).then_some(node)),
            other => Err(icce(format!("{}: slot {slot} holds {other:?}", self.class))),
        }
    }

    fn place(&self, ctx: &mut NativeCtx<'_>, array: JRef, key: &Value, hash: i32) -> Result<Place, JavaFault> {
        let slot = self.slot(hash, arr_len(ctx, array));
        let mut place = Place { slot, before: None, node: self.head(ctx, array, slot)? };
        while let Some(node) = place.node {
            if fget_int(ctx, node, HASH, self.node)? == hash {
                let held = self.key(ctx, node)?;
                if values_equal(ctx, key, &held)? {
                    break;
                }
            }
            place = Place { slot, before: Some(node), node: self.following(ctx, node)? };
        }
        Ok(place)
    }

    pub(crate) fn find(&self, ctx: &mut NativeCtx<'_>, map: JRef, key: &Value) -> Result<Option<JRef>, JavaFault> {
        let hash = self.hash(ctx, key)?;
        match self.array(ctx, map)? {
            Some(array) => Ok(self.place(ctx, array, key, hash)?.node),
            None => Ok(None),
        }
    }

    /// Puts the node into its slot of `array`; `last` is the end of the chain there.
    fn attach(
        &self,
        ctx: &mut NativeCtx<'_>,
        array: JRef,
        slot: i32,
        last: Option<JRef>,
        node: JRef,
    ) -> Result<(), JavaFault> {
        if self.order == Order::Falling {
            let head = self.head(ctx, array, slot)?;
            self.link(ctx, node, head)?;
        } else if let Some(last) = last {
            return self.link(ctx, last, Some(node));
        }
        arr_set(ctx, array, slot, Value::Ref(node))
    }

    /// Puts every node into a longer array, in the order of a walk.
    fn grow(&self, ctx: &mut NativeCtx<'_>, map: JRef, old: JRef) -> Result<JRef, JavaFault> {
        let slots = arr_len(ctx, old);
        let odd = i32::from(self.order == Order::Falling);
        let Some(more) = slots.checked_mul(2).and_then(|n| n.checked_add(odd)) else { return Ok(old) };
        let array = self.new_array(ctx, map, more)?;
        let mut last = vec![None; if odd == 0 { more as usize } else { 0 }];
        for step in 0..slots {
            ctx.local_frame(|ctx| {
                for node in self.chain(ctx, old, self.nth_slot(step, slots))? {
                    let slot = self.slot(fget_int(ctx, node, HASH, self.node)?, more);
                    self.link(ctx, node, None)?;
                    let end = last.get_mut(slot as usize);
                    self.attach(ctx, array, slot, end.as_ref().and_then(|e| **e), node)?;
                    if let Some(end) = end {
                        *end = Some(node);
                    }
                }
                Ok::<(), JavaFault>(())
            })?;
        }
        Ok(array)
    }

    /// Whether `size` nodes are more than three quarters of the table should hold.
    fn is_full(slots: i32, size: i32) -> bool {
        i64::from(size) > i64::from(slots) * 3 / 4
    }

    /// Stores the value and gives the one it replaces, if the key was there.
    pub(crate) fn put(
        &self,
        ctx: &mut NativeCtx<'_>,
        map: JRef,
        key: Value,
        value: Value,
    ) -> Result<Option<Value>, JavaFault> {
        let hash = self.hash(ctx, &key)?;
        let mut array = match self.array(ctx, map)? {
            Some(array) => array,
            None => self.new_array(ctx, map, self.slots)?,
        };
        let mut place = self.place(ctx, array, &key, hash)?;
        if let Some(node) = place.node {
            let old = self.value(ctx, node)?;
            self.set_value(ctx, node, value)?;
            return Ok(Some(old));
        }
        let size = self.len(ctx, map)? + 1;
        let full = Self::is_full(arr_len(ctx, array), size);
        // Hashtable grows before it adds, which puts the new node ahead of those that move.
        if full && self.order == Order::Falling {
            array = self.grow(ctx, map, array)?;
            place.slot = self.slot(hash, arr_len(ctx, array));
        }
        let node = alloc(ctx, self.node)?;
        fset_int(ctx, node, HASH, self.node, hash)?;
        fset(ctx, node, KEY, self.node, key)?;
        self.set_value(ctx, node, value)?;
        self.attach(ctx, array, place.slot, place.before, node)?;
        self.resized(ctx, map, 1)?;
        if full && self.order == Order::Rising {
            self.grow(ctx, map, array)?;
        }
        Ok(None)
    }

    /// Takes the key out and gives its value, if it was there.
    pub(crate) fn remove(&self, ctx: &mut NativeCtx<'_>, map: JRef, key: &Value) -> Result<Option<Value>, JavaFault> {
        let hash = self.hash(ctx, key)?;
        let Some(array) = self.array(ctx, map)? else { return Ok(None) };
        let place = self.place(ctx, array, key, hash)?;
        let Some(node) = place.node else { return Ok(None) };
        let rest = self.following(ctx, node)?;
        match place.before {
            Some(before) => self.link(ctx, before, rest)?,
            None => arr_set(ctx, array, place.slot, Value::Ref(rest.unwrap_or(JRef::NULL)))?,
        }
        self.resized(ctx, map, -1)?;
        self.value(ctx, node).map(Some)
    }

    fn nth_slot(&self, step: i32, slots: i32) -> i32 {
        if self.order == Order::Rising { step } else { slots - 1 - step }
    }

    fn chain(&self, ctx: &mut NativeCtx<'_>, array: JRef, slot: i32) -> Result<Vec<JRef>, JavaFault> {
        let mut nodes = Vec::new();
        let mut node = self.head(ctx, array, slot)?;
        while let Some(n) = node {
            nodes.push(n);
            node = self.following(ctx, n)?;
        }
        Ok(nodes)
    }

    /// Every node, in the order of a walk. Collected first, because callers run Java code between them.
    pub(crate) fn all(&self, ctx: &mut NativeCtx<'_>, map: JRef) -> Result<Vec<JRef>, JavaFault> {
        let mut nodes = Vec::new();
        if let Some(array) = self.array(ctx, map)? {
            let slots = arr_len(ctx, array);
            for step in 0..slots {
                nodes.extend(self.chain(ctx, array, self.nth_slot(step, slots))?);
            }
        }
        Ok(nodes)
    }

    /// The first node of a walk that has `step` slots behind it, and how many it then has.
    pub(crate) fn walk_on(
        &self,
        ctx: &mut NativeCtx<'_>,
        array: JRef,
        step: i32,
    ) -> Result<(Option<JRef>, i32), JavaFault> {
        let slots = arr_len(ctx, array);
        for step in step..slots {
            if let Some(node) = self.head(ctx, array, self.nth_slot(step, slots))? {
                return Ok((Some(node), step + 1));
            }
        }
        Ok((None, slots))
    }

    /// The first key with this value.
    pub(crate) fn key_of(&self, ctx: &mut NativeCtx<'_>, map: JRef, v: &Value) -> Result<Option<Value>, JavaFault> {
        for node in self.all(ctx, map)? {
            let held = self.value(ctx, node)?;
            if values_equal(ctx, v, &held)? {
                return self.key(ctx, node).map(Some);
            }
        }
        Ok(None)
    }
}
