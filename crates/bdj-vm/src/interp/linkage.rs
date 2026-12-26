//! Symbolic resolution, shared by both execution tiers: from a constant-pool
//! entry to the class, field or method it names, raising the same faults in the
//! same order whichever tier asks.

use std::sync::Arc;

use bdj_classfile::{AccessFlags, Constant, ConstantPool, Type};

use super::{Machine, ARRAY_DEPTH_CAP};
use crate::decoder::InvokeKind;
use crate::error::{JavaFault, VmError};
use crate::mem::{objmodel, JRef};
use crate::objects::{self, PrimType};
use crate::resolve::{
    find_interface_method, find_virtual_method, most_specific_methods, ClassEntry, MethodData, ScopeId,
};

pub(crate) type Method = (Arc<ClassEntry>, Arc<MethodData>);

/// A resolved method reference, before the receiver picks an implementation.
pub(crate) struct CallSite {
    cls: String,
    name: String,
    desc: String,
    named: Arc<ClassEntry>,
    pub(crate) owner: Arc<ClassEntry>,
    pub(crate) method: Arc<MethodData>,
}

pub(crate) const OBJECT: &str = "java/lang/Object";

/// What every array implements besides `Object`'s methods.
const ARRAY_INTERFACES: [&str; 2] = ["java/lang/Cloneable", "java/io/Serializable"];

pub(super) fn icce(what: String) -> VmError {
    JavaFault::IncompatibleClassChangeError { what }.into()
}

impl Machine {
    /// The implementation of `name` + `desc` an instance of `class` runs.
    pub(crate) fn find_virtual(&self, class: &Arc<ClassEntry>, name: &str, desc: &str) -> Option<Method> {
        let s = self.shared.lock().unwrap();
        find_virtual_method(&s.classes, &s.scope_parents, class, name, desc)
    }

    /// The initialized class `new name` instantiates.
    pub(crate) fn instantiable_class(&mut self, scope: ScopeId, name: &str) -> Result<Arc<ClassEntry>, VmError> {
        if name.starts_with('[') {
            return Err(JavaFault::InstantiationException.into());
        }
        let entry = self.load_class_in(scope, name)?;
        if entry.is_interface || entry.is_abstract {
            return Err(JavaFault::InstantiationError { what: entry.name.clone() }.into());
        }
        self.ensure_initialized(&entry)?;
        Ok(entry)
    }

    /// Allocate a zeroed instance of a class from [`Self::instantiable_class`].
    pub(crate) fn new_object(&mut self, entry: &Arc<ClassEntry>, name: &str) -> Result<JRef, VmError> {
        if name == objects::STR_CLASS_NAME {
            let id = self.class_id(name);
            return Ok(objmodel::alloc_string(&mut self.mem, id, &[]).map_err(objects::heap_fault)?);
        }
        let layout = self.instance_layout(entry)?;
        Ok(self.alloc_instance_obj(entry, &layout)?)
    }

    /// Class ids (array, element) for `anewarray` of constant-pool class `idx`.
    pub(crate) fn ref_array_classes(&mut self, owner: &ClassEntry, idx: u16) -> Result<(u32, u32), VmError> {
        let comp = class_descriptor(owner.cf.constant_pool(), idx)?;
        let scope = self.array_scope(&comp, owner.scope)?;
        let array = if comp.starts_with('[') { format!("[{comp}") } else { format!("[L{comp};") };
        Ok((self.class_id_in(scope, &array), self.class_id_in(scope, &comp)))
    }

