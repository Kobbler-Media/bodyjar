//! Shortcuts for the natives menus call most (see [`bdj_vm::leaf`]).
//!
//! Each one handles only the simple case. Growth, faults, keys other than `String` and `Integer`,
//! and inconsistent internals are left to the native.

use bdj_vm::leaf::{Leaf, LeafFn, Obj, RefArray, Reply, Units};
use bdj_vm::lookup::FieldName;
use bdj_vm::native::NativeRegistry;

use crate::collections::{ABSTRACT_LIST, ARRAY_LIST, VECTOR};
use crate::buckets;
use crate::stringbuilder::{SBF_CLASS, SB_CLASS};
use crate::wrapper::INTEGER;

const STRING: &str = "java/lang/String";
const MATH: &str = crate::math::CLASS;

/// Bucket nodes visited before leaving a chain to the native, so that a corrupted,
/// cyclic one cannot hold up a collection.
const CHAIN_LIMIT: usize = 64;

/// Put the shortcuts in front of the registered natives.
pub(crate) fn register(reg: &mut NativeRegistry) {
    let leaves: &[(&'static str, &'static str, &'static str, LeafFn)] = &[
        (STRING, "length", "()I", string_length),
        (STRING, "isEmpty", "()Z", string_is_empty),
        (STRING, "charAt", "(I)C", string_char_at),
        (STRING, "equals", "(Ljava/lang/Object;)Z", string_equals),
        (STRING, "hashCode", "()I", string_hash_code),
        (MATH, "abs", "(I)I", |l| Some(Reply::Int(l.int(0)?.wrapping_abs()))),
        (MATH, "max", "(II)I", |l| Some(Reply::Int(l.int(0)?.max(l.int(1)?)))),
        (MATH, "min", "(II)I", |l| Some(Reply::Int(l.int(0)?.min(l.int(1)?)))),
        (INTEGER, "<init>", "(I)V", integer_init),
        (INTEGER, "intValue", "()I", integer_value),
        (INTEGER, "hashCode", "()I", integer_value),
        (SB_CLASS, "length", "()I", |l| builder_length(l, &BUILDER)),
        (SB_CLASS, "append", "(C)Ljava/lang/StringBuilder;", |l| append_char(l, &BUILDER)),
        (SB_CLASS, "append", "(I)Ljava/lang/StringBuilder;", |l| append_int(l, &BUILDER)),
        (SB_CLASS, "append", "(Ljava/lang/String;)Ljava/lang/StringBuilder;", |l| append_string(l, &BUILDER)),
        (SBF_CLASS, "length", "()I", |l| builder_length(l, &BUFFER)),
        (SBF_CLASS, "append", "(C)Ljava/lang/StringBuffer;", |l| append_char(l, &BUFFER)),
        (SBF_CLASS, "append", "(I)Ljava/lang/StringBuffer;", |l| append_int(l, &BUFFER)),
        (SBF_CLASS, "append", "(Ljava/lang/String;)Ljava/lang/StringBuffer;", |l| append_string(l, &BUFFER)),
        (VECTOR, "size", "()I", |l| size(l, &VECTOR_LIST.size)),
        (VECTOR, "get", "(I)Ljava/lang/Object;", |l| list_get(l, &VECTOR_LIST)),
        (VECTOR, "elementAt", "(I)Ljava/lang/Object;", |l| list_get(l, &VECTOR_LIST)),
        (VECTOR, "add", "(Ljava/lang/Object;)Z", |l| list_add(l, &VECTOR_LIST, Reply::Int(1))),
        (VECTOR, "addElement", "(Ljava/lang/Object;)V", |l| list_add(l, &VECTOR_LIST, Reply::Void)),
        (ARRAY_LIST, "size", "()I", |l| size(l, &PLAIN_LIST.size)),
        (ARRAY_LIST, "get", "(I)Ljava/lang/Object;", |l| list_get(l, &PLAIN_LIST)),
        (ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", |l| list_add(l, &PLAIN_LIST, Reply::Int(1))),
        (buckets::HASH_MAP.class, "size", "()I", |l| size(l, &HASH_MAP_TABLE.size)),
        (buckets::HASH_MAP.class, "get", MAP_GET, |l| map_get(l, &HASH_MAP_TABLE)),
        (buckets::HASH_MAP.class, "put", MAP_PUT, |l| map_put(l, &HASH_MAP_TABLE)),
        (buckets::HASHTABLE.class, "size", "()I", |l| size(l, &HASHTABLE_TABLE.size)),
        (buckets::HASHTABLE.class, "get", MAP_GET, |l| map_get(l, &HASHTABLE_TABLE)),
        (buckets::HASHTABLE.class, "put", MAP_PUT, |l| map_put(l, &HASHTABLE_TABLE)),
    ];
    for &(class, name, descriptor, leaf) in leaves {
        reg.register_leaf(class, name, descriptor, leaf);
    }
}

const MAP_GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const MAP_PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

const fn field(owner: &'static str, name: &'static str, descriptor: &'static str) -> FieldName {
    FieldName { name, descriptor, owner }
}

fn string_length<'a>(l: &mut Leaf<'a>) -> Option<Reply<'a>> {
    let this = l.object(0)?;
    Some(Reply::Int(l.units(this)?.len() as i32))
}

