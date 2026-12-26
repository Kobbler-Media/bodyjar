//! First-execution resolution. Each `resolve_*` faults exactly where the checked
//! interpreter would, and on success rewrites the op so the loop never comes back
//! for the same class.
#![allow(unsafe_code)] // Reads and rewrites the current op through its pointer.

use std::sync::Arc;

use super::body::{Callee, NewClass, Pinned};
use super::op::{pair, CallArgs, Op, Opc};
use crate::decoder::{decode, ArrayKind, Ins, InvokeKind};
use crate::error::{JavaFault, VmError};
use crate::interp::linkage::{class_descriptor, cp_field_ref};
use crate::interp::Machine;
use crate::mem::{objmodel, RefMap};
use crate::objects::{self, PrimType, KIND_ARRAY};
use crate::resolve::{ClassEntry, InitState};
use crate::values::Value;

/// How a resolution ended.
pub(super) enum Resolved {
    /// The op was rewritten: execute it again.
    Retry,
    /// The op's work is done.
    Done,
}

/// The method and op a resolution runs for.
struct Site {
    owner: Arc<ClassEntry>,
    ip: *mut Op,
    pc: usize,
    fp: *mut u64,
}

impl Site {
    fn op(&self) -> Op {
        // SAFETY: `ip` is the current op of a live frame.
        unsafe { *self.ip }
    }

    fn set(&self, code: Opc, imm: u64) {
        // SAFETY: as in `op`; nothing else borrows the op array.
        unsafe { (*self.ip).set(code, imm) }
    }

    fn reg(&self, r: u16) -> u64 {
        // SAFETY: register operands are below the frame's register count.
        unsafe { *self.fp.add(usize::from(r)) }
    }

    fn set_reg(&self, r: u16, v: u64) {
        // SAFETY: as in `reg`.
        unsafe { *self.fp.add(usize::from(r)) = v }
    }
}

impl Machine {
    /// The running frame's site. Its `ip` was saved by the loop.
    fn site(&self, ip: *mut Op) -> Site {
        let f = self.fast.frames.last().expect("a running frame");
        // SAFETY: a frame's callee outlives it.
        let callee = unsafe { &*f.callee };
        let pcs = callee.body.as_ref().map(|b| (b.index_of(ip), &b.template.pcs));
        Site {
            owner: Arc::clone(&callee.owner),
            ip,
            pc: pcs.map_or(0, |(i, pcs)| usize::from(pcs[i])),
            fp: f.fp,
        }
    }

    /// The template's version of an op: what it was before any resolution.
    fn original(&self, ip: *mut Op) -> Op {
        let f = self.fast.frames.last().expect("a running frame");
        // SAFETY: a frame's callee outlives it.
        let body = unsafe { &*f.callee }.body.as_ref().expect("a translated method");
        body.template.ops[body.index_of(ip)]
    }

    /// The class id of a non-null register, or the null-pointer fault.
    fn class_of(&self, addr: u32) -> Result<u32, JavaFault> {
        match addr {
            0 => Err(JavaFault::NullPointerException),
            // SAFETY: a live register holds the address of a live object.
            a => Ok(unsafe { self.mem.arena_base().add(a as usize).cast::<u32>().read() }),
        }
    }

    fn array_len(&self, addr: u32) -> u32 {
        // SAFETY: the caller checked that `addr` is an array.
        unsafe { self.mem.arena_base().add((addr + objmodel::PRIM_ARRAY_LEN_OFF) as usize).cast::<u32>().read() }
    }

    fn array_kind(&mut self, class: u32) -> Option<u8> {
        self.class_info(class).filter(|c| c.kind & KIND_ARRAY != 0).map(|c| c.elem)
    }

    #[cold]
    #[inline(never)]
    pub(super) fn resolve_element(&mut self, ip: *mut Op) -> Result<Resolved, VmError> {
        let s = self.site(ip);
        let op = s.op();
        let (arr, idx) = (s.reg(op.b) as u32, s.reg(op.c) as u32 as i32);
        let class = self.class_of(arr)?;
        let elem = self.array_kind(class).ok_or(JavaFault::ArrayStoreException)?;
        let source = decode(&self.code_of(&s), s.pc, s.owner.major_version)?.0;
        let code = element_op(&source, elem).ok_or(JavaFault::ArrayStoreException)?;
        let len = self.array_len(arr);
        if idx as u32 >= len {
            return Err(JavaFault::ArrayIndexOutOfBounds { index: idx, length: len as i32 }.into());
        }
        let known = if class == op.lo() { op.hi() } else { 0 };
        s.set(code, pair(class, known));
        Ok(Resolved::Retry)
    }