    /// `multianewarray` of constant-pool class `idx`.
    pub(crate) fn new_multi_array_of(&mut self, owner: &ClassEntry, idx: u16, counts: &[i32]) -> Result<JRef, VmError> {
        let desc = class_descriptor(owner.cf.constant_pool(), idx)?;
        let scope = self.array_scope(&desc, owner.scope)?;
        let dims = counts.len();
        if dims == 0 || dims > desc.bytes().take_while(|&b| b == b'[').count() {
            return Err(icce("multianewarray target is not an array type".into()));
        }
        if Type::parse(&desc).is_err() {
            let reason = format!("multianewarray descriptor {desc}: malformed");
            return Err(JavaFault::ClassFormatError { reason }.into());
        }
        let mut levels = Vec::with_capacity(dims);
        for (d, &len) in counts.iter().enumerate() {
            let class_id = self.class_id_in(scope, &desc[d..]);
            let comp = &desc[d + 1..];
            let prim = comp.as_bytes().first().filter(|_| comp.len() == 1);
            let elem = match prim.and_then(|&c| objmodel::PrimElem::from_letter(c)) {
                Some(p) => objmodel::MnaElem::Prim(p),
                None if d + 1 == dims => {
                    let bare = comp.strip_prefix('L').and_then(|r| r.strip_suffix(';')).unwrap_or(comp);
                    objmodel::MnaElem::Ref(self.class_id_in(scope, bare))
                }
                None => objmodel::MnaElem::Ref(self.class_id_in(scope, comp)),
            };
            levels.push(objmodel::MnaLevel { len, class_id, elem });
        }
        Ok(objmodel::alloc_mna(&mut self.mem, &levels).map_err(objects::heap_fault)?)
    }

    /// The scope array types over `desc` belong to: the one defining the class at the
    /// bottom, which must load.
    pub(crate) fn array_scope(&mut self, desc: &str, scope: ScopeId) -> Result<ScopeId, VmError> {
        let rest = desc.trim_start_matches('[');
        if desc.len() - rest.len() >= ARRAY_DEPTH_CAP {
            return Err(JavaFault::StackOverflowError.into());
        }
        // A class may well be called `I`.
        let primitive = |b: &u8| PrimType::from_letter(*b).is_some();
        if rest.is_empty() || rest.len() < desc.len() && rest.len() == 1 && rest.as_bytes().iter().all(primitive) {
            return Ok(ScopeId::ROOT);
        }
        let base = rest.strip_prefix('L').and_then(|r| r.strip_suffix(';')).unwrap_or(rest);
        match self.load_class_in(scope, base) {
            Ok(entry) => Ok(entry.scope),
            // The fault names the array type, as the JDK's does.
            Err(VmError::Java(JavaFault::NoClassDefFoundError { .. })) => {
                Err(JavaFault::NoClassDefFoundError { name: desc.to_string() }.into())
            }
            Err(other) => Err(other),
        }
    }

    /// The object an `ldc` of a String or Class constant pushes.
    pub(crate) fn ldc_object(&mut self, owner: &ClassEntry, idx: u16) -> Result<JRef, VmError> {
        let pool = owner.cf.constant_pool();
        let not_text = |i: u16, what: &str| JavaFault::VerifyError {
            reason: format!("ldc {what} index {i} is not a Utf8 constant"),
        };
        match pool.slot(idx) {
            Some(Constant::String { string_index }) => {
                let units = pool.utf16(*string_index).ok_or_else(|| not_text(*string_index, "String"))?;
                Ok(self.intern_units(units)?)
            }
            Some(Constant::Class { name_index }) => {
                let name = pool.utf8(*name_index).ok_or_else(|| not_text(*name_index, "class"))?;
                Ok(self.class_object_pub_in(owner.scope, name)?)
            }
            _ => Err(JavaFault::VerifyError {
                reason: format!("ldc index {idx} does not name a loadable constant"),
            }
            .into()),
        }
    }