fn string_is_empty<'a>(l: &mut Leaf<'a>) -> Option<Reply<'a>> {
    let this = l.object(0)?;
    Some(Reply::Int(i32::from(l.units(this)?.is_empty())))
}

fn string_char_at<'a>(l: &mut Leaf<'a>) -> Option<Reply<'a>> {
    let (this, i) = (l.object(0)?, usize::try_from(l.int(1)?).ok()?);
    l.units(this)?.get(i).map(|unit| Reply::Int(i32::from(unit)))
}

fn string_equals<'a>(l: &mut Leaf<'a>) -> Option<Reply<'a>> {
    let this = l.units(l.object(0)?)?;
    let equal = l.reference(1)?.and_then(|other| l.units(other)).is_some_and(|other| this == other);
    Some(Reply::Int(i32::from(equal)))
}

fn string_hash_code<'a>(l: &mut Leaf<'a>) -> Option<Reply<'a>> {
    let this = l.object(0)?;
    Some(Reply::Int(hash_of(l.units(this)?)))
}

fn hash_of(units: Units<'_>) -> i32 {
    units.iter().fold(0i32, |h, unit| h.wrapping_mul(31).wrapping_add(i32::from(unit)))
}

const INTEGER_VALUE: FieldName = field(INTEGER, "value", "I");

/// Also `hashCode`, which is the value.
fn integer_value<'a>(l: &mut Leaf<'a>) -> Option<Reply<'a>> {
    let this = l.object(0)?;
    l.get_int(this, &INTEGER_VALUE).map(Reply::Int)
}

fn integer_init<'a>(l: &mut Leaf<'a>) -> Option<Reply<'a>> {
    let (this, value) = (l.object(0)?, l.int(1)?);
    l.set_int(this, &INTEGER_VALUE, value)?;
    Some(Reply::Void)
}

struct Builder {
    class: &'static str,
    value: FieldName,
    count: FieldName,
}

const fn builder(class: &'static str) -> Builder {
    Builder { class, value: field(class, "value", "[C"), count: field(class, "count", "I") }
}

static BUILDER: Builder = builder(SB_CLASS);
static BUFFER: Builder = builder(SBF_CLASS);

/// The receiver, its `char[]` and how much of that is used.
fn open<'a>(l: &mut Leaf<'a>, b: &Builder) -> Option<(Obj<'a>, Obj<'a>, i32)> {
    let this = l.object(0)?;
    if !l.is_exactly(this, b.class) {
        return None;
    }
    let (value, count) = (l.get_ref(this, &b.value)??, l.get_int(this, &b.count)?);
    Some((this, value, count))
}

