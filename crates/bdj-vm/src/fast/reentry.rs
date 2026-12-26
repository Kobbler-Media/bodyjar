//! Virtual calls by name from natives (`NativeCtx::call_method`).
#![allow(unsafe_code)] // Dereferences cached call records.

use super::body::Callee;
use crate::error::{JavaFault, VmError};
use crate::interp::linkage::OBJECT;
use crate::interp::Machine;
use crate::mem::JRef;
use crate::objects;
use crate::values::Value;
use bdj_classfile::AccessFlags;

const SLOTS: usize = 256;

struct Selected {
    /// Registry id.
    class: u32,
    name: Box<str>,
    descriptor: Box<str>,
    callee: *const Callee,
}

pub(super) struct NamedCalls(crate::lookup::Slots<Selected>);

impl NamedCalls {
    pub(super) fn new() -> NamedCalls {
        NamedCalls(std::iter::repeat_with(|| None).take(SLOTS).collect())
    }

    pub(super) fn clear(&mut self) {
        self.0.fill_with(|| None);
    }

    fn slot(class: u32, name: &str) -> usize {
        let b = name.as_bytes();
        let ends = b.first().map_or(0, |&c| usize::from(c)) * 31 + b.len();
        ((class as usize).wrapping_mul(0x9E37_79B1) ^ ends.wrapping_mul(17)) % SLOTS
    }

    fn get(&self, class: u32, name: &str, descriptor: &str) -> Option<*const Callee> {
        let s = self.0[Self::slot(class, name)].as_ref()?;
        (s.class == class && *s.name == *name && *s.descriptor == *descriptor).then_some(s.callee)
    }

    fn put(&mut self, class: u32, name: &str, descriptor: &str, callee: *const Callee) {
        self.0[Self::slot(class, name)] =
            Some(Selected { class, name: name.into(), descriptor: descriptor.into(), callee });
    }
}

fn icce(what: String) -> VmError {
    JavaFault::IncompatibleClassChangeError { what }.into()
}

impl Machine {
    /// Call the instance method `name` + `descriptor` that the runtime class of
    /// `receiver` selects. `args` exclude the receiver.
    pub(crate) fn call_method_on(
        &mut self,
        receiver: JRef,
        name: &str,
        descriptor: &str,
        args: &[Value],
    ) -> Result<Value, VmError> {
        if receiver.is_null() {
            return Err(icce(format!("receiver of {name}{descriptor} is null")));
        }
        self.sync_epoch();
        let class = self.obj_class_id(receiver)?;
        let callee = match self.fast.named_calls.get(class, name, descriptor) {
            Some(callee) => callee,
            None => self.select_by_name(receiver, class, name, descriptor)?,
        };
        // SAFETY: callees live as long as their class.
        let c = unsafe { &*callee };
        let expected = c.method.parsed.params().len();
        if expected != args.len() {
            return Err(icce(format!(
                "{}.{name}{descriptor}: {} argument(s) supplied, descriptor takes {expected}",
                c.owner.name,
                args.len() + 1,
            )));
        }
        let mut all = self.arg_buffers.pop().unwrap_or_default();
        all.push(Value::Ref(receiver));
        all.extend_from_slice(args);
        let result = if c.method.is_native {
            self.call_native_fast(c, &all).map(|v| v.unwrap_or(Value::Ref(JRef::NULL)))
        } else {
            self.run_callee(callee, &all)
                .and_then(|v| v.ok_or_else(|| icce(format!("{}.{name}{descriptor} returned void", c.owner.name))))
        };
        all.clear();
        self.arg_buffers.push(all);
        result
    }

    /// Call the method `name` that takes and returns nothing.
    pub(crate) fn call_void_method(&mut self, receiver: JRef, name: &str) -> Result<(), VmError> {
        match self.call_method_on(receiver, name, "()V", &[]) {
            Err(VmError::Java(JavaFault::IncompatibleClassChangeError { what })) if what.ends_with("returned void") => Ok(()),
            other => other.map(drop),
        }
    }

    #[cold]
    fn select_by_name(
        &mut self,
        receiver: JRef,
        class: u32,
        name: &str,
        descriptor: &str,
    ) -> Result<*const Callee, VmError> {
        // The class resolves in the receiver's own scope, not the caller's.
        let runtime = if self.class_kind(class).is_some_and(|k| k & objects::KIND_ARRAY != 0) {
            self.load_class(OBJECT)?
        } else {
            self.runtime_class(receiver)?
        };
        let (owner, method) = self.find_virtual(&runtime, name, descriptor).ok_or_else(|| {
            VmError::Java(JavaFault::NoSuchMethodError {
                owner: runtime.name.clone(),
                name: name.to_string(),
                descriptor: descriptor.to_string(),
            })
        })?;
        if method.is(AccessFlags::STATIC) {
            return Err(icce(format!("{}.{name}{descriptor} is static", runtime.name)));
        }
        self.ensure_initialized(&runtime)?;
        let callee = self.callee(&owner, &method);
        self.fast.named_calls.put(class, name, descriptor, callee);
        Ok(callee)
    }
}