    /// Resolve method reference `idx` of `from` for an invoke instruction and check
    /// that the instruction fits it. A static target's class is initialized.
    pub(crate) fn resolve_call_site(
        &mut self,
        from: &Arc<ClassEntry>,
        kind: InvokeKind,
        idx: u16,
    ) -> Result<CallSite, VmError> {
        let pool = from.cf.constant_pool();
        let (cls, name, desc) = cp_method_ref(pool, idx)?;
        let names_interface = matches!(pool.slot(idx), Some(Constant::InterfaceMethodRef { .. }));
        let named = if cls.starts_with('[') {
            self.array_scope(&cls, from.scope)?;
            self.load_class_in(from.scope, OBJECT)?
        } else {
            self.load_class_in(from.scope, &cls)?
        };
        if named.is_interface != names_interface {
            let is = if named.is_interface { "is an" } else { "is not an" };
            return Err(icce(format!("{cls} {is} interface (invoke{} resolution)", format!("{kind:?}").to_lowercase())));
        }
        let is_init = name == "<init>";
        let mut found = self.find_method(&named, &name, &desc);
        if found.is_none() && kind == InvokeKind::Interface {
            let object = self.load_class_in(from.scope, OBJECT)?;
            found = self
                .find_method(&object, &name, &desc)
                .filter(|(_, m)| m.is(AccessFlags::PUBLIC) && !m.is(AccessFlags::STATIC));
        }
        let (owner, method) = found
            // Constructors are not inherited.
            .filter(|hit| !(kind == InvokeKind::Special && is_init) || hit.0.name == named.name)
            .ok_or_else(|| JavaFault::NoSuchMethodError {
                owner: cls.clone(),
                name: name.clone(),
                descriptor: desc.clone(),
            })?;
        let is_static = method.is(AccessFlags::STATIC);
        let special_name = is_init || name == "<clinit>";
        let misuse = match kind {
            InvokeKind::Static if special_name => Some(format!("{cls}.{name} is not invocable by invokestatic")),
            InvokeKind::Static if !is_static => Some(format!("{}.{name}{desc} is not static", owner.name)),
            InvokeKind::Virtual if is_init => Some("<init> via invokevirtual".to_string()),
            InvokeKind::Interface if special_name => {
                Some(format!("{cls}.{name} is not invocable by invokeinterface"))
            }
            InvokeKind::Static => None,
            _ if is_static => {
                let ins = format!("{kind:?}").to_lowercase();
                Some(format!("{}.{name}{desc} is static (invoke{ins})", owner.name))
            }
            _ => None,
        };
        if let Some(what) = misuse {
            return Err(icce(what));
        }
        if kind == InvokeKind::Static {
            self.ensure_initialized(&owner)?;
        }
        Ok(CallSite { cls, name, desc, named, owner, method })
    }

    fn find_method(&self, on: &Arc<ClassEntry>, name: &str, desc: &str) -> Option<Method> {
        let s = self.shared.lock().unwrap();
        let find = if on.is_interface { find_interface_method } else { find_virtual_method };
        find(&s.classes, &s.scope_parents, on, name, desc)
    }

    pub(crate) fn most_specific_methods(&self, class: &Arc<ClassEntry>, name: &str, desc: &str) -> Vec<Method> {
        let s = self.shared.lock().unwrap();
        most_specific_methods(&s.classes, &s.scope_parents, class, name, desc)
    }

    /// Pick the implementation a non-static call from `from` runs for `recv`. Depends
    /// only on the call site and the receiver's class.
    pub(crate) fn select_target(
        &mut self,
        from: &Arc<ClassEntry>,
        recv: JRef,
        kind: InvokeKind,
        site: &CallSite,
    ) -> Result<Method, VmError> {
        let (name, desc) = (site.name.as_str(), site.desc.as_str());
        let (rt_name, rt_scope) = self.runtime_name_and_scope(recv)?;
        let is_array = rt_name.starts_with('[');
        let rt = self.load_class_in(rt_scope, if is_array { OBJECT } else { &rt_name })?;
        let abstract_method = |on: &str| VmError::from(JavaFault::AbstractMethodError {
            method: format!("{on}.{name}{desc}"),
        });
        let (owner, method) = match kind {
            InvokeKind::Virtual if site.method.is(AccessFlags::PRIVATE) => {
                (Arc::clone(&site.owner), Arc::clone(&site.method))
            }
            InvokeKind::Virtual => match self.dispatch_virtual(&rt, name, desc)? {
                Some(hit) => hit,
                None if site.owner.is_interface => {
                    self.dispatch_interface(&rt, name, desc)?.ok_or_else(|| abstract_method(&rt.name))?
                }
                None => return Err(icce(format!("{} has no {name}{desc}", rt.name))),
            },
            InvokeKind::Special => {
                let start = self.special_search_start(from, site)?;
                self.find_method(&start, name, desc).ok_or_else(|| abstract_method(&site.cls))?
            }
            InvokeKind::Interface => {
                let implemented = if is_array {
                    ARRAY_INTERFACES.contains(&site.named.name.as_str())
                } else {
                    self.is_subtype(&rt, &site.named)
                };
                if !implemented {
                    return Err(icce(format!(
                        "Class {rt_name} does not implement the requested interface {}",
                        site.named.name
                    )));
                }
                let hit = self.dispatch_interface(&rt, name, desc)?;
                let (owner, m) = hit.ok_or_else(|| abstract_method(&site.named.name))?;
                if !m.is(AccessFlags::PUBLIC | AccessFlags::PRIVATE) {
                    let member = format!("{}.{name}{desc}", owner.name);
                    return Err(JavaFault::IllegalAccessError { member }.into());
                }
                (owner, m)
            }
            InvokeKind::Static => (Arc::clone(&site.owner), Arc::clone(&site.method)),
        };
        Ok((owner, method))
    }