    fn code_of(&self, _: &Site) -> Arc<Vec<u8>> {
        let f = self.fast.frames.last().expect("a running frame");
        // SAFETY: a frame's callee outlives it.
        let method = &unsafe { &*f.callee }.method;
        method.code.as_ref().map(|c| Arc::clone(&c.bytes)).unwrap_or_default()
    }

    /// `aastore` of a class not yet known to fit this array class. The array and
    /// index are already checked.
    #[cold]
    #[inline(never)]
    pub(super) fn resolve_ref_store(&mut self, ip: *mut Op) -> Result<Resolved, VmError> {
        let s = self.site(ip);
        let op = s.op();
        let (arr, val) = (s.reg(op.b) as u32, s.reg(op.a) as u32);
        let (arr_class, val_class) = (self.class_of(arr)?, self.class_of(val)?);
        let key = pair(arr_class, val_class);
        if self.fast.site_get(ip, val_class) == Some(u64::from(arr_class)) {
            s.set(Opc::StoreA, key);
            return Ok(Resolved::Retry);
        }
        let value = Value::Ref(self.handle_of(val));
        if !self.array_accepts(self.handle_of(arr), &value)? {
            return Err(JavaFault::ArrayStoreException.into());
        }
        self.fast.site_put(ip, val_class, u64::from(arr_class));
        s.set(Opc::StoreA, key);
        Ok(Resolved::Retry)
    }

    #[cold]
    #[inline(never)]
    pub(super) fn resolve_length(&mut self, ip: *mut Op) -> Result<Resolved, VmError> {
        let s = self.site(ip);
        let class = self.class_of(s.reg(s.op().b) as u32)?;
        if self.array_kind(class).is_none() {
            return Err(crate::Trap::StackTypeMismatch {
                pc: s.pc,
                expected: "array reference",
                got: "instance",
            }
            .into());
        }
        s.set(Opc::ArrLen, u64::from(class));
        Ok(Resolved::Retry)
    }

    #[cold]
    #[inline(never)]
    pub(super) fn resolve_field(&mut self, ip: *mut Op) -> Result<Resolved, VmError> {
        let s = self.site(ip);
        let op = s.op();
        let addr = s.reg(op.b) as u32;
        let (class, offset) = self.site_field_offset(&s, addr)?;
        self.fast.site_put(ip, class, u64::from(offset));
        // SAFETY: `ip` is the current op.
        unsafe { (*ip).imm = pair(class, offset) };
        Ok(Resolved::Retry)
    }

    fn site_field_offset(&mut self, s: &Site, addr: u32) -> Result<(u32, u32), VmError> {
        let (cls, name, desc) = cp_field_ref(s.owner.cf.constant_pool(), s.op().c)?;
        let declared = self.find_field_owner(s.owner.scope, &cls, &name, &desc)?;
        let class = self.class_of(addr)?;
        Ok((class, self.runtime_field_offset(self.handle_of(addr), &declared, &name, &desc)?))
    }

    #[cold]
    #[inline(never)]
    pub(super) fn resolve_static(&mut self, ip: *mut Op) -> Result<Resolved, VmError> {
        let s = self.site(ip);
        let op = s.op();
        let (cls, name, desc) = cp_field_ref(s.owner.cf.constant_pool(), op.c)?;
        let (owner, field) = self.resolve_static_field(&s.owner, &cls, &name, &desc)?;
        let slot = usize::from(field.slot);
        let cell = owner.statics.cell(slot).ok_or(crate::Trap::LocalIndexOutOfBounds { index: field.slot })?;
        let is_ref = objmodel::is_ref_desc(&desc);
        let (get, code) = match (op.is(Opc::GetStatic), is_ref) {
            (true, false) => (true, Opc::GetCell),
            (true, true) => (true, Opc::GetCellRef),
            (false, false) => (false, Opc::PutCell),
            (false, true) => (false, Opc::PutCellRef),
        };
        if is_initialized(&owner) {
            self.fast.pinned_classes.insert(Arc::as_ptr(&owner) as usize, Arc::clone(&owner));
            s.set(code, std::ptr::from_ref(cell) as u64);
            return Ok(Resolved::Retry);
        }
        // Still inside <clinit> on this thread: other threads must keep checking.
        let kind = super::flow::Kind::of_descriptor(&desc).unwrap_or(super::flow::Kind::Int);
        if get {
            let v = owner.statics.get(slot).unwrap_or(Value::Int(0));
            // The register stack may have moved during initialization.
            let s = self.site(ip);
            s.set_reg(op.a, self.to_word(kind, &v).unwrap_or(0));
        } else {
            let v = self.to_value(kind, self.site(ip).reg(op.a));
            owner.statics.set(slot, &v);
        }
        Ok(Resolved::Done)
    }