fn builder_length<'a>(l: &mut Leaf<'a>, b: &Builder) -> Option<Reply<'a>> {
    let (_, value, count) = open(l, b)?;
    // Writes nothing: only checks the count against the array.
    l.put_chars(value, count, std::iter::empty())?;
    Some(Reply::Int(count))
}

fn append<'a>(l: &mut Leaf<'a>, b: &Builder, units: impl ExactSizeIterator<Item = u16>) -> Option<Reply<'a>> {
    let (this, value, count) = open(l, b)?;
    let end = count.checked_add(i32::try_from(units.len()).ok()?)?;
    l.put_chars(value, count, units)?;
    l.set_int(this, &b.count, end)?;
    Some(Reply::Ref(Some(this)))
}

fn append_char<'a>(l: &mut Leaf<'a>, b: &Builder) -> Option<Reply<'a>> {
    let unit = l.int(1)? as u16;
    append(l, b, std::iter::once(unit))
}

fn append_int<'a>(l: &mut Leaf<'a>, b: &Builder) -> Option<Reply<'a>> {
    let v = l.int(1)?;
    let mut digits = [0u16; 11];
    let (mut at, mut rest) = (digits.len(), v.unsigned_abs());
    loop {
        at -= 1;
        digits[at] = u16::from(b'0') + (rest % 10) as u16;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    if v < 0 {
        at -= 1;
        digits[at] = u16::from(b'-');
    }
    append(l, b, digits[at..].iter().copied())
}

fn append_string<'a>(l: &mut Leaf<'a>, b: &Builder) -> Option<Reply<'a>> {
    let text = l.object(1)?;
    let (this, value, count) = open(l, b)?;
    let units = l.units(text)?;
    let end = count.checked_add(i32::try_from(units.len()).ok()?)?;
    l.put_chars(value, count, units.iter())?;
    l.set_int(this, &b.count, end)?;
    Some(Reply::Ref(Some(this)))
}

struct List {
    data: FieldName,
    size: FieldName,
    changes: FieldName,
}

const fn list(class: &'static str, size: &'static str) -> List {
    List {
        data: field(class, "elementData", "[Ljava/lang/Object;"),
        size: field(class, size, "I"),
        changes: field(ABSTRACT_LIST, "modCount", "I"),
    }
}

static VECTOR_LIST: List = list(VECTOR, "elementCount");
static PLAIN_LIST: List = list(ARRAY_LIST, "size");

fn size<'a>(l: &mut Leaf<'a>, count: &FieldName) -> Option<Reply<'a>> {
    let this = l.object(0)?;
    l.get_int(this, count).map(Reply::Int)
}

fn array<'a>(l: &mut Leaf<'a>, this: Obj<'a>, f: &FieldName) -> Option<RefArray<'a>> {
    let data = l.get_ref(this, f)??;
    l.ref_array(data)
}

fn list_get<'a>(l: &mut Leaf<'a>, list: &List) -> Option<Reply<'a>> {
    let (this, i) = (l.object(0)?, l.int(1)?);
    if i >= l.get_int(this, &list.size)? {
        return None;
    }
    let data = array(l, this, &list.data)?;
    l.element(data, i).map(Reply::Ref)
}

fn list_add<'a>(l: &mut Leaf<'a>, list: &List, done: Reply<'a>) -> Option<Reply<'a>> {
    let (this, value) = (l.object(0)?, l.reference(1)?);
    let (size, changes) = (l.get_int(this, &list.size)?, l.get_int(this, &list.changes)?);
    let data = array(l, this, &list.data)?;
    l.set_element(data, size, value)?;
    l.set_int(this, &list.size, size + 1)?;
    l.set_int(this, &list.changes, changes.wrapping_add(1))?;
    Some(done)
}

struct Table {
    buckets: FieldName,
    size: FieldName,
    hash: FieldName,
    key: FieldName,
    value: FieldName,
    next: FieldName,
    /// `HashMap`: hashes are spread and `null` is a key and a value like any other.
    spread: bool,
}

