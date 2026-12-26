//! Object layouts, virtual and interface dispatch, runtime type checks and access to heap objects.
//!
//! Hostile classfiles can make a hierarchy loop, so every walk keeps the set of classes it has
//! seen.

use std::collections::HashMap;
use std::sync::Arc;

use bdj_classfile::AccessFlags;

use crate::error::JavaFault;
use crate::interp::Machine;
use crate::mem::{objmodel, JRef, MemError, MemoryCore};
use crate::resolve::{ClassEntry, MethodData, ScopeId};
use crate::values::Value;

pub const STR_CLASS_NAME: &str = "java/lang/String";

pub const CLASS_CLASS_NAME: &str = "java/lang/Class";

/// Kind bits of a class name, computed when the name is registered so that type checks need not
/// fetch the name.
pub(crate) const KIND_ARRAY: u8 = 1;
pub(crate) const KIND_PRIM_ARRAY: u8 = 2; // '[' and a primitive letter
pub(crate) const KIND_STR: u8 = 4;
pub(crate) const KIND_CLASS: u8 = 8;

pub fn kind_bits(name: &str) -> u8 {
    let b = name.as_bytes();
    let mut k = 0u8;
    if b.first() == Some(&b'[') {
        k |= KIND_ARRAY;
        if b.get(1).is_some_and(|&c| PrimType::from_letter(c).is_some()) {
            k |= KIND_PRIM_ARRAY;
        }
    }
    if name == STR_CLASS_NAME {
        k |= KIND_STR;
    }
    if name == CLASS_CLASS_NAME {
        k |= KIND_CLASS;
    }
    k
}

/// Largest array the heap will allocate, so that a hostile length cannot exhaust the host's memory.
pub const MAX_ARRAY_LEN: i32 = 1 << 22;

/// Most fields an instance may have, inherited ones included.
pub const MAX_INSTANCE_FIELDS: usize = 1 << 16;

/// Longest string the heap will allocate, in code units.
pub const MAX_STRING_LEN: i32 = 1 << 22;

pub fn utf16_units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Unpaired surrogates become U+FFFD.
pub fn str_from_utf16(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimType {
    Boolean,
    Char,
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
}

impl PrimType {
    pub fn from_classfile(ty: &bdj_classfile::Type) -> Option<PrimType> {
        use bdj_classfile::Type;
        match ty {
            Type::Boolean => Some(PrimType::Boolean),
            Type::Char => Some(PrimType::Char),
            Type::Byte => Some(PrimType::Byte),
            Type::Short => Some(PrimType::Short),
            Type::Int => Some(PrimType::Int),
            Type::Long => Some(PrimType::Long),
            Type::Float => Some(PrimType::Float),
            Type::Double => Some(PrimType::Double),
            _ => None,
        }
    }

    pub fn letter(self) -> &'static str {
        match self {
            PrimType::Boolean => "Z",
            PrimType::Char => "C",
            PrimType::Float => "F",
            PrimType::Double => "D",
            PrimType::Byte => "B",
            PrimType::Short => "S",
            PrimType::Int => "I",
            PrimType::Long => "J",
        }
    }

    /// The `newarray` type code (JVMS 6.5).
    pub fn atype(self) -> u8 {
        match self {
            PrimType::Boolean => 4,
            PrimType::Char => 5,
            PrimType::Float => 6,
            PrimType::Double => 7,
            PrimType::Byte => 8,
            PrimType::Short => 9,
            PrimType::Int => 10,
            PrimType::Long => 11,
        }
    }

    pub fn from_atype(atype: u8) -> Option<PrimType> {
        Some(match atype {
            4 => PrimType::Boolean,
            5 => PrimType::Char,
            6 => PrimType::Float,
            7 => PrimType::Double,
            8 => PrimType::Byte,
            9 => PrimType::Short,
            10 => PrimType::Int,
            11 => PrimType::Long,
            _ => return None,
        })
    }

    pub fn from_letter(c: u8) -> Option<PrimType> {
        Some(match c {
            b'Z' => PrimType::Boolean,
            b'C' => PrimType::Char,
            b'B' => PrimType::Byte,
            b'S' => PrimType::Short,
            b'I' => PrimType::Int,
            b'J' => PrimType::Long,
            b'F' => PrimType::Float,
            b'D' => PrimType::Double,
            _ => return None,
        })
    }

    pub fn stack_slots(self) -> u8 {
        match self {
            PrimType::Long | PrimType::Double => 2,
            _ => 1,
        }
    }

    /// Encode a stack value as an array element word. `boolean` becomes 0 or 1 and floats keep
    /// their bits. Narrow integers are stored whole and narrowed by [`Self::load_raw`].
    pub fn store_raw(&self, v: &Value) -> Result<i64, JavaFault> {
        match (self, v) {
            (PrimType::Boolean, Value::Int(i)) => Ok(i64::from(*i != 0)),
            (PrimType::Char, Value::Int(i)) => Ok(i64::from(*i as u16)),
            (PrimType::Byte, Value::Int(i)) => Ok(i64::from(*i as i8)),
            (PrimType::Short, Value::Int(i)) => Ok(i64::from(*i as i16)),
            (PrimType::Int, Value::Int(i)) => Ok(i64::from(*i)),
            (PrimType::Long, Value::Long(l)) => Ok(*l),
            (PrimType::Float, Value::Float(fl)) => Ok(i64::from(fl.to_bits() as i32)),
            (PrimType::Double, Value::Double(d)) => Ok(d.to_bits() as i64),
            _ => Err(JavaFault::Unsupported {
                what: "array store type mismatch (only reachable via corrupt bytecode)",
            }),
        }
    }

    pub fn load_raw(&self, raw: i64) -> Value {
        match self {
            PrimType::Boolean => Value::Int(i32::from(raw != 0)),
            PrimType::Char => Value::Int(i32::from(raw as u16)),
            PrimType::Byte => Value::Int(i32::from(raw as i8)),
            PrimType::Short => Value::Int(i32::from(raw as i16)),
            PrimType::Int => Value::Int(raw as i32),
            PrimType::Long => Value::Long(raw),
            PrimType::Float => Value::Float(f32::from_bits(raw as u32)),
            PrimType::Double => Value::Double(f64::from_bits(raw as u64)),
        }
    }
}