    #[cold]
    #[inline(never)]
    pub(super) fn resolve_new(&mut self, ip: *mut Op) -> Result<Resolved, VmError> {
        let s = self.site(ip);
        let op = s.op();
        let name = class_descriptor(s.owner.cf.constant_pool(), op.c)?;
        let entry = self.instantiable_class(s.owner.scope, &name)?;
        let layout = self.instance_layout(&entry)?;
        let map = RefMap::intern(&layout.oop_map);
        let plain = name != objects::STR_CLASS_NAME && map != RefMap::SIDE;
        if !plain || !is_initialized(&entry) {
            let r = self.new_object(&entry, &name)?;
            self.site(ip).set_reg(op.a, u64::from(self.obj_addr(r)?));
            return Ok(Resolved::Done);
        }
        let recipe = Pinned::new(NewClass {
            class: self.entry_class_id(&entry),
            size: layout.size,
            map,
        });
        s.set(Opc::NewFast, recipe.get() as u64);
        self.fast.new_classes.push(recipe);
        Ok(Resolved::Retry)
    }

    #[inline(never)]
    pub(super) fn new_array(&mut self, ip: *mut Op, len: i32) -> Result<(), VmError> {
        let s = self.site(ip);
        let op = s.op();
        let r = if op.is(Opc::NewArray) {
            let mut class = op.lo();
            if class == 0 {
                let elem = PrimType::from_atype(op.c as u8)
                    .ok_or(crate::Trap::InvalidOpcode { pc: s.pc, opcode: op.c as u8 })?;
                class = self.class_id(&format!("[{}", elem.letter()));
                s.set(Opc::NewArray, u64::from(class));
            }
            objmodel::alloc_prim_array(&mut self.mem, class, len)
        } else {
            let (mut class, mut elem) = (op.lo(), op.hi());
            if class == 0 {
                (class, elem) = self.ref_array_classes(&s.owner, op.c)?;
                s.set(Opc::ANewArray, pair(class, elem));
            }
            objmodel::alloc_ref_array(&mut self.mem, class, elem, len)
        }
        .map_err(objects::heap_fault)?;
        self.site(ip).set_reg(op.a, u64::from(self.obj_addr(r)?));
        Ok(())
    }

    #[inline(never)]
    pub(super) fn new_multi_array(&mut self, ip: *mut Op) -> Result<(), VmError> {
        let s = self.site(ip);
        let op = s.op();
        let first = op.imm as u16;
        let counts: Vec<i32> = (0..op.b).map(|i| s.reg(first + i) as u32 as i32).collect();
        let r = self.new_multi_array_of(&s.owner, op.c, &counts)?;
        self.site(ip).set_reg(op.a, u64::from(self.obj_addr(r)?));
        Ok(())
    }

    fn cast_target(&self, s: &Site) -> Result<String, VmError> {
        class_descriptor(s.owner.cf.constant_pool(), s.op().c)
    }

    #[cold]
    #[inline(never)]
    pub(super) fn resolve_cast(&mut self, ip: *mut Op) -> Result<Resolved, VmError> {
        let s = self.site(ip);
        let addr = s.reg(s.op().b) as u32;
        let class = self.class_of(addr)?;
        let to = self.cast_target(&s)?;
        let r = self.handle_of(addr);
        if !self.assignable(&Value::Ref(r), &to, s.owner.scope)? {
            let from = Some(self.runtime_type_name(r).unwrap_or_else(|_| "reference".into()));
            return Err(JavaFault::ClassCastException { from, to }.into());
        }
        self.fast.site_put(ip, class, 1);
        s.set(Opc::CheckCast, u64::from(class));
        Ok(Resolved::Retry)
    }

