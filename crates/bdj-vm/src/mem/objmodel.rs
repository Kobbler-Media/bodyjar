//! The byte layout of heap objects, and helpers that allocate them.
//!
//! | kind | payload after the 8-byte header |
//! |---|---|
//! | instance | fields, superclass first; `long` and `double` take 8 bytes, others 4 |
//! | reference array | `len: u32`, `elem_class_id: u32`, 4 bytes per slot |
//! | primitive array | `len: u32`, 8 bytes per element of any type |
//! | string | one reference to its content object |
//! | string content | `len: u32`, 2 bytes per UTF-16 unit |
//! | class object | nothing; the class registry has its name |
//!
//! Reference slots hold heap addresses, not [`JRef`] handles; 0 is null.

use super::handles::JRef;
use super::heap::HEADER_LEN;
use super::{MemError, MemoryCore, RefMap};

/// Bytes per reference slot, and per field of up to 32 bits.
pub const REF_SLOT: u32 = 4;
/// Bytes per primitive array element, and per `long` or `double` field.
pub const RAW_WORD: u32 = 8;
pub const UTF16_UNIT: u32 = 2;

/// Registry ids start at 1.
pub const UNASSIGNED_CLASS_ID: u32 = 0;
/// Class id of string content objects, which Java code never sees.
pub const CONTENT_CLASS_ID: u32 = UNASSIGNED_CLASS_ID;

/// The element type of a primitive array.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimElem {
    Boolean,
    Char,
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
}

impl PrimElem {
    pub fn from_letter(c: u8) -> Option<PrimElem> {
        Some(match c {
            b'Z' => PrimElem::Boolean,
            b'C' => PrimElem::Char,
            b'B' => PrimElem::Byte,
            b'S' => PrimElem::Short,
            b'I' => PrimElem::Int,
            b'J' => PrimElem::Long,
            b'F' => PrimElem::Float,
            b'D' => PrimElem::Double,
            _ => return None,
        })
    }

    pub fn letter(self) -> u8 {
        match self {
            PrimElem::Boolean => b'Z',
            PrimElem::Char => b'C',
            PrimElem::Byte => b'B',
            PrimElem::Short => b'S',
            PrimElem::Int => b'I',
            PrimElem::Long => b'J',
            PrimElem::Float => b'F',
            PrimElem::Double => b'D',
        }
    }

    /// The raw element for an `int` stored in this array type, narrowed as Java does. Fails for
    /// `long`, `float` and `double` elements.
    pub fn store_int(self, v: i32) -> Result<i64, MemError> {
        Ok(match self {
            PrimElem::Boolean => i64::from(v != 0),
            PrimElem::Char => i64::from(v as u16),
            PrimElem::Byte => i64::from(v as i8),
            PrimElem::Short => i64::from(v as i16),
            PrimElem::Int => i64::from(v),
            _ => return Err(MemError::Internal),
        })
    }

    /// The `int` a raw element loads as. Fails for `long`, `float` and `double` elements.
    pub fn load_int(self, raw: i64) -> Result<i32, MemError> {
        Ok(match self {
            PrimElem::Boolean => i32::from(raw != 0),
            PrimElem::Char => i32::from(raw as u16),
            PrimElem::Byte => i32::from(raw as i8),
            PrimElem::Short => i32::from(raw as i16),
            PrimElem::Int => raw as i32,
            _ => return Err(MemError::Internal),
        })
    }

    pub fn store_long(self, raw: i64) -> Result<i64, MemError> {
        match self {
            PrimElem::Long => Ok(raw),
            _ => Err(MemError::Internal),
        }
    }

    pub fn load_long(self, raw: i64) -> Result<i64, MemError> {
        match self {
            PrimElem::Long => Ok(raw),
            _ => Err(MemError::Internal),
        }
    }

    pub fn store_float_bits(self, bits: i32) -> Result<i64, MemError> {
        match self {
            PrimElem::Float => Ok(i64::from(bits)),
            _ => Err(MemError::Internal),
        }
    }

    pub fn load_float(self, raw: i64) -> Result<f32, MemError> {
        match self {
            PrimElem::Float => Ok(f32::from_bits(raw as u32)),
            _ => Err(MemError::Internal),
        }
    }

    pub fn store_double_bits(self, bits: i64) -> Result<i64, MemError> {
        match self {
            PrimElem::Double => Ok(bits),
            _ => Err(MemError::Internal),
        }
    }

    pub fn load_double(self, raw: i64) -> Result<f64, MemError> {
        match self {
            PrimElem::Double => Ok(f64::from_bits(raw as u64)),
            _ => Err(MemError::Internal),
        }
    }
}