/// One instance field in a class layout.
#[derive(Debug, Clone)]
pub struct FieldSlot {
    pub name: String,
    pub descriptor: String,
    /// The declaring class. A subclass may hide a field with one of the same name and type, and an
    /// instance has both (JVMS 6.5 getfield).
    pub owner: String,
    /// Index into [`InstanceLayout::fields`] and [`InstanceLayout::offsets`].
    pub slot: usize,
}

/// The instance fields of a class, inherited ones first, then its own in declaration order.
#[derive(Debug)]
pub struct InstanceLayout {
    pub fields: Vec<FieldSlot>,
    /// Size of an instance in bytes, header included.
    pub size: u32,
    /// The byte offset of each field in the object, header included. Ascending.
    pub offsets: Vec<u32>,
    /// The byte offsets of the reference fields, header included. Ascending.
    pub oop_map: Vec<u32>,
}

impl InstanceLayout {
    /// The slot of the field that `owner` itself declares. `None` if `owner` is not an ancestor of
    /// this class or lacks the field.
    pub fn slot_of(&self, name: &str, descriptor: &str, owner: &str) -> Option<usize> {
        self.fields
            .iter()
            .find(|f| f.name == name && f.descriptor == descriptor && f.owner == owner)
            .map(|f| f.slot)
    }
}

/// The methods a class dispatches to by name and descriptor, each with its declaring class. That is
/// `None` for the class itself, whose own table must not keep it alive.
pub type VTable = HashMap<(String, String), (Option<Arc<ClassEntry>>, Arc<MethodData>)>;

type DispatchHit = (Arc<ClassEntry>, Arc<MethodData>);

/// Split a type into its number of array dimensions and its element type.
fn strip_array(t: &str) -> (usize, &str) {
    let n = t.bytes().take_while(|&b| b == b'[').count();
    (n, &t[n..])
}

/// What building a layout needs. The machine and the native context both provide it.
pub(crate) trait LayoutSource {
    /// A superclass is loaded in the scope of the class that names it.
    fn layout_load_class(&mut self, scope: ScopeId, name: &str) -> Result<Arc<ClassEntry>, JavaFault>;
    fn layout_of(&mut self, entry: &Arc<ClassEntry>) -> Result<Arc<InstanceLayout>, JavaFault>;
}

impl LayoutSource for Machine {
    fn layout_load_class(&mut self, scope: ScopeId, name: &str) -> Result<Arc<ClassEntry>, JavaFault> {
        match self.load_class_in(scope, name) {
            Ok(e) => Ok(e),
            Err(crate::VmError::Java(f)) => Err(f),
            Err(_) => Err(JavaFault::ClassFormatError {
                reason: format!("{name}: class load failed"),
            }),
        }
    }

    fn layout_of(&mut self, entry: &Arc<ClassEntry>) -> Result<Arc<InstanceLayout>, JavaFault> {
        self.instance_layout_java(entry)
    }
}

impl Machine {
    /// The instance layout of `entry`, built on first use. Loads the superclasses. Threads may
    /// build the same layout at the same time, with equal results.
    pub fn instance_layout(
        &mut self,
        entry: &Arc<ClassEntry>,
    ) -> Result<Arc<InstanceLayout>, crate::VmError> {
        if let Some(l) = entry.layout.lock().unwrap().as_ref() {
            return Ok(Arc::clone(l));
        }
        // This thread is already building the layout of `entry`: the superclass chain loops.
        let ptr = Arc::as_ptr(entry) as usize;
        if self.building.contains(&ptr) {
            return Ok(Arc::new(InstanceLayout {
                fields: Vec::new(),
                size: 0,
                offsets: Vec::new(),
                oop_map: Vec::new(),
            }));
        }
        // The build recurses along the superclass chain, which must not overflow the native stack.
        if self.class_depth >= crate::interp::CLASS_DEPTH_CAP {
            return Err(JavaFault::StackOverflowError.into());
        }
        self.building.push(ptr);
        self.class_depth += 1;
        let result = build_instance_layout(self, entry);
        self.class_depth -= 1;
        self.building.pop();
        result.map_err(crate::VmError::from)
    }

    fn instance_layout_java(
        &mut self,
        entry: &Arc<ClassEntry>,
    ) -> Result<Arc<InstanceLayout>, JavaFault> {
        self.instance_layout(entry).map_err(JavaFault::from)
    }

    /// The vtable of `entry`, built on first use. It holds the methods of the whole superclass
    /// chain, the most derived ones first. Static and private methods take no part in dispatch
    /// (JVMS 5.4.6).
    pub(crate) fn vtable(&mut self, entry: &Arc<ClassEntry>) -> Result<Arc<VTable>, crate::VmError> {
        if let Some(v) = entry.vtable.lock().unwrap().as_ref() {
            return Ok(Arc::clone(v));
        }
        let mut table = VTable::new();
        let mut cur = Arc::clone(entry);
        let mut visited: Vec<*const ClassEntry> = vec![Arc::as_ptr(&cur)];
        loop {
            for m in &cur.methods {
                if m.access_flags
                    & (bdj_classfile::AccessFlags::STATIC
                        | bdj_classfile::AccessFlags::PRIVATE)
                    != 0
                {
                    continue;
                }
                table
                    .entry((m.name.clone(), m.descriptor.clone()))
                    .or_insert_with(|| ((!Arc::ptr_eq(&cur, entry)).then(|| Arc::clone(&cur)), Arc::clone(m)));
            }
            let Some(sup_name) = cur.super_name.as_deref() else {
                break;
            };
            if cur.is_interface {
                break;
            }
            let sup = self.load_class_in(cur.scope, sup_name)?;
            let ptr = Arc::as_ptr(&sup);
            if visited.contains(&ptr) {
                break;
            }
            visited.push(ptr);
            cur = sup;
        }
        let table = Arc::new(table);
        *entry.vtable.lock().unwrap() = Some(Arc::clone(&table));
        Ok(table)
    }