    #[cold]
    #[inline(never)]
    pub(super) fn resolve_instanceof(&mut self, ip: *mut Op) -> Result<Resolved, VmError> {
        let s = self.site(ip);
        let addr = s.reg(s.op().b) as u32;
        let class = self.class_of(addr)?;
        let to = self.cast_target(&s)?;
        let yes = self.assignable(&Value::Ref(self.handle_of(addr)), &to, s.owner.scope)?;
        self.fast.site_put(ip, class, u64::from(yes));
        let op = s.op();
        s.set(Opc::InstanceOf, if yes { pair(class, op.hi()) } else { pair(op.lo(), class) });
        Ok(Resolved::Retry)
    }

    /// `ldc` of a string or class: both are interned for good and objects do not
    /// move, so the op becomes a plain constant.
    #[cold]
    #[inline(never)]
    pub(super) fn resolve_constant(&mut self, ip: *mut Op) -> Result<Resolved, VmError> {
        let s = self.site(ip);
        let r = self.ldc_object(&s.owner, s.op().c)?;
        s.set(Opc::Const, u64::from(self.obj_addr(r)?));
        Ok(Resolved::Retry)
    }

    /// Resolve a call, for the receiver's class if it has one.
    #[cold]
    #[inline(never)]
    pub(super) fn resolve_call(&mut self, ip: *mut Op) -> Result<*const Callee, VmError> {
        self.sync_epoch();
        let s = self.site(ip);
        let kind = invoke_kind(&self.original(ip));
        let site = self.resolve_call_site(&s.owner, kind, self.original(ip).c)?;
        // SAFETY: a frame's callee outlives it.
        let nregs = unsafe { (*self.fast.frames.last().expect("a running frame").callee).nregs };
        if kind == InvokeKind::Static {
            let callee = self.callee(&site.owner, &site.method);
            if is_initialized(&site.owner) {
                // SAFETY: `ip` is the current op.
                unsafe {
                    (*ip).c = nregs;
                    (*ip).set(Opc::CallFixed, callee as u64);
                }
            }
            return Ok(callee);
        }
        // Finding the class may have run Java and moved the register stack.
        let s = self.site(ip);
        let args = Self::call_args(ip);
        // SAFETY: argument words follow every call.
        let receiver = s.reg(unsafe { (*args).regs[0] }) as u32;
        let class = self.class_of(receiver)?;
        let (owner, method) = self.select_target(&s.owner, self.handle_of(receiver), kind, &site)?;
        let callee = self.callee(&owner, &method);
        self.fast.site_put(ip, class, callee as u64);
        // SAFETY: as above.
        unsafe {
            (*args).class = class;
            (*ip).c = nregs;
            (*ip).set(Opc::CallCached, callee as u64);
        }
        Ok(callee)
    }

    fn call_args(ip: *mut Op) -> *mut CallArgs {
        ip.wrapping_add(1).cast()
    }
}

/// Is the class for good past its initializer, so uses need no more checks?
fn is_initialized(class: &ClassEntry) -> bool {
    class.init_state.lock().unwrap().state == InitState::Initialized
}

fn invoke_kind(op: &Op) -> InvokeKind {
    if op.is(Opc::InvokeStatic) {
        InvokeKind::Static
    } else if op.is(Opc::InvokeSpecial) {
        InvokeKind::Special
    } else if op.is(Opc::InvokeInterface) {
        InvokeKind::Interface
    } else {
        InvokeKind::Virtual
    }
}

/// The op for `source` on an array of element type `elem`; `None` on a mismatch.
fn element_op(source: &Ins, elem: u8) -> Option<Opc> {
    let (kind, load) = match source {
        Ins::ArrayLoad(k) => (*k, true),
        Ins::ArrayStore(k) => (*k, false),
        _ => return None,
    };
    let (l, s) = match (kind, elem) {
        (ArrayKind::Int, b'I') | (ArrayKind::Float, b'F') => (Opc::LoadI, Opc::StoreI),
        (ArrayKind::Long, b'J') | (ArrayKind::Double, b'D') => (Opc::LoadL, Opc::StoreL),
        (ArrayKind::Byte, b'B') => (Opc::LoadB, Opc::StoreB),
        (ArrayKind::Byte, b'Z') => (Opc::LoadZ, Opc::StoreZ),
        (ArrayKind::Char, b'C') => (Opc::LoadC, Opc::StoreC),
        (ArrayKind::Short, b'S') => (Opc::LoadS, Opc::StoreS),
        (ArrayKind::Ref, e) if PrimType::from_letter(e).is_none() => (Opc::LoadA, Opc::StoreA),
        _ => return None,
    };
    Some(if load { l } else { s })
}