/// Bytes a field takes; `None` for a malformed descriptor.
pub fn field_width(desc: &str) -> Option<u32> {
    match desc.as_bytes().first()? {
        b'J' | b'D' => Some(RAW_WORD),
        b'Z' | b'B' | b'C' | b'S' | b'I' | b'F' => Some(REF_SLOT),
        b'L' | b'[' => Some(REF_SLOT),
        _ => None,
    }
}

pub fn is_ref_desc(desc: &str) -> bool {
    matches!(desc.as_bytes().first(), Some(b'L' | b'['))
}

#[derive(Debug, Clone, Default)]
pub struct InstanceEncoding {
    /// Offset of each field from the object's start, in the order given.
    pub offsets: Vec<u32>,
    /// Offsets of the reference fields, ascending.
    pub oop_map: Vec<u32>,
    /// Payload bytes, without the header.
    pub size: u32,
}

/// Lay out fields given by descriptor, superclass first.
pub fn encode_instance_layout(descs: &[&str]) -> Result<InstanceEncoding, MemError> {
    let mut offsets = Vec::with_capacity(descs.len());
    let mut oop_map = Vec::new();
    let mut size = 0u32;
    for desc in descs {
        let w = field_width(desc).ok_or(MemError::Internal)?;
        let base = size
            .checked_add(HEADER_LEN)
            .ok_or(MemError::AllocationTooLarge)?;
        offsets.push(base);
        if is_ref_desc(desc) {
            oop_map.push(base);
        }
        size = size.checked_add(w).ok_or(MemError::AllocationTooLarge)?;
    }
    Ok(InstanceEncoding {
        offsets,
        oop_map,
        size,
    })
}

pub const REF_ARRAY_LEN_OFF: u32 = HEADER_LEN; // 8
/// The word holds the element type's class id, 0 when unknown.
pub const REF_ARRAY_ELEM_CLASS_OFF: u32 = HEADER_LEN + 4; // 12
pub const REF_ARRAY_SLOTS_OFF: u32 = HEADER_LEN + 8; // 16

pub fn ref_array_size(len: u32) -> Result<u32, MemError> {
    len.checked_mul(REF_SLOT)
        .and_then(|s| s.checked_add(2 * REF_SLOT))
        .ok_or(MemError::AllocationTooLarge)
}

pub fn ref_array_oop_map(len: u32) -> Vec<u32> {
    (0..len)
        .map(|i| REF_ARRAY_SLOTS_OFF + i * REF_SLOT)
        .collect()
}

pub fn ref_array_slot_off(i: u32) -> Result<u32, MemError> {
    REF_ARRAY_SLOTS_OFF
        .checked_add(i.checked_mul(REF_SLOT).ok_or(MemError::AllocationTooLarge)?)
        .ok_or(MemError::AllocationTooLarge)
}

pub const PRIM_ARRAY_LEN_OFF: u32 = HEADER_LEN; // 8
pub const PRIM_ARRAY_DATA_OFF: u32 = HEADER_LEN + 4; // 12

pub fn prim_array_size(len: u32) -> Result<u32, MemError> {
    len.checked_mul(RAW_WORD)
        .and_then(|s| s.checked_add(REF_SLOT))
        .ok_or(MemError::AllocationTooLarge)
}

pub fn prim_elem_off(i: u32) -> Result<u32, MemError> {
    PRIM_ARRAY_DATA_OFF
        .checked_add(i.checked_mul(RAW_WORD).ok_or(MemError::AllocationTooLarge)?)
        .ok_or(MemError::AllocationTooLarge)
}

pub const STRING_REF_OFF: u32 = HEADER_LEN; // 8
pub const STRING_SIZE: u32 = REF_SLOT;

pub const STR_CONTENT_LEN_OFF: u32 = HEADER_LEN; // 8
pub const STR_CONTENT_DATA_OFF: u32 = HEADER_LEN + 4; // 12

pub fn str_content_size(units: u32) -> Result<u32, MemError> {
    units.checked_mul(UTF16_UNIT)
        .and_then(|s| s.checked_add(REF_SLOT))
        .ok_or(MemError::AllocationTooLarge)
}

pub fn str_unit_off(i: u32) -> Result<u32, MemError> {
    STR_CONTENT_DATA_OFF
        .checked_add(i.checked_mul(UTF16_UNIT).ok_or(MemError::AllocationTooLarge)?)
        .ok_or(MemError::AllocationTooLarge)
}

pub const CLASS_OBJ_SIZE: u32 = 0;

fn check_array_len(len: i32) -> Result<u32, MemError> {
    if len < 0 {
        return Err(MemError::NegativeArraySize { size: len });
    }
    if i64::from(len) > i64::from(crate::objects::MAX_ARRAY_LEN) {
        return Err(MemError::OutOfMemory {
            what: "array allocation",
        });
    }
    Ok(len as u32)
}