    /// The method a virtual call runs on an instance of `receiver` (JVMS 6.5 invokevirtual). `None`
    /// if the superclass chain has none.
    pub(crate) fn dispatch_virtual(
        &mut self,
        receiver: &Arc<ClassEntry>,
        name: &str,
        descriptor: &str,
    ) -> Result<Option<DispatchHit>, crate::VmError> {
        let table = self.vtable(receiver)?;
        Ok(table
            .get(&(name.to_string(), descriptor.to_string()))
            .map(|(owner, m)| (Arc::clone(owner.as_ref().unwrap_or(receiver)), Arc::clone(m))))
    }

    /// The method an interface call runs on an instance of `receiver` (JVMS 6.5 invokeinterface), with
    /// its declaring class: the superclass chain's, else the default method. `None` if there is no
    /// implementation.
    pub(crate) fn dispatch_interface(
        &mut self,
        receiver: &Arc<ClassEntry>,
        name: &str,
        descriptor: &str,
    ) -> Result<Option<DispatchHit>, crate::VmError> {
        if let Some(hit) = self.dispatch_virtual(receiver, name, descriptor)? {
            return Ok(Some(hit));
        }
        let mut found = self.most_specific_methods(receiver, name, descriptor);
        found.retain(|(_, m)| !m.is(AccessFlags::ABSTRACT));
        if found.len() > 1 {
            let all: Vec<String> = found.iter().map(|(i, _)| format!("{}.{name}", i.name)).collect();
            let what = format!("Conflicting default methods: {}", all.join(" "));
            return Err(JavaFault::IncompatibleClassChangeError { what }.into());
        }
        Ok(found.pop())
    }

    /// Whether `v` may be used as a `target` (`instanceof`, `checkcast`, `aastore`). Loads
    /// `target`, and fails if that is missing.
    pub fn assignable(
        &mut self,
        v: &Value,
        target: &str,
        // The scope `target` is resolved in: that of the code asking.
        tscope: ScopeId,
    ) -> Result<bool, crate::VmError> {
        match v {
            Value::Ref(r) if r.is_null() => Ok(true),
            Value::Ref(r) => {
                let rt = self.runtime_type_name(*r)?;
                let rscope = self.runtime_scope(*r);
                self.type_assignable(rscope, &rt, tscope, target, 0)
            }
            // A non-reference operand is a verification error in a JVM. Here it is a
            // ClassCastException for `instanceof` as well.
            other => Err(JavaFault::ClassCastException {
                from: Some(other.kind_name().to_string()),
                to: target.to_string(),
            }
            .into()),
        }
    }

    /// Whether the reference array `array` may hold `v`. Its element class is the one it was
    /// created with, whichever scope the storing code is in.
    pub fn array_accepts(&mut self, array: JRef, v: &Value) -> Result<bool, crate::VmError> {
        let id = self.read_u32_at(array, objmodel::REF_ARRAY_ELEM_CLASS_OFF)?;
        let element = self.ref_arr_elem_name(array)?;
        if matches!(v, Value::Ref(_)) && element == "java/lang/Object" {
            return Ok(true);
        }
        let scope = self.class_scope(id).unwrap_or(ScopeId::ROOT);
        self.assignable(v, &element, scope)
    }

    /// Whether type `rt`, resolved in `rscope`, is assignable to type `t`, resolved in `tscope`.
    /// Both are class names or descriptors. `depth` counts array dimensions taken off, capped to
    /// protect the native stack.
    fn type_assignable(
        &mut self,
        rscope: ScopeId,
        rt: &str,
        tscope: ScopeId,
        t: &str,
        depth: usize,
    ) -> Result<bool, crate::VmError> {
        if depth >= crate::interp::ARRAY_DEPTH_CAP {
            return Err(JavaFault::StackOverflowError.into());
        }
        let (rn, rbase) = strip_array(rt);
        let (tn, tbase) = strip_array(t);
        if rn == 0 && tn == 0 {
            // String and Class exist once.
            if rbase == tbase && (rscope == tscope || matches!(rbase, STR_CLASS_NAME | CLASS_CLASS_NAME)) {
                return Ok(true);
            }
            // String is final, so besides itself only Object and its interfaces match. Without a
            // String class to load, no interface does.
            if rbase == STR_CLASS_NAME {
                let tentry = self.load_class_in(tscope, tbase)?;
                if tentry.is_interface {
                    if let Ok(sentry) = self.load_class_in(rscope, STR_CLASS_NAME) {
                        return Ok(self.is_subtype(&sentry, &tentry));
                    }
                }
                match tbase {
                    "java/lang/Object" => Ok(true),
                    _ => Ok(false),
                }
            // Class is final too. Its interfaces are not considered.
            } else if rbase == CLASS_CLASS_NAME {
                match tbase {
                    "java/lang/Object" => self.load_class_in(tscope, tbase).map(|_| true),
                    _ => {
                        self.load_class_in(tscope, tbase)?;
                        Ok(false)
                    }
                }
            } else {
                let rentry = self.load_class_in(rscope, rbase)?;
                let tentry = self.load_class_in(tscope, tbase)?;
                Ok(self.is_subtype(&rentry, &tentry))
            }
        } else if rn > 0 && tn > 0 {
            // Compare the component types. The dimensions may differ: `int[][]` is an `Object[]`,
            // but `int[]` is not.
            let rcomp = &rt[1..];
            let tcomp = &t[1..];
            let rprim = !rcomp.starts_with('L') && !rcomp.starts_with('[');
            let tprim = !tcomp.starts_with('L') && !tcomp.starts_with('[');
            if rprim || tprim {
                Ok(rprim && tprim && rcomp == tcomp)
            } else {
                let r = match rcomp.strip_prefix('L').and_then(|c| c.strip_suffix(';')) {
                    Some(b) => b,
                    None => rcomp,
                };
                let tt = match tcomp.strip_prefix('L').and_then(|c| c.strip_suffix(';')) {
                    Some(b) => b,
                    None => tcomp,
                };
                self.type_assignable(rscope, r, tscope, tt, depth + 1)
            }
        } else if rn == 0 {
            Ok(false)
        } else {
            match tbase {
                "java/lang/Object" | "java/lang/Cloneable" | "java/io/Serializable" => {
                    self.load_class_in(tscope, tbase).map(|_| true)
                }
                _ => {
                    self.load_class_in(tscope, tbase)?;
                    Ok(false)
                }
            }
        }
    }