    /// Where `invokespecial` starts looking: the direct superclass of the calling
    /// class for a `super.m()` call (`ACC_SUPER`), else the named class.
    fn special_search_start(&mut self, from: &Arc<ClassEntry>, site: &CallSite) -> Result<Arc<ClassEntry>, VmError> {
        // ACC_SUPER shares its bit with ACC_SYNCHRONIZED.
        let super_bit = from.cf.access_flags().contains(AccessFlags::SYNCHRONIZED);
        let is_super_call = site.name != "<init>"
            && super_bit
            && !site.named.is_interface
            && self.is_strict_superclass(from, &site.named.name);
        match from.super_name.as_deref().filter(|_| is_super_call) {
            Some(sup) => self.load_class_in(from.scope, sup),
            None => Ok(Arc::clone(&site.named)),
        }
    }

    fn is_strict_superclass(&mut self, of: &Arc<ClassEntry>, target: &str) -> bool {
        let mut cur = Arc::clone(of);
        let mut visited: Vec<*const ClassEntry> = Vec::new();
        while let Some(sup) = cur.super_name.clone().filter(|_| !visited.contains(&Arc::as_ptr(&cur))) {
            if sup == target {
                return true;
            }
            visited.push(Arc::as_ptr(&cur));
            match self.load_class_in(cur.scope, &sup) {
                Ok(s) => cur = s,
                Err(_) => return false,
            }
        }
        false
    }
}

/// (class, name, descriptor) of a field reference.
pub(crate) fn cp_field_ref(pool: &ConstantPool, idx: u16) -> Result<(String, String, String), VmError> {
    match pool.slot(idx) {
        Some(Constant::FieldRef { class_index, name_and_type_index }) => {
            member_names(pool, *class_index, *name_and_type_index, "Fieldref")
        }
        _ => Err(JavaFault::VerifyError { reason: format!("field index {idx} is not a Fieldref") }.into()),
    }
}

/// (class, name, descriptor) of a class or interface method reference.
pub(super) fn cp_method_ref(pool: &ConstantPool, idx: u16) -> Result<(String, String, String), VmError> {
    match pool.slot(idx) {
        Some(
            Constant::MethodRef { class_index, name_and_type_index }
            | Constant::InterfaceMethodRef { class_index, name_and_type_index },
        ) => member_names(pool, *class_index, *name_and_type_index, "Methodref"),
        _ => Err(JavaFault::VerifyError { reason: format!("invoke index {idx} is not a Methodref") }.into()),
    }
}

fn member_names(
    pool: &ConstantPool,
    class_index: u16,
    nat_index: u16,
    what: &str,
) -> Result<(String, String, String), VmError> {
    let bad = |reason: String| VmError::Java(JavaFault::VerifyError { reason });
    let malformed = || bad(format!("{what} name-and-type index {nat_index} is malformed"));
    let cls = pool
        .class_name(class_index)
        .ok_or_else(|| bad(format!("{what} class index {class_index} is not a Class constant")))?;
    let name = pool.name_and_type_name(nat_index).ok_or_else(malformed)?;
    let desc = pool.name_and_type_descriptor(nat_index).ok_or_else(malformed)?;
    Ok((cls.to_string(), name.to_string(), desc.to_string()))
}

pub(crate) fn class_descriptor(pool: &ConstantPool, idx: u16) -> Result<String, VmError> {
    pool.class_name(idx).map(str::to_string).ok_or_else(|| {
        JavaFault::VerifyError { reason: format!("class index {idx} is not a Class constant") }.into()
    })
}