fn check_string_len(units: &[u16]) -> Result<(), MemError> {
    if units.len() as i64 > i64::from(crate::objects::MAX_STRING_LEN) {
        return Err(MemError::OutOfMemory {
            what: "string allocation",
        });
    }
    Ok(())
}

/// Limit the total number of elements a `multianewarray` may ask for. Fails for a negative
/// dimension.
pub fn mna_total_guard(counts: &[i32]) -> Result<(), MemError> {
    let mut total: i64 = 1;
    for &c in counts {
        if c < 0 {
            return Err(MemError::NegativeArraySize { size: c });
        }
        total = total
            .checked_mul(i64::from(c))
            .ok_or(MemError::OutOfMemory {
                what: "multianewarray allocation",
            })?;
    }
    if total > i64::from(crate::objects::MAX_ARRAY_LEN) {
        return Err(MemError::OutOfMemory {
            what: "multianewarray allocation",
        });
    }
    Ok(())
}

/// Allocate an instance whose fields have these descriptors, superclass first.
pub fn alloc_instance(
    mem: &mut MemoryCore,
    class_id: u32,
    descs: &[&str],
) -> Result<JRef, MemError> {
    if descs.len() > crate::objects::MAX_INSTANCE_FIELDS {
        return Err(MemError::OutOfMemory {
            what: "instance allocation",
        });
    }
    let enc = encode_instance_layout(descs)?;
    mem.alloc(enc.size, class_id, &enc.oop_map)
}

/// Allocate a reference array of nulls. `elem_class_id` is 0 when the element type is unknown.
pub fn alloc_ref_array(
    mem: &mut MemoryCore,
    class_id: u32,
    elem_class_id: u32,
    len: i32,
) -> Result<JRef, MemError> {
    let len = check_array_len(len)?;
    let size = ref_array_size(len)?;
    let r = mem.alloc_mapped(size, class_id, RefMap::REF_ARRAY)?;
    let addr = mem.resolve(r)?;
    {
        let mut h = mem.heap.lock();
        h.write_u32(addr, REF_ARRAY_LEN_OFF, len)?;
        h.write_u32(addr, REF_ARRAY_ELEM_CLASS_OFF, elem_class_id)?;
    }
    Ok(r)
}

/// Allocate a zeroed primitive array. The class id alone says what the elements are.
pub fn alloc_prim_array(
    mem: &mut MemoryCore,
    class_id: u32,
    len: i32,
) -> Result<JRef, MemError> {
    let len = check_array_len(len)?;
    let size = prim_array_size(len)?;
    let r = mem.alloc(size, class_id, &[])?;
    let addr = mem.resolve(r)?;
    {
        let mut h = mem.heap.lock();
        h.write_u32(addr, PRIM_ARRAY_LEN_OFF, len)?;
    }
    Ok(r)
}

/// Allocate a string with its content. On failure neither the string nor its handle is left behind.
pub fn alloc_string(
    mem: &mut MemoryCore,
    class_id: u32,
    units: &[u16],
) -> Result<JRef, MemError> {
    check_string_len(units)?;
    let str_ref = mem.alloc(STRING_SIZE, class_id, &[STRING_REF_OFF])?;
    let addr = mem.resolve(str_ref)?;
    match alloc_str_content(mem, units) {
        Ok(content) => {
            let mut h = mem.heap.lock();
            match h.write_ref(addr, STRING_REF_OFF, content) {
                Ok(()) => Ok(str_ref),
                Err(e) => {
                    drop(h);
                    let _ = mem.delete(str_ref);
                    mem.heap.lock().dealloc(addr);
                    Err(e)
                }
            }
        }
        Err(e) => {
            let _ = mem.delete(str_ref);
            mem.heap.lock().dealloc(addr);
            Err(e)
        }
    }
}

/// Give a string new content. The old content goes with the next collection.
pub fn set_string_units(
    mem: &mut MemoryCore,
    s: JRef,
    units: &[u16],
) -> Result<(), MemError> {
    check_string_len(units)?;
    let addr = mem.resolve(s)?;
    let content = alloc_str_content(mem, units)?;
    let mut h = mem.heap.lock();
    h.write_ref(addr, STRING_REF_OFF, content)
}

pub fn alloc_class_obj(mem: &mut MemoryCore, class_id: u32) -> Result<JRef, MemError> {
    mem.alloc(CLASS_OBJ_SIZE, class_id, &[])
}

/// The address of a string's content object; 0 before it has any.
pub fn string_content_addr(mem: &MemoryCore, s: JRef) -> Result<u32, MemError> {
    let addr = mem.resolve(s)?;
    let h = mem.heap.lock();
    h.read_ref(addr, STRING_REF_OFF)
}