    /// Whether a catch clause for `target` in code of `scope` catches an exception of the type
    /// `thrown` of `tscope`. False if `thrown` cannot be loaded, so that the exception goes on. A
    /// missing `target` is an error.
    pub(crate) fn catch_matches(
        &mut self,
        tscope: ScopeId,
        thrown: &str,
        scope: ScopeId,
        target: &str,
    ) -> Result<bool, crate::VmError> {
        // An array type is resolved by its component in `type_assignable`.
        if !thrown.starts_with('[') && self.load_class_in(tscope, thrown).is_err() {
            return Ok(false);
        }
        self.type_assignable(tscope, thrown, scope, target, 0)
    }

    /// Whether `c` is `target`, extends it or implements it, directly or not. Classes of the same name
    /// from different scopes differ. Supertypes that cannot be loaded are skipped.
    pub fn is_subtype(&mut self, c: &Arc<ClassEntry>, target: &Arc<ClassEntry>) -> bool {
        let is_target = |e: &Arc<ClassEntry>| e.scope == target.scope && e.name == target.name;
        if is_target(c) {
            return true;
        }
        let mut found = vec![Arc::clone(c)];
        let mut i = 0;
        while let Some(cur) = found.get(i).cloned() {
            i += 1;
            let interfaces = cur.interface_names.iter().filter(|_| target.is_interface);
            for name in cur.super_name.iter().chain(interfaces) {
                let Ok(sup) = self.load_class_in(cur.scope, name) else { continue };
                if is_target(&sup) {
                    return true;
                }
                if !found.iter().any(|f| Arc::ptr_eq(f, &sup)) {
                    found.push(sup);
                }
            }
        }
        false
    }
}

/// Build the layout of `entry` from that of its superclass.
pub(crate) fn build_instance_layout(
    src: &mut impl LayoutSource,
    entry: &Arc<ClassEntry>,
) -> Result<Arc<InstanceLayout>, JavaFault> {
    // The cache is written once, with the complete layout, because other threads may read it at any
    // time. After an error it stays empty.
    let super_fields = match super_layout_name(entry) {
        Some(sup) => {
            let sup = src.layout_load_class(entry.scope, sup)?;
            src.layout_of(&sup)?.fields.clone()
        }
        None => Vec::new(),
    };
    let mut fields = super_fields;
    for field in entry.cf.fields() {
        if field.access_flags() & bdj_classfile::AccessFlags::STATIC != 0 {
            continue;
        }
        let name = match entry.cf.constant_pool().utf8(field.name_index()) {
            Some(n) => n.to_string(),
            None => {
                return Err(JavaFault::ClassFormatError {
                    reason: format!("{}: field name is not Utf8", entry.name),
                });
            }
        };
        let mut descriptor = String::new();
        field.field_type().to_descriptor(&mut descriptor);
        fields.push(FieldSlot {
            name,
            descriptor,
            owner: entry.name.clone(),
            slot: fields.len(),
        });
    }
    if fields.len() > MAX_INSTANCE_FIELDS {
        return Err(JavaFault::OutOfMemory {
            what: "instance layout",
        });
    }
    let descs: Vec<&str> = fields.iter().map(|f| f.descriptor.as_str()).collect();
    let enc = crate::mem::objmodel::encode_instance_layout(&descs).map_err(|e| {
        JavaFault::ClassFormatError {
            reason: format!("{}: instance layout: {e}", entry.name),
        }
    })?;
    let layout = Arc::new(InstanceLayout {
        fields,
        size: enc.size,
        offsets: enc.offsets,
        oop_map: enc.oop_map,
    });
    *entry.layout.lock().unwrap() = Some(Arc::clone(&layout));
    Ok(layout)
}

fn super_layout_name(entry: &ClassEntry) -> Option<&str> {
    if entry.is_interface {
        None
    } else {
        entry.super_name.as_deref()
    }
}

/// The Java fault for a heap error. Bad references and addresses are errors of the VM itself and
/// become an IncompatibleClassChangeError.
pub fn heap_fault(e: MemError) -> JavaFault {
    match e {
        MemError::NegativeArraySize { size } => JavaFault::NegativeArraySize { size },
        MemError::OutOfMemory { what } => JavaFault::OutOfMemory { what },
        MemError::HandleExhausted => {
            JavaFault::OutOfMemory { what: "handle table exhaustion" }
        }
        MemError::AllocationTooLarge => {
            JavaFault::OutOfMemory { what: "allocation too large" }
        }
        other => JavaFault::IncompatibleClassChangeError {
            what: format!("internal heap fault: {other}"),
        },
    }
}

impl Machine {
    pub fn memory(&self) -> &MemoryCore {
        &self.mem
    }

    pub fn memory_mut(&mut self) -> &mut MemoryCore {
        &mut self.mem
    }

    /// Fails for a null or stale reference.
    pub fn obj_addr(&self, r: JRef) -> Result<u32, JavaFault> {
        self.mem.handles().resolve(r).map_err(heap_fault)
    }

