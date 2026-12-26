//! Shortcuts for hot natives.
//!
//! A leaf answers the plain case of a native from the caller's registers, without
//! boxing arguments or minting handles, and otherwise declines before changing
//! anything: the native registered under the same key then runs as if there were no
//! leaf. Faults and odd cases therefore have one implementation, the native's.
//!
//! Leaves neither run Java code nor collect, so every object they see stays put and
//! alive for the whole call. The `'a` on [`Obj`] keeps them from outliving it.
#![allow(unsafe_code)] // Reads objects by address; each accessor states its bound.

use std::marker::PhantomData;

use crate::fast::Kind;
use crate::interp::Machine;
use crate::lookup::FieldName;
use crate::mem::objmodel;
use crate::objects::{KIND_ARRAY, KIND_CLASS, KIND_PRIM_ARRAY, KIND_STR};

/// Receiver included.
pub const MAX_ARGS: usize = 4;

/// `None` declines.
pub type LeafFn = for<'a> fn(&mut Leaf<'a>) -> Option<Reply<'a>>;

/// Ties a value to one leaf call; invariant, so calls cannot be confused.
type Brand<'a> = PhantomData<fn(&'a ()) -> &'a ()>;

/// The address of a live object.
#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Obj<'a>(u32, Brand<'a>);

pub enum Reply<'a> {
    Void,
    /// An `int` or narrower.
    Int(i32),
    /// `None` is `null`.
    Ref(Option<Obj<'a>>),
}

pub struct Leaf<'a> {
    machine: &'a mut Machine,
    args: [(Kind, u64); MAX_ARGS],
    brand: Brand<'a>,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Units<'l>(&'l [[u8; 2]]);

impl Units<'_> {
    /// In UTF-16 units.
    pub fn len(self) -> usize {
        self.0.len()
    }

    pub fn is_empty(self) -> bool {
        self.0.is_empty()
    }

    pub fn get(self, i: usize) -> Option<u16> {
        self.0.get(i).map(|&b| u16::from_le_bytes(b))
    }
}

impl<'l> Units<'l> {
    pub fn iter(self) -> impl ExactSizeIterator<Item = u16> + 'l {
        self.0.iter().map(|&b| u16::from_le_bytes(b))
    }
}

impl<'a> Leaf<'a> {
    /// `args` hold what `Kind` says, and this thread owns the heap.
    pub(crate) fn new(machine: &'a mut Machine, args: [(Kind, u64); MAX_ARGS]) -> Leaf<'a> {
        debug_assert!(machine.mem.held_here());
        Leaf { machine, args, brand: PhantomData }
    }

    /// The word of `reply` in a register of the method's return type.
    pub(crate) fn word(reply: &Reply<'_>, ret: Option<Kind>) -> Option<u64> {
        match (reply, ret) {
            (Reply::Void, None) => Some(0),
            (Reply::Int(i), Some(Kind::Int)) => Some(u64::from(*i as u32)),
            (Reply::Ref(r), Some(Kind::Ref)) => Some(r.map_or(0, |o| u64::from(o.0))),
            _ => None,
        }
    }

    /// The receiver is argument 0.
    #[inline]
    pub fn int(&self, i: usize) -> Option<i32> {
        match self.args.get(i)? {
            (Kind::Int, w) => Some(*w as i32),
            _ => None,
        }
    }

    /// `Some(None)` is `null`.
    #[inline]
    pub fn reference(&self, i: usize) -> Option<Option<Obj<'a>>> {
        match self.args.get(i)? {
            (Kind::Ref, w) => Some(self.obj(*w as u32)),
            _ => None,
        }
    }