pub fn string_len(mem: &MemoryCore, s: JRef) -> Result<u32, MemError> {
    let h = mem.heap.lock();
    match h.read_ref(mem.resolve(s)?, STRING_REF_OFF)? {
        0 => Ok(0),
        content => h.read_u32(content, STR_CONTENT_LEN_OFF),
    }
}

pub fn string_units(mem: &MemoryCore, s: JRef) -> Result<Vec<u16>, MemError> {
    let h = mem.heap.lock();
    match h.read_ref(mem.resolve(s)?, STRING_REF_OFF)? {
        0 => Ok(Vec::new()),
        content => {
            let len = h.read_u32(content, STR_CONTENT_LEN_OFF)?;
            h.read_u16_slice(content, STR_CONTENT_DATA_OFF, len)
        }
    }
}

/// Content objects get no handle: only their string refers to them.
fn alloc_str_content(mem: &mut MemoryCore, units: &[u16]) -> Result<u32, MemError> {
    let len = u32::try_from(units.len()).map_err(|_| MemError::AllocationTooLarge)?;
    let size = str_content_size(len)?;
    let mut h = mem.heap.lock();
    let addr = h.alloc(size, CONTENT_CLASS_ID, &[])?;
    h.write_u32(addr, STR_CONTENT_LEN_OFF, len)?;
    h.write_u16_slice(addr, STR_CONTENT_DATA_OFF, units)?;
    Ok(addr)
}

/// One dimension of a `multianewarray`.
#[derive(Debug, Clone, Copy)]
pub struct MnaLevel {
    pub len: i32,
    /// Class id of the array type at this level.
    pub class_id: u32,
    pub elem: MnaElem,
}

#[derive(Debug, Clone, Copy)]
pub enum MnaElem {
    Prim(PrimElem),
    /// Class id of the element type.
    Ref(u32),
}

/// Allocate nested arrays, outermost level first in `levels`. Fails with [`MemError::Internal`]
/// when there is no level, or when any but the last has primitive elements.
pub fn alloc_mna(mem: &mut MemoryCore, levels: &[MnaLevel]) -> Result<JRef, MemError> {
    if levels.is_empty() {
        return Err(MemError::Internal);
    }
    let counts: Vec<i32> = levels.iter().map(|l| l.len).collect();
    mna_total_guard(&counts)?;
    mna_alloc(mem, levels, 0)
}

fn mna_alloc(mem: &mut MemoryCore, levels: &[MnaLevel], level: usize) -> Result<JRef, MemError> {
    let lv = levels[level];
    if level + 1 == levels.len() {
        return match lv.elem {
            MnaElem::Prim(_) => alloc_prim_array(mem, lv.class_id, lv.len),
            MnaElem::Ref(e) => alloc_ref_array(mem, lv.class_id, e, lv.len),
        };
    }
    let MnaElem::Ref(elem_class_id) = lv.elem else {
        return Err(MemError::Internal);
    };
    let n = check_array_len(lv.len)?;
    let size = ref_array_size(n)?;
    let r = mem.alloc_mapped(size, lv.class_id, RefMap::REF_ARRAY)?;
    let addr = mem.resolve(r)?;
    {
        let mut h = mem.heap.lock();
        h.write_u32(addr, REF_ARRAY_LEN_OFF, n)?;
        h.write_u32(addr, REF_ARRAY_ELEM_CLASS_OFF, elem_class_id)?;
    }
    // No heap guard may be live here, as allocating the children takes one.
    let mut children: Vec<(JRef, u32)> = Vec::with_capacity(n as usize);
    let mut failure = None;
    for _ in 0..n {
        match mna_alloc(mem, levels, level + 1) {
            Ok(inner) => match mem.resolve(inner) {
                Ok(child) => children.push((inner, child)),
                Err(e) => {
                    failure = Some(e);
                    break;
                }
            },
            Err(e) => {
                failure = Some(e);
                break;
            }
        }
    }
    if let Some(e) = failure {
        mna_rollback(mem, r, addr, &children);
        return Err(e);
    }
    let mut h = mem.heap.lock();
    for (i, (_, child)) in children.iter().copied().enumerate() {
        if let Err(e) = h.write_ref(addr, ref_array_slot_off(i as u32)?, child) {
            drop(h);
            mna_rollback(mem, r, addr, &children);
            return Err(e);
        }
    }
    Ok(r)
}

/// Undo a half-built array: delete the handles and free the outer object. The children go with the
/// next collection.
fn mna_rollback(mem: &mut MemoryCore, outer: JRef, outer_addr: u32, children: &[(JRef, u32)]) {
    for (r, _) in children {
        let _ = mem.delete(*r);
    }
    let _ = mem.delete(outer);
    let _ = mem.heap.lock().dealloc(outer_addr);
}