    fn read_u32_at(&self, r: JRef, off: u32) -> Result<u32, JavaFault> {
        self.mem.read_word(r, off).map_err(heap_fault)
    }

    fn write_u32_at(&mut self, r: JRef, off: u32, v: u32) -> Result<(), JavaFault> {
        self.mem.write_word(r, off, v).map_err(heap_fault)
    }

    fn read_u64_at(&self, r: JRef, off: u32) -> Result<i64, JavaFault> {
        self.mem.read_word64(r, off).map(|v| v as i64).map_err(heap_fault)
    }

    fn write_u64_at(&mut self, r: JRef, off: u32, v: i64) -> Result<(), JavaFault> {
        self.mem.write_word64(r, off, v as u64).map_err(heap_fault)
    }

    /// Zero is the internal object holding a string's content, which Java code never sees.
    pub fn obj_class_id(&self, r: JRef) -> Result<u32, JavaFault> {
        self.mem.class_id_of(r).map_err(heap_fault)
    }

    /// The class name of an instance, or the descriptor of an array.
    pub fn runtime_type_name(&self, r: JRef) -> Result<String, JavaFault> {
        let id = self.obj_class_id(r)?;
        self.class_name(id).ok_or_else(|| {
            JavaFault::IncompatibleClassChangeError {
                what: format!("object at {r} carries unassigned class id {id}"),
            }
        })
    }

    fn kind_or(&self, r: JRef) -> Option<u8> {
        self.obj_class_id(r).ok().and_then(|id| self.class_kind(id))
    }

    /// False if the object cannot be read, as in the other checks here.
    pub fn is_str_obj(&self, r: JRef) -> bool {
        self.kind_or(r).is_some_and(|k| k & KIND_STR != 0)
    }

    pub fn is_class_obj(&self, r: JRef) -> bool {
        self.kind_or(r).is_some_and(|k| k & KIND_CLASS != 0)
    }

    pub fn is_arr_obj(&self, r: JRef) -> bool {
        self.kind_or(r).is_some_and(|k| k & KIND_ARRAY != 0)
    }

    pub fn is_prim_arr_obj(&self, r: JRef) -> bool {
        self.kind_or(r).is_some_and(|k| k & KIND_PRIM_ARRAY != 0)
    }

    pub fn is_ref_arr_obj(&self, r: JRef) -> bool {
        self.is_arr_obj(r) && !self.is_prim_arr_obj(r)
    }

    pub fn is_instance_obj(&self, r: JRef) -> bool {
        self.kind_or(r)
            .is_some_and(|k| k & (KIND_STR | KIND_CLASS | KIND_ARRAY) == 0)
    }

    /// The name of the class a class object stands for. `None` if `r` is not a class object, or its
    /// scope has been unloaded.
    pub fn class_obj_name(&self, r: JRef) -> Option<String> {
        let s = self.shared.lock().unwrap();
        s.class_obj_names.get(&r).map(|(_, name)| name.clone())
    }

    /// The class a class object stands for: the scope defining it, and its name.
    pub fn class_obj_ref(&self, r: JRef) -> Option<(ScopeId, String)> {
        self.shared.lock().unwrap().class_obj_names.get(&r).cloned()
    }

    pub fn str_units_of(&self, r: JRef) -> Result<Vec<u16>, JavaFault> {
        objmodel::string_units(&self.mem, r).map_err(heap_fault)
    }

    pub fn str_len_of(&self, r: JRef) -> Result<i32, JavaFault> {
        Ok(objmodel::string_len(&self.mem, r).map_err(heap_fault)? as i32)
    }

    /// Replace a string's content. Only for constructors, as strings are immutable afterwards.
    pub fn set_str_units(&mut self, r: JRef, units: &[u16]) -> Result<(), JavaFault> {
        objmodel::set_string_units(&mut self.mem, r, units).map_err(heap_fault)
    }

    pub fn arr_len_of(&self, r: JRef) -> Result<u32, JavaFault> {
        self.mem.array_len_of(r).map_err(heap_fault)
    }

    /// The element class, or `java/lang/Object` if none was recorded.
    pub fn ref_arr_elem_name(&self, r: JRef) -> Result<String, JavaFault> {
        let id = self.read_u32_at(r, objmodel::REF_ARRAY_ELEM_CLASS_OFF)?;
        Ok(match self.class_name(id) {
            Some(n) => n,
            None => "java/lang/Object".to_string(),
        })
    }

    /// Null if `i` is out of range.
    pub fn ref_slot(&self, r: JRef, i: u32) -> Result<JRef, JavaFault> {
        let len = self.arr_len_of(r)?;
        if i >= len {
            return Ok(JRef::NULL);
        }
        let off = objmodel::ref_array_slot_off(i).map_err(heap_fault)?;
        let addr = self.read_u32_at(r, off)?;
        Ok(match addr {
            0 => JRef::NULL,
            a => self
                .mem
                .handle_for_addr(a)
                .ok_or_else(|| {
                    JavaFault::IncompatibleClassChangeError {
                        what: format!("ref slot at {r}+{off} holds unmapped address {a}"),
                    }
                })?,
        })
    }

    /// Does not check that the array may hold `v`.
    pub fn set_ref_slot(&mut self, r: JRef, i: u32, v: JRef) -> Result<(), JavaFault> {
        let len = self.arr_len_of(r)?;
        let idx = i as i32;
        if i >= len {
            return Err(JavaFault::ArrayIndexOutOfBounds {
                index: idx,
                length: len as i32,
            });
        }
        let addr = if v.is_null() {
            0
        } else {
            self.obj_addr(v)?
        };
        let off = objmodel::ref_array_slot_off(i).map_err(heap_fault)?;
        self.write_u32_at(r, off, addr)
    }