    /// Declines for `null`.
    #[inline]
    pub fn object(&self, i: usize) -> Option<Obj<'a>> {
        self.reference(i)?
    }

    #[inline]
    fn obj(&self, addr: u32) -> Option<Obj<'a>> {
        (addr != 0).then_some(Obj(addr, self.brand))
    }

    /// Pointer to `T` at `offset` in `o`; the caller keeps it inside the object.
    #[inline]
    fn at<T>(&self, o: Obj<'a>, offset: u32) -> *mut T {
        // SAFETY: the heap is owned and `o` is a live object in the arena.
        unsafe { self.machine.mem.arena_base().add(o.0 as usize + offset as usize).cast() }
    }

    #[inline]
    fn class(&self, o: Obj<'a>) -> u32 {
        // SAFETY: every object starts with its class id.
        unsafe { self.at::<u32>(o, 0).read() }
    }

    #[inline]
    fn kind(&self, o: Obj<'a>) -> Option<u8> {
        self.machine.class_kind(self.class(o))
    }

    #[inline]
    pub fn is_string(&self, o: Obj<'a>) -> bool {
        self.kind(o).is_some_and(|k| k & KIND_STR != 0)
    }

    /// Whether the runtime class of `o` is the root scope's `name`, not a subclass.
    pub fn is_exactly(&mut self, o: Obj<'a>, name: &'static str) -> bool {
        self.class(o) == self.machine.class_id(name)
    }

    #[inline]
    fn field_offset(&mut self, o: Obj<'a>, f: &FieldName) -> Option<u32> {
        let class = self.class(o);
        if let Some(offset) = self.machine.lookups().field(class, f) {
            return Some(offset);
        }
        if self.kind(o)? & (KIND_STR | KIND_CLASS | KIND_ARRAY) != 0 {
            return None;
        }
        // SAFETY: `o` is live and the heap owned.
        let handle = unsafe { self.machine.mem.owned_handle(o.0) };
        self.machine.field_offset(handle, f).ok()
    }

    /// Declines if `o` has no such field, or it is not an `int` or narrower.
    #[inline]
    pub fn get_int(&mut self, o: Obj<'a>, f: &FieldName) -> Option<i32> {
        if !matches!(f.descriptor, "I" | "S" | "B" | "C" | "Z") {
            return None;
        }
        let offset = self.field_offset(o, f)?;
        // SAFETY: a declared 32-bit field of the object's class.
        Some(unsafe { self.at::<i32>(o, offset).read() })
    }

    /// Only for `int` fields; declines like [`Self::get_int`].
    #[inline]
    pub fn set_int(&mut self, o: Obj<'a>, f: &FieldName, v: i32) -> Option<()> {
        if f.descriptor != "I" {
            return None;
        }
        let offset = self.field_offset(o, f)?;
        // SAFETY: as in `get_int`.
        unsafe { self.at::<i32>(o, offset).write(v) };
        Some(())
    }

    /// `Some(None)` is `null`.
    #[inline]
    pub fn get_ref(&mut self, o: Obj<'a>, f: &FieldName) -> Option<Option<Obj<'a>>> {
        if !f.descriptor.starts_with(['L', '[']) {
            return None;
        }
        let offset = self.field_offset(o, f)?;
        // SAFETY: a declared reference field, which holds 0 or a live object.
        Some(self.obj(unsafe { self.at::<u32>(o, offset).read() }))
    }

    /// Store a reference field. The caller answers for the value's type, as natives do.
    #[inline]
    pub fn set_ref(&mut self, o: Obj<'a>, f: &FieldName, v: Option<Obj<'a>>) -> Option<()> {
        if !f.descriptor.starts_with(['L', '[']) {
            return None;
        }
        let offset = self.field_offset(o, f)?;
        // SAFETY: as in `get_ref`.
        unsafe { self.at::<u32>(o, offset).write(v.map_or(0, |v| v.0)) };
        Some(())
    }

    /// Declines for other objects.
    #[inline]
    pub fn ref_array(&self, o: Obj<'a>) -> Option<RefArray<'a>> {
        if self.kind(o)? & (KIND_ARRAY | KIND_PRIM_ARRAY) != KIND_ARRAY {
            return None;
        }
        // SAFETY: arrays carry their length here.
        let len = unsafe { self.at::<u32>(o, objmodel::REF_ARRAY_LEN_OFF).read() };
        Some(RefArray { obj: o, len })
    }

    /// Declines when out of bounds.
    #[inline]
    pub fn element(&self, a: RefArray<'a>, i: i32) -> Option<Option<Obj<'a>>> {
        let slot = self.slot(a, i)?;
        // SAFETY: `slot` is an element, which holds 0 or a live object.
        Some(self.obj(unsafe { slot.read() }))
    }

    /// Store element `i`; declines when out of bounds. No array-store check: for
    /// arrays only natives write to.
    #[inline]
    pub fn set_element(&mut self, a: RefArray<'a>, i: i32, v: Option<Obj<'a>>) -> Option<()> {
        let slot = self.slot(a, i)?;
        // SAFETY: as in `element`.
        unsafe { slot.write(v.map_or(0, |v| v.0)) };
        Some(())
    }

    #[inline]
    fn slot(&self, a: RefArray<'a>, i: i32) -> Option<*mut u32> {
        let i = u32::try_from(i).ok().filter(|&i| i < a.len)?;
        Some(self.at(a.obj, objmodel::REF_ARRAY_SLOTS_OFF + i * 4))
    }

    /// Declines for anything but a string.
    #[inline]
    pub fn units(&self, o: Obj<'a>) -> Option<Units<'_>> {
        if !self.is_string(o) {
            return None;
        }
        // SAFETY: a string holds 0 or the address of its content, which starts with
        // its length and is never written once the string is visible to a leaf.
        unsafe {
            let Some(content) = self.obj(self.at::<u32>(o, objmodel::STRING_REF_OFF).read()) else {
                return Some(Units(&[]));
            };
            let len = self.at::<u32>(content, objmodel::STR_CONTENT_LEN_OFF).read();
            let data = self.at::<[u8; 2]>(content, objmodel::STR_CONTENT_DATA_OFF);
            Some(Units(std::slice::from_raw_parts(data, len as usize)))
        }
    }

    /// Write `units` into the `char[]` `array` from index `at`. Declines, writing
    /// nothing, if `array` is no `char[]` or they do not fit.
    pub fn put_chars(&self, array: Obj<'a>, at: i32, units: impl ExactSizeIterator<Item = u16>) -> Option<()> {
        if !self.machine.class_name_is(self.class(array), "[C") {
            return None;
        }
        // SAFETY: arrays carry their length here.
        let len = unsafe { self.at::<u32>(array, objmodel::PRIM_ARRAY_LEN_OFF).read() } as usize;
        let at = usize::try_from(at).ok()?;
        let end = at.checked_add(units.len()).filter(|&end| end <= len)?;
        let data = self.at::<[u8; 8]>(array, objmodel::PRIM_ARRAY_DATA_OFF);
        for (i, u) in (at..end).zip(units) {
            // SAFETY: `i < end <= len`; a char element is one 64-bit word.
            unsafe { data.add(i).write(u64::from(u).to_le_bytes()) };
        }
        Some(())
    }
}

#[derive(Copy, Clone)]
pub struct RefArray<'a> {
    obj: Obj<'a>,
    len: u32,
}

impl RefArray<'_> {
    pub fn len(self) -> i32 {
        self.len as i32
    }

    pub fn is_empty(self) -> bool {
        self.len == 0
    }
}
