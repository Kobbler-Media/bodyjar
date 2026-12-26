//! Field resolution (JVMS 5.4.3.2), shared by both execution tiers and the natives.

use std::sync::Arc;

use bdj_classfile::AccessFlags;

use super::linkage::icce;
use super::Machine;
use crate::error::{JavaFault, VmError};
use crate::mem::JRef;
use crate::resolve::{find_declared_field, ClassEntry, DeclaredField, ScopeId, StaticField};

impl Machine {
    /// Look a field up in `class`, then its superinterfaces, then its superclass and that
    /// one's superinterfaces. Loads what it walks over and initializes nothing.
    fn find_field(
        &mut self,
        class: &Arc<ClassEntry>,
        name: &str,
        desc: &str,
    ) -> Result<Option<(Arc<ClassEntry>, DeclaredField)>, VmError> {
        let mut pending = vec![Arc::clone(class)];
        let mut seen: Vec<*const ClassEntry> = Vec::new();
        while let Some(entry) = pending.pop() {
            if seen.contains(&Arc::as_ptr(&entry)) {
                continue;
            }
            seen.push(Arc::as_ptr(&entry));
            if let Some(field) = find_declared_field(&entry, name, desc) {
                return Ok(Some((entry, field)));
            }
            if let Some(sup) = entry.super_name.as_deref().filter(|_| !entry.is_interface) {
                pending.push(self.load_class_in(entry.scope, sup)?);
            }
            for iface in entry.interface_names.iter().rev() {
                // A missing interface declares nothing, as for method lookup.
                pending.extend(self.load_class_in(entry.scope, iface));
            }
        }
        Ok(None)
    }

    fn resolve_field_ref(
        &mut self,
        scope: ScopeId,
        cls: &str,
        name: &str,
        desc: &str,
    ) -> Result<(Arc<ClassEntry>, DeclaredField), VmError> {
        let named = self.load_class_in(scope, cls)?;
        self.find_field(&named, name, desc)?.ok_or_else(|| {
            JavaFault::NoSuchFieldError {
                owner: cls.to_string(),
                name: name.to_string(),
                descriptor: desc.to_string(),
            }
            .into()
        })
    }

    /// The class declaring the instance field that `cls.name` resolves to.
    pub(crate) fn find_field_owner(
        &mut self,
        scope: ScopeId,
        cls: &str,
        name: &str,
        desc: &str,
    ) -> Result<String, VmError> {
        match self.resolve_field_ref(scope, cls, name, desc)? {
            (owner, DeclaredField::Instance) => Ok(owner.name.clone()),
            (owner, DeclaredField::Static(_)) => Err(icce(format!("{}.{name} is a static field", owner.name))),
        }
    }

    /// Resolve a static field used by `from`, initializing the class that declares it.
    pub(crate) fn resolve_static_field(
        &mut self,
        from: &Arc<ClassEntry>,
        cls: &str,
        name: &str,
        desc: &str,
    ) -> Result<(Arc<ClassEntry>, StaticField), VmError> {
        let (owner, field) = match self.resolve_field_ref(from.scope, cls, name, desc)? {
            (owner, DeclaredField::Static(field)) => (owner, field),
            (owner, DeclaredField::Instance) => {
                return Err(icce(format!("{}.{name} is not a static field", owner.name)));
            }
        };
        if field.access_flags & AccessFlags::PRIVATE != 0 && owner.name != from.name {
            let member = format!("{}.{} {}", owner.name, field.name, field.descriptor);
            return Err(JavaFault::IllegalAccessError { member }.into());
        }
        self.ensure_initialized(&owner)?;
        Ok((owner, field))
    }

    /// Where a static field natives name lives. Initializes nothing.
    pub(crate) fn static_field_slot(
        &mut self,
        class: &Arc<ClassEntry>,
        name: &str,
        desc: &str,
    ) -> Result<Option<(Arc<ClassEntry>, usize)>, VmError> {
        Ok(match self.find_field(class, name, desc)? {
            Some((owner, DeclaredField::Static(field))) => Some((owner, usize::from(field.slot))),
            _ => None,
        })
    }

    /// Byte offset of the field declared by `declared` in the instance `r`.
    pub(crate) fn runtime_field_offset(
        &mut self,
        r: JRef,
        declared: &str,
        name: &str,
        desc: &str,
    ) -> Result<u32, VmError> {
        if !self.is_instance_obj(r) {
            return Err(icce(format!("field access {name} {desc}: receiver is not an instance")));
        }
        let (class, scope) = self.runtime_name_and_scope(r)?;
        let class = self.load_class_in(scope, &class)?;
        let layout = self.instance_layout(&class)?;
        let slot = layout.slot_of(name, desc, declared).ok_or_else(|| {
            icce(format!(
                "runtime type {} is not an instance of the field's declaring class {declared}",
                class.name
            ))
        })?;
        Ok(layout.offsets[slot])
    }
}