    /// Copy `n` slots between reference arrays, or within one, without taking the references
    /// themselves. The caller has checked that `to` may hold them.
    pub fn copy_ref_slots(&mut self, from: JRef, at: u32, to: JRef, to_at: u32, n: u32) -> Result<(), JavaFault> {
        for (array, start) in [(from, at), (to, to_at)] {
            let len = self.arr_len_of(array)?;
            if start.checked_add(n).is_none_or(|end| end > len) {
                return Err(JavaFault::ArrayIndexOutOfBounds { index: start.saturating_add(n) as i32, length: len as i32 });
            }
        }
        if n == 0 {
            return Ok(());
        }
        let (read_at, write_at) = (objmodel::ref_array_slot_off(at), objmodel::ref_array_slot_off(to_at));
        let mut heap = self.mem.heap_lock().lock();
        let (from, to) = (self.mem.resolve(from).map_err(heap_fault)?, self.mem.resolve(to).map_err(heap_fault)?);
        let slots = heap.read_bytes(from, read_at.map_err(heap_fault)?, n * 4).map_err(heap_fault)?;
        heap.write_bytes(to, write_at.map_err(heap_fault)?, &slots).map_err(heap_fault)
    }

    /// The encoded element `i`, see [`PrimType::load_raw`].
    pub fn prim_word(&self, r: JRef, i: i32) -> Result<i64, JavaFault> {
        let len = self.arr_len_of(r)?;
        let idx = usize::try_from(i).unwrap_or(usize::MAX);
        if idx >= len as usize {
            return Err(JavaFault::ArrayIndexOutOfBounds {
                index: i,
                length: len as i32,
            });
        }
        let off = objmodel::prim_elem_off(idx as u32).map_err(heap_fault)?;
        self.read_u64_at(r, off)
    }

    pub fn set_prim_word(&mut self, r: JRef, i: i32, raw: i64) -> Result<(), JavaFault> {
        let len = self.arr_len_of(r)?;
        let idx = usize::try_from(i).unwrap_or(usize::MAX);
        if idx >= len as usize {
            return Err(JavaFault::ArrayIndexOutOfBounds {
                index: i,
                length: len as i32,
            });
        }
        let off = objmodel::prim_elem_off(idx as u32).map_err(heap_fault)?;
        self.write_u64_at(r, off, raw)
    }

    /// The encoded elements from `start` on. Reads them all under one heap lock, which is much
    /// faster than one by one.
    pub fn prim_words(&self, r: JRef, start: i32, len: i32) -> Result<Vec<i64>, JavaFault> {
        let length = self.arr_len_of(r)? as i64;
        let s = i64::from(start);
        let l = i64::from(len);
        let end_ok = l >= 0 && s >= 0 && s.checked_add(l).is_some_and(|e| e <= length);
        if !end_ok {
            return Err(JavaFault::ArrayIndexOutOfBounds {
                index: if s < 0 { start } else { s as i32 },
                length: length as i32,
            });
        }
        let base = objmodel::prim_elem_off(start as u32).map_err(heap_fault)?;
        let addr = self.obj_addr(r)?;
        // The length word is heap data and may be hostile, so the byte count can overflow even
        // within bounds.
        let byte_len = u32::try_from(l)
            .ok()
            .and_then(|n| n.checked_mul(objmodel::RAW_WORD))
            .ok_or(JavaFault::ArrayIndexOutOfBounds {
                index: start,
                length: length as i32,
            })?;
        let bytes = self
            .mem
            .heap_lock()
            .lock()
            .read_bytes(addr, base, byte_len)
            .map_err(heap_fault)?;
        let width = objmodel::RAW_WORD as usize;
        let count = l as usize;
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let mut word = [0u8; 8];
            word.copy_from_slice(&bytes[i * width..(i + 1) * width]);
            out.push(i64::from_le_bytes(word));
        }
        Ok(out)
    }

    /// Store encoded elements from `start` on, under one heap lock.
    pub fn set_prim_words(&mut self, r: JRef, start: i32, words: &[i64]) -> Result<(), JavaFault> {
        let length = i64::from(self.arr_len_of(r)?);
        let s = i64::from(start);
        let l = words.len() as i64;
        let end_ok = l >= 0 && s >= 0 && s.checked_add(l).is_some_and(|e| e <= length);
        if !end_ok {
            return Err(JavaFault::ArrayIndexOutOfBounds {
                index: if s < 0 { start } else { s as i32 },
                length: length as i32,
            });
        }
        let base = objmodel::prim_elem_off(start as u32).map_err(heap_fault)?;
        let addr = self.obj_addr(r)?;
        let byte_len = words
            .len()
            .checked_mul(objmodel::RAW_WORD as usize)
            .and_then(|n| u32::try_from(n).ok().map(|_| n))
            .ok_or(JavaFault::OutOfMemory {
                what: "primitive array bulk write",
            })?;
        let mut bytes = Vec::with_capacity(byte_len);
        for w in words {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        self.mem
            .heap_lock()
            .lock()
            .write_bytes(addr, base, &bytes)
            .map_err(heap_fault)
    }

    /// The field at byte offset `offset` with descriptor `desc`. Narrow integers come back as
    /// stored, without being narrowed.
    pub fn field_get(&self, r: JRef, offset: u32, desc: &str) -> Result<Value, JavaFault> {
        Ok(match desc.as_bytes().first() {
            Some(b'L' | b'[') => {
                let addr = self.read_u32_at(r, offset)?;
                Value::Ref(match addr {
                    0 => JRef::NULL,
                    a => self
                        .mem
                .handle_for_addr(a)
                        .ok_or_else(|| {
                            JavaFault::IncompatibleClassChangeError {
                                what: format!("field at {r}+{offset} holds unmapped address {a}"),
                            }
                        })?,
                })
            }
            Some(b'J') => Value::Long(self.read_u64_at(r, offset)?),
            Some(b'D') => Value::Double(f64::from_bits(self.read_u64_at(r, offset)? as u64)),
            Some(b'F') => Value::Float(f32::from_bits(self.read_u32_at(r, offset)?)),
            _ => Value::Int(self.read_u32_at(r, offset)? as i32),
        })
    }

    /// Write the field at byte offset `offset`. Fails if `v` does not match `desc`. Narrow integers
    /// are not narrowed.
    pub fn field_set(
        &mut self,
        r: JRef,
        offset: u32,
        desc: &str,
        v: Value,
    ) -> Result<(), JavaFault> {
        match (desc.as_bytes().first(), &v) {
            (Some(b'L' | b'['), Value::Ref(ref_r)) => {
                let addr = if ref_r.is_null() {
                    0
                } else {
                    self.obj_addr(*ref_r)?
                };
                self.write_u32_at(r, offset, addr)
            }
            (Some(b'J'), Value::Long(l)) => self.write_u64_at(r, offset, *l),
            (Some(b'D'), Value::Double(d)) => {
                self.write_u64_at(r, offset, d.to_bits() as i64)
            }
            (Some(b'F'), Value::Float(f)) => {
                self.write_u32_at(r, offset, f.to_bits())
            }
            (Some(b'Z' | b'B' | b'C' | b'S' | b'I'), Value::Int(i)) => {
                self.write_u32_at(r, offset, *i as u32)
            }
            _ => Err(JavaFault::IncompatibleClassChangeError {
                what: format!(
                    "field write: {} value does not match descriptor {desc}",
                    v.kind_name()
                ),
            }),
        }
    }
}


