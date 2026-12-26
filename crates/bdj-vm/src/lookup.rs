//! Per-thread caches in front of the shared class tables, for natives, which name
//! the classes and fields they work on.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use crate::error::JavaFault;
use crate::interp::Machine;
use crate::mem::JRef;
use crate::resolve::{ClassEntry, ScopeId};

/// An instance field as the class declaring it spells it.
#[derive(Copy, Clone, Debug)]
pub struct FieldName {
    pub name: &'static str,
    pub descriptor: &'static str,
    /// Internal name of the declaring class.
    pub owner: &'static str,
}

impl FieldName {
    /// Same strings in memory. Equal names at different addresses only cost a miss.
    fn is(&self, other: &FieldName) -> bool {
        std::ptr::eq(self.name, other.name)
            && std::ptr::eq(self.descriptor, other.descriptor)
            && std::ptr::eq(self.owner, other.owner)
    }

    fn slot(&self, class: u32) -> usize {
        let at = |s: &str| s.as_ptr() as usize;
        let h = at(self.name) ^ at(self.owner).rotate_left(7) ^ (class as usize).wrapping_mul(0x9E37_79B1);
        (h ^ (h >> 9)) % FIELD_SLOTS
    }
}

const FIELD_SLOTS: usize = 512;
const CLASS_SLOTS: usize = 128;

struct CachedField {
    /// Registry id of the receiver's class.
    class: u32,
    field: FieldName,
    offset: u32,
}

/// A direct-mapped cache.
pub(crate) type Slots<T> = Box<[Option<T>]>;

pub(crate) struct LookupCache {
    /// The code epoch the entries were made under.
    epoch: u64,
    fields: Slots<CachedField>,
    /// Linked classes by class id - 1.
    runtime: Vec<Option<Arc<ClassEntry>>>,
    /// Linked classes by the scope and name they were asked for with.
    named: Slots<(ScopeId, Arc<ClassEntry>)>,
    /// Registry ids by scope and name.
    ids: Slots<(ScopeId, Box<str>, u32)>,
}

impl LookupCache {
    pub(crate) fn new() -> LookupCache {
        LookupCache {
            epoch: 0,
            fields: std::iter::repeat_with(|| None).take(FIELD_SLOTS).collect(),
            runtime: Vec::new(),
            named: std::iter::repeat_with(|| None).take(CLASS_SLOTS).collect(),
            ids: std::iter::repeat_with(|| None).take(CLASS_SLOTS).collect(),
        }
    }

    fn clear(&mut self) {
        self.fields.fill_with(|| None);
        self.runtime.clear();
        self.named.fill_with(|| None);
        self.ids.fill_with(|| None);
    }

    fn named_slot(scope: ScopeId, name: &str) -> usize {
        let b = name.as_bytes();
        let tail = b.iter().rev().take(8).fold(scope.0 as usize, |h, &c| h.wrapping_mul(31) + usize::from(c));
        (tail ^ b.len()) % CLASS_SLOTS
    }

    pub(crate) fn named(&self, scope: ScopeId, name: &str) -> Option<&Arc<ClassEntry>> {
        let (s, entry) = self.named[Self::named_slot(scope, name)].as_ref()?;
        (*s == scope && entry.name == name).then_some(entry)
    }

    pub(crate) fn put_named(&mut self, scope: ScopeId, name: &str, entry: &Arc<ClassEntry>) {
        self.named[Self::named_slot(scope, name)] = Some((scope, Arc::clone(entry)));
    }

    pub(crate) fn class_id(&self, scope: ScopeId, name: &str) -> Option<u32> {
        let (s, known, id) = self.ids[Self::named_slot(scope, name)].as_ref()?;
        (*s == scope && **known == *name).then_some(*id)
    }

    pub(crate) fn put_class_id(&mut self, scope: ScopeId, name: &str, id: u32) {
        self.ids[Self::named_slot(scope, name)] = Some((scope, name.into(), id));
    }

    #[inline]
    pub(crate) fn field(&self, class: u32, field: &FieldName) -> Option<u32> {
        let known = self.fields[field.slot(class)].as_ref()?;
        (known.class == class && known.field.is(field)).then_some(known.offset)
    }

    pub(crate) fn runtime(&self, class: u32) -> Option<&Arc<ClassEntry>> {
        self.runtime.get((class as usize).checked_sub(1)?)?.as_ref()
    }

    pub(crate) fn put_runtime(&mut self, class: u32, entry: &Arc<ClassEntry>) {
        let i = class as usize - 1;
        if i >= self.runtime.len() {
            self.runtime.resize(i + 1, None);
        }
        self.runtime[i] = Some(Arc::clone(entry));
    }
}

impl Machine {
    /// The caches, emptied if a class was redefined since they were filled.
    #[inline]
    pub(crate) fn lookups(&mut self) -> &mut LookupCache {
        let now = self.code_epoch.load(Ordering::Acquire);
        if now != self.lookups.epoch {
            self.lookups.epoch = now;
            self.lookups.clear();
        }
        &mut self.lookups
    }

    /// The byte offset of `field` in the instance `r`.
    pub fn field_offset(&mut self, r: JRef, field: &FieldName) -> Result<u32, JavaFault> {
        let class = self.obj_class_id(r)?;
        if let Some(offset) = self.lookups().field(class, field) {
            return Ok(offset);
        }
        let missing = |why: String| JavaFault::IncompatibleClassChangeError { what: format!("{}: {why}", field.name) };
        if !self.is_instance_obj(r) {
            return Err(missing("receiver lost its instance kind".into()));
        }
        let entry = self.runtime_class(r).map_err(JavaFault::from)?;
        let layout = self.instance_layout(&entry).map_err(JavaFault::from)?;
        let offset = layout
            .slot_of(field.name, field.descriptor, field.owner)
            .and_then(|s| layout.offsets.get(s).copied())
            .ok_or_else(|| missing(format!("the receiver's hierarchy declares no {}.{}", field.owner, field.name)))?;
        self.lookups().fields[field.slot(class)] = Some(CachedField { class, field: *field, offset });
        Ok(offset)
    }
}