const fn table(class: &'static str, size: &'static str, node: &'static str, nodes: &'static str, spread: bool) -> Table {
    Table {
        buckets: field(class, "table", nodes),
        size: field(class, size, "I"),
        hash: field(node, "hash", "I"),
        key: field(node, "key", "Ljava/lang/Object;"),
        value: field(node, "value", "Ljava/lang/Object;"),
        next: field(node, "next", nodes),
        spread,
    }
}

static HASH_MAP_TABLE: Table = table(buckets::HASH_MAP.class, "size", buckets::HASH_MAP.node, "[Ljava/util/HashMap$Node;", true);
static HASHTABLE_TABLE: Table = table(buckets::HASHTABLE.class, "count", buckets::HASHTABLE.node, "[Ljava/util/Hashtable$Entry;", false);

/// A key whose `hashCode` and `equals` are known here.
#[derive(Copy, Clone)]
enum Key<'a> {
    Null,
    Text(Obj<'a>),
    Number(Obj<'a>, i32),
}

impl<'a> Key<'a> {
    fn new(l: &mut Leaf<'a>, key: Option<Obj<'a>>) -> Option<Key<'a>> {
        let Some(key) = key else { return Some(Key::Null) };
        if l.is_string(key) {
            return Some(Key::Text(key));
        }
        // Subclasses may override both methods.
        if !l.is_exactly(key, INTEGER) {
            return None;
        }
        Some(Key::Number(key, l.get_int(key, &INTEGER_VALUE)?))
    }

    fn hash(self, l: &Leaf<'a>) -> Option<i32> {
        Some(match self {
            Key::Null => 0,
            Key::Text(key) => hash_of(l.units(key)?),
            Key::Number(_, value) => value,
        })
    }

    fn matches(self, l: &mut Leaf<'a>, stored: Option<Obj<'a>>) -> Option<bool> {
        let same = match self {
            Key::Null => None,
            Key::Text(key) | Key::Number(key, _) => Some(key),
        };
        if stored == same {
            return Some(true);
        }
        Some(match (self, Key::new(l, stored)?) {
            (Key::Text(a), Key::Text(b)) => l.units(a)? == l.units(b)?,
            (Key::Number(_, a), Key::Number(_, b)) => a == b,
            _ => false,
        })
    }
}

/// The node holding argument 1, if there is one.
fn find<'a>(l: &mut Leaf<'a>, this: Obj<'a>, t: &Table) -> Option<Option<Obj<'a>>> {
    let key = l.reference(1)?;
    if key.is_none() && !t.spread {
        return None;
    }
    let key = Key::new(l, key)?;
    let mut hash = key.hash(l)?;
    let buckets = array(l, this, &t.buckets)?;
    if buckets.is_empty() {
        return None;
    }
    let bucket = if t.spread {
        hash ^= (hash as u32 >> 16) as i32;
        (buckets.len() - 1) & hash
    } else {
        (hash & i32::MAX) % buckets.len()
    };
    let mut node = l.element(buckets, bucket)?;
    for _ in 0..CHAIN_LIMIT {
        let Some(n) = node else { return Some(None) };
        if l.get_int(n, &t.hash)? == hash {
            let stored = l.get_ref(n, &t.key)?;
            if key.matches(l, stored)? {
                return Some(Some(n));
            }
        }
        node = l.get_ref(n, &t.next)?;
    }
    None
}

fn map_get<'a>(l: &mut Leaf<'a>, t: &Table) -> Option<Reply<'a>> {
    let this = l.object(0)?;
    match find(l, this, t)? {
        Some(node) => l.get_ref(node, &t.value).map(Reply::Ref),
        None => Some(Reply::Ref(None)),
    }
}

/// Replaces the value of a key already there.
fn map_put<'a>(l: &mut Leaf<'a>, t: &Table) -> Option<Reply<'a>> {
    let (this, value) = (l.object(0)?, l.reference(2)?);
    if value.is_none() && !t.spread {
        return None;
    }
    let node = find(l, this, t)??;
    let old = l.get_ref(node, &t.value)?;
    l.set_ref(node, &t.value, value)?;
    Some(Reply::Ref(old))
}