#[cfg(test)]
pub(crate) mod f2_race_tests {
    use std::collections::HashMap;
    use std::sync::mpsc;
    use std::sync::Barrier;
    use std::time::{Duration, Instant};

    use super::{Arc, ClassEntry, InstanceLayout, Machine, VTable};
    use crate::resolve::MapClassLoader;

    // Writes the classes these tests need. The assembler of the integration tests is out of reach
    // here.
    pub(crate) struct Asm {
        cp: Vec<Option<Vec<u8>>>,
        utf8s: HashMap<String, u16>,
    }

    impl Asm {
        fn add(&mut self, tag: u8, payload: &[u8]) -> u16 {
            let idx = (self.cp.len() + 1) as u16;
            let mut v = Vec::with_capacity(1 + payload.len());
            v.push(tag);
            v.extend_from_slice(payload);
            self.cp.push(Some(v));
            idx
        }

        fn utf8(&mut self, s: &str) -> u16 {
            if let Some(&i) = self.utf8s.get(s) {
                return i;
            }
            let mut p = Vec::with_capacity(2 + s.len());
            p.extend_from_slice(&(s.len() as u16).to_be_bytes());
            p.extend_from_slice(s.as_bytes());
            let i = self.add(1, &p);
            self.utf8s.insert(s.to_string(), i);
            i
        }

        fn class(&mut self, name: &str) -> u16 {
            let u = self.utf8(name);
            self.add(7, &u.to_be_bytes())
        }

        pub(crate) fn build(name: &str, sup: Option<&str>) -> Vec<u8> {
            let mut a = Asm {
                cp: Vec::new(),
                utf8s: HashMap::new(),
            };
            let this_idx = a.class(name);
            let sup_idx = sup.map(|s| a.class(s));
            let (fa, fb) = (a.utf8("fa"), a.utf8("fb"));
            let (fad, fbd) = (a.utf8("I"), a.utf8("Ljava/lang/String;"));
            let (mn, md, code_name) = (a.utf8("m"), a.utf8("()V"), a.utf8("Code"));
            let mut b = Vec::new();
            b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
            b.extend_from_slice(&0u16.to_be_bytes()); // minor
            b.extend_from_slice(&52u16.to_be_bytes()); // major
            b.extend_from_slice(&((a.cp.len() + 1) as u16).to_be_bytes());
            for e in a.cp.iter().flatten() {
                b.extend_from_slice(e);
            }
            b.extend_from_slice(&0x0021u16.to_be_bytes()); // ACC_PUBLIC|ACC_SUPER
            b.extend_from_slice(&this_idx.to_be_bytes());
            b.extend_from_slice(&sup_idx.unwrap_or(0).to_be_bytes());
            b.extend_from_slice(&0u16.to_be_bytes()); // interfaces_count
            b.extend_from_slice(&2u16.to_be_bytes()); // fields_count
            for (n, d) in [(fa, fad), (fb, fbd)] {
                b.extend_from_slice(&0x0001u16.to_be_bytes()); // ACC_PUBLIC
                b.extend_from_slice(&n.to_be_bytes());
                b.extend_from_slice(&d.to_be_bytes());
                b.extend_from_slice(&0u16.to_be_bytes()); // attributes_count
            }
            b.extend_from_slice(&1u16.to_be_bytes()); // methods_count
            b.extend_from_slice(&0x0001u16.to_be_bytes()); // ACC_PUBLIC
            b.extend_from_slice(&mn.to_be_bytes());
            b.extend_from_slice(&md.to_be_bytes());
            b.extend_from_slice(&1u16.to_be_bytes()); // attributes_count
            b.extend_from_slice(&code_name.to_be_bytes());
            let body_len = 2 + 2 + 4 + 1 + 2 + 2; // stack/locals/len/bytes/exc/attrs
            b.extend_from_slice(&(body_len as u32).to_be_bytes());
            b.extend_from_slice(&0u16.to_be_bytes()); // max_stack
            b.extend_from_slice(&0u16.to_be_bytes()); // max_locals
            b.extend_from_slice(&1u32.to_be_bytes()); // code_length
            b.push(0xb1); // return
            b.extend_from_slice(&0u16.to_be_bytes()); // exception_table_length
            b.extend_from_slice(&0u16.to_be_bytes()); // Code attributes_count
            b.extend_from_slice(&0u16.to_be_bytes()); // class attributes_count
            b
        }
    }

    /// A sleep would be too coarse for these delays.
    fn spin_for(d: Duration) {
        let start = Instant::now();
        while start.elapsed() < d {
            std::hint::spin_loop();
        }
    }

    type FieldSig = Vec<(String, String, String)>; // (name, descriptor, owner)

    fn field_sig(l: &InstanceLayout) -> FieldSig {
        l.fields
            .iter()
            .map(|f| (f.name.clone(), f.descriptor.clone(), f.owner.clone()))
            .collect()
    }

    /// Two machines sharing one class table, with the classes loaded.
    fn shared_pair(
        names: &[String],
        bytes: &[(String, Vec<u8>)],
    ) -> (Machine, Machine, Vec<Arc<ClassEntry>>) {
        let mk = || {
            let mut loader = MapClassLoader::new();
            for (n, b) in bytes {
                loader.insert(n.clone(), b.clone());
            }
            Machine::new(Box::new(loader))
        };
        let mut a = mk();
        let mut b = mk();
        b.shared = Arc::clone(&a.shared);
        let entries: Vec<Arc<ClassEntry>> = names
            .iter()
            .map(|n| a.load_class(n).expect("preload through A"))
            .collect();
        for e in &entries {
            let eb = b.load_class(&e.name).expect("B sees the same table");
            assert!(
                Arc::ptr_eq(e, &eb),
                "the two machines must resolve the same Arc for {}",
                e.name
            );
        }
        (a, b, entries)
    }

    fn reset_caches(entries: &[Arc<ClassEntry>]) {
        for e in entries {
            *e.layout.lock().unwrap() = None;
            *e.vtable.lock().unwrap() = None;
        }
    }

    /// Fails the test instead of hanging it if a worker is stuck.
    fn recv_watchdog(rx: &mpsc::Receiver<(usize, usize, String)>, what: &str) -> (usize, usize, String) {
        match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(m) => m,
            Err(_) => panic!("race test stalled: {what} (watchdog fired)"),
        }
    }

    #[test]
    fn concurrent_build_never_sees_a_placeholder() {
        const ROUNDS: usize = 2_000;
        const CHAIN: usize = 16;
        // A deep chain makes the build long enough for the reader's delays to fall inside it.
        let mut names: Vec<String> = Vec::new();
        let mut bytes: Vec<(String, Vec<u8>)> = Vec::new();
        for i in 0..CHAIN {
            let name = format!("race/R{i}");
            let sup = if i == 0 {
                None
            } else {
                Some(format!("race/R{}", i - 1))
            };
            bytes.push((name.clone(), Asm::build(&name, sup.as_deref())));
            names.push(name);
        }
        let top = names.last().unwrap().clone();
        let (mut a, mut b, entries) = shared_pair(&names, &bytes);
        let entry_a = entries.last().unwrap().clone();
        let entry_b = b.load_class(&top).expect("B: top");

        let seq = a.instance_layout(&entry_a).expect("sequential layout");
        let expect_fields = field_sig(&seq);
        assert_eq!(expect_fields.len(), 2 * CHAIN, "chain merge sanity");
        let expect_offsets = seq.offsets.clone();
        let expect_oop = seq.oop_map.clone();
        drop(seq);

        let delays = [
            Duration::ZERO,
            Duration::from_micros(2),
            Duration::from_micros(5),
            Duration::from_micros(10),
            Duration::from_micros(25),
            Duration::from_micros(60),
            Duration::from_micros(150),
            Duration::from_micros(400),
        ];
        let barrier = Arc::new(Barrier::new(2));
        let (tx, rx) = mpsc::channel();
        let workers: Vec<_> = [
            (a, Arc::clone(&entry_a), 0usize),
            (b, entry_b, 1usize),
        ]
        .into_iter()
        .map(|(mut m, entry, side)| {
            let barrier = Arc::clone(&barrier);
            let entries = Arc::new(entries.clone());
            let tx = tx.clone();
            let expect = expect_fields.clone();
            let expect_offsets = expect_offsets.clone();
            let expect_oop = expect_oop.clone();
            std::thread::spawn(move || {
                for round in 0..ROUNDS {
                    if side == 0 {
                        // The barriers keep the reader out while the caches are reset.
                        reset_caches(&entries);
                    }
                    barrier.wait();
                    let msg = if side == 0 {
                        let l = m.instance_layout(&entry);
                        let v = m.vtable(&entry);
                        check(&l, &v, &expect, &expect_offsets, &expect_oop)
                    } else {
                        spin_for(delays[round % delays.len()]);
                        let l = m.instance_layout(&entry);
                        let v = m.vtable(&entry);
                        check(&l, &v, &expect, &expect_offsets, &expect_oop)
                    };
                    tx.send((round, side, msg)).unwrap();
                    barrier.wait();
                }
            })
        })
        .collect();
        drop(tx);
        for _ in 0..ROUNDS * 2 {
            let (round, side, msg) = recv_watchdog(&rx, "layout/vtable hammer");
            assert_eq!(msg, "ok", "round {round} side {side}: {msg}");
        }
        for w in workers {
            w.join().unwrap();
        }
    }

    fn check(
        l: &Result<Arc<InstanceLayout>, crate::VmError>,
        v: &Result<Arc<VTable>, crate::VmError>,
        expect: &FieldSig,
        expect_offsets: &[u32],
        expect_oop: &[u32],
    ) -> String {
        let l = match l {
            Ok(l) => l,
            Err(e) => return format!("layout fault: {e:?}"),
        };
        let sig = field_sig(l);
        if sig != *expect {
            return format!(
                "INCOMPLETE layout ({} fields, expected {}): {:?}",
                sig.len(),
                expect.len(),
                sig
            );
        }
        if l.offsets != expect_offsets || l.oop_map != expect_oop {
            return "layout encoding mismatch".to_string();
        }
        let v = match v {
            Ok(v) => v,
            Err(e) => return format!("vtable fault: {e:?}"),
        };
        match v.get(&("m".to_string(), "()V".to_string())) {
            Some((None, _)) => "ok".to_string(),
            _ => format!("INCOMPLETE vtable ({} entries)", v.len()),
        }
    }
}
