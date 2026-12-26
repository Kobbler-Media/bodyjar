//! Classes as the VM holds them: loading by name, linking, and the lookup of methods and fields by
//! name. Dispatch on a receiver's class is in [`crate::objects`].

use std::collections::HashMap;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};


use bdj_classfile::attribute::AttributeValue;
use bdj_classfile::{AccessFlags, ClassFile, Constant, Type};

use crate::error::JavaFault;
use crate::mem::JRef;
use crate::statics::Statics;
use crate::values::Value;

/// Supplies the bytes of a class by internal name (`java/lang/String`).
///
/// `None` means not found and becomes a `NoClassDefFoundError` where the class is needed. A read
/// error cannot be told apart from that.
pub trait ClassLoader: Send + Sync {
    fn find_class(&self, name: &str) -> Option<Vec<u8>>;
}

#[derive(Default)]
pub struct MapClassLoader {
    classes: HashMap<String, Vec<u8>>,
}

impl MapClassLoader {
    pub fn new() -> MapClassLoader {
        MapClassLoader {
            classes: HashMap::new(),
        }
    }

    pub fn insert(&mut self, name: impl Into<String>, bytes: Vec<u8>) {
        self.classes.insert(name.into(), bytes);
    }
}

impl ClassLoader for MapClassLoader {
    fn find_class(&self, name: &str) -> Option<Vec<u8>> {
        self.classes.get(name).cloned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitState {
    Loaded,
    /// `<clinit>` is running. The thread running it may use the class. Others wait.
    Initializing,
    Initialized,
    /// `<clinit>` threw. Every later use raises `NoClassDefFoundError`.
    Failed,
}

/// The state and the initializing thread, under one lock, so that no thread sees `Initializing`
/// without knowing whose it is.
#[derive(Debug, Clone, Copy)]
pub struct InitRecord {
    pub state: InitState,
    /// The thread running `<clinit>`. Only meaningful in [`InitState::Initializing`].
    pub initializer: Option<std::thread::ThreadId>,
}

#[derive(Clone, Debug)]
pub struct StaticField {
    pub name: String,
    pub descriptor: String,
    pub access_flags: u16,
    /// Index into [`ClassEntry::statics`]. A `long` or `double` takes two slots.
    pub slot: u16,
}

#[derive(Debug)]
pub struct MethodData {
    pub name: String,
    pub descriptor: String,
    pub parsed: bdj_classfile::MethodDescriptor,
    pub access_flags: u16,
    pub is_native: bool,
    /// `None` for a native or abstract method.
    pub code: Option<Arc<CodeData>>,
    pub(crate) translation: crate::fast::Translation,
}

impl MethodData {
    pub(crate) fn is(&self, flags: u16) -> bool {
        self.access_flags & flags != 0
    }
}

#[derive(Debug)]
pub struct CodeData {
    pub bytes: Arc<Vec<u8>>,
    pub max_locals: u16,
    pub max_stack: u16,
    pub exception_table: Vec<bdj_classfile::ExceptionHandler>,
}

/// A class loader's identity. Each application has its own scope. Lookups go on to the parent
/// scope, up to the root.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct ScopeId(pub u32);

impl ScopeId {
    /// The scope of the platform's own classes.
    pub const ROOT: ScopeId = ScopeId(0);
}

/// The classes by name, then by scope. In this order a lookup needs no allocated key.
pub type ClassTable = HashMap<String, HashMap<ScopeId, Arc<ClassEntry>>>;

pub struct ClassEntry {
    pub name: String,
    /// The scope defining the class, in which its supertypes are resolved. Set before the entry is
    /// shared.
    pub scope: ScopeId,
    /// The id of the class in the machine's registry. Zero until first needed.
    pub class_id: AtomicU32,
    pub major_version: u16,
    pub cf: ClassFile,
    /// `None` for `java/lang/Object`.
    pub super_name: Option<String>,
    pub interface_names: Vec<String>,
    pub interface_class_indices: Vec<u16>,
    pub is_interface: bool,
    pub is_abstract: bool,
    pub init_state: Mutex<InitRecord>,
    pub statics: Statics,
    pub static_fields: Vec<StaticField>,
    pub methods: Vec<Arc<MethodData>>,
    /// `None` until first needed, see [`crate::objects`].
    pub layout: Mutex<Option<Arc<crate::objects::InstanceLayout>>>,
    /// `None` until first needed, see [`crate::objects`].
    pub vtable: Mutex<Option<Arc<crate::objects::VTable>>>,
}

impl core::fmt::Debug for ClassEntry {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ClassEntry")
            .field("name", &self.name)
            .field("major_version", &self.major_version)
            .field("init_state", &*self.init_state.lock().unwrap())
            .finish()
    }
}

/// Parse, link and verify a class. The scope is still to be set.
pub fn load_and_link_bytes(bytes: &[u8]) -> Result<ClassEntry, JavaFault> {
    let cf = bdj_classfile::parse(bytes)
        .map_err(|e| JavaFault::ClassFormatError { reason: format!("{e}") })?;
    let entry = link_class(cf)?;
    crate::verify::verify_class(&entry)?;
    Ok(entry)
}

pub fn link_class(cf: ClassFile) -> Result<ClassEntry, JavaFault> {
    let name = cf
        .this_class_name()
        .map(str::to_string)
        .ok_or_else(|| JavaFault::ClassFormatError {
            reason: "this_class does not name a Utf8 constant".into(),
        })?;

    let mut super_name = None;
    if let Some(idx) = u16_checked(cf.super_class()) {
        if let Some(n) = cf.constant_pool().class_name(idx) {
            super_name = Some(n.to_string());
        }
    }

    let mut interface_names = Vec::new();
    let mut interface_class_indices = Vec::new();
    for &idx in cf.interfaces() {
        interface_class_indices.push(idx);
        match cf.constant_pool().class_name(idx) {
            Some(n) => interface_names.push(n.to_string()),
            None => {
                return Err(JavaFault::ClassFormatError {
                    reason: format!("interface index {idx} is not a Class constant"),
                })
            }
        }
    }

    // Only the class's own fields. Inherited ones live in the superclass.
    let mut static_fields = Vec::new();
    let mut statics = Vec::new();
    for field in cf.fields() {
        if field.access_flags() & bdj_classfile::AccessFlags::STATIC == 0 {
            continue;
        }
        let field_name = cf
            .constant_pool()
            .utf8(field.name_index())
            .ok_or_else(|| JavaFault::ClassFormatError {
                reason: "field name is not Utf8".into(),
            })?
            .to_string();
        let descriptor = {
            let mut s = String::new();
            field.field_type().to_descriptor(&mut s);
            s
        };
        let slot = statics.len() as u16;
        let default = match constant_value(&cf, field) {
            Some(v) => v,
            None => Value::zero_for(field.field_type()),
        };
        let slots = usize::from(field.field_type().stack_slots());
        statics.push(default);
        if slots == 2 {
            statics.push(Value::SlotHole);
        }
        static_fields.push(StaticField {
            name: field_name,
            descriptor,
            access_flags: field.access_flags(),
            slot,
        });
    }

    let mut methods = Vec::new();
    for m in cf.methods() {
        let mname = cf
            .constant_pool()
            .utf8(m.name_index())
            .ok_or_else(|| JavaFault::ClassFormatError {
                reason: "method name is not Utf8".into(),
            })?
            .to_string();
        let descriptor = {
            let mut d = String::from("(");
            for p in m.method_descriptor().params() {
                p.to_descriptor(&mut d);
            }
            d.push(')');
            m.method_descriptor().ret().to_descriptor(&mut d);
            d
        };
        let code = m.attributes().iter().find_map(|a| match a.value() {
            AttributeValue::Code(code) => Some(Arc::new(CodeData {
                bytes: Arc::new(code.code().to_vec()),
                max_locals: code.max_locals(),
                max_stack: code.max_stack(),
                exception_table: code.exception_table().to_vec(),
            })),
            _ => None,
        });
        methods.push(Arc::new(MethodData {
            name: mname,
            descriptor,
            parsed: m.method_descriptor().clone(),
            access_flags: m.access_flags(),
            is_native: m.access_flags() & bdj_classfile::AccessFlags::NATIVE != 0,
            code,
            translation: Default::default(),
        }));
    }

    Ok(ClassEntry {
        name,
        scope: ScopeId::ROOT,
        class_id: AtomicU32::new(0),
        major_version: cf.major_version(),
        is_interface: cf.access_flags().is_interface(),
        is_abstract: cf
            .access_flags()
            .contains(bdj_classfile::AccessFlags::ABSTRACT),
        cf,
        super_name,
        interface_names,
        interface_class_indices,
        init_state: Mutex::new(InitRecord {
            state: InitState::Loaded,
            initializer: None,
        }),
        statics: Statics::new(&statics),
        static_fields,
        methods,
        layout: Mutex::new(None),
        vtable: Mutex::new(None),
    })
}

fn u16_checked(v: u16) -> Option<u16> {
    if v == 0 {
        None
    } else {
        Some(v)
    }
}

fn constant_value(cf: &ClassFile, field: &bdj_classfile::FieldInfo) -> Option<Value> {
    for attr in field.attributes() {
        if let AttributeValue::ConstantValue { value_index } = attr.value() {
            let c = cf.constant_pool().slot(*value_index)?;
            return Some(match c {
                bdj_classfile::Constant::Integer(i) => Value::Int(*i),
                bdj_classfile::Constant::Long(l) => Value::Long(*l),
                bdj_classfile::Constant::Float(f) => Value::Float(*f),
                bdj_classfile::Constant::Double(d) => Value::Double(*d),
                // Set when the class is initialized (see `string_constants`).
                bdj_classfile::Constant::String { .. } => Value::Ref(JRef::NULL),
                // Malformed. The field keeps its default value.
                _ => return None,
            });
        }
    }
    None
}

/// The static fields a class starts with a String constant in: slot and text.
pub(crate) fn string_constants(entry: &ClassEntry) -> Vec<(usize, Vec<u16>)> {
    let pool = entry.cf.constant_pool();
    let statics = entry.cf.fields().iter().filter(|f| f.access_flags() & AccessFlags::STATIC != 0);
    let mut out = Vec::new();
    for (field, laid) in statics.zip(&entry.static_fields) {
        for attr in field.attributes() {
            let AttributeValue::ConstantValue { value_index } = attr.value() else { continue };
            let Some(Constant::String { string_index }) = pool.slot(*value_index) else { continue };
            out.extend(pool.utf16(*string_index).map(|text| (usize::from(laid.slot), text)));
        }
    }
    out
}

pub(crate) enum DeclaredField {
    Static(StaticField),
    Instance,
}

pub(crate) fn find_declared_field(entry: &ClassEntry, name: &str, descriptor: &str) -> Option<DeclaredField> {
    if let Some(f) = entry.static_fields.iter().find(|f| f.name == name && f.descriptor == descriptor) {
        return Some(DeclaredField::Static(f.clone()));
    }
    let pool = entry.cf.constant_pool();
    let found = entry.cf.fields().iter().any(|f| {
        let mut own = String::new();
        f.access_flags() & AccessFlags::STATIC == 0 && pool.utf8(f.name_index()) == Some(name) && {
            f.field_type().to_descriptor(&mut own);
            own == descriptor
        }
    });
    found.then_some(DeclaredField::Instance)
}

pub fn find_declared_method<'a>(entry: &'a ClassEntry, name: &str, descriptor: &str) -> Option<&'a Arc<MethodData>> {
    entry
        .methods
        .iter()
        .find(|m| m.name == name && m.descriptor == descriptor)
}

/// The class `name` as seen from `scope`: its own, else that of the nearest parent. Only finds
/// loaded classes.
pub(crate) fn scoped_lookup<'a>(
    classes: &'a ClassTable,
    parents: &'a HashMap<ScopeId, ScopeId>,
    scope: ScopeId,
    name: &str,
) -> Option<&'a Arc<ClassEntry>> {
    let mut cur = scope;
    let mut hops = 0usize;
    loop {
        if let Some(e) = classes.get(name).and_then(|m| m.get(&cur)) {
            return Some(e);
        }
        match parents.get(&cur) {
            Some(&p) if p != cur && hops < crate::interp::SCOPE_CHAIN_CAP => {
                cur = p;
                hops += 1;
            }
            _ => return None,
        }
    }
}

/// Resolve a method on a class (JVMS 5.4.3.3): the superclass chain first, then the interfaces. A
/// cyclic chain ends the search.
pub fn find_virtual_method(
    classes: &ClassTable,
    parents: &HashMap<ScopeId, ScopeId>,
    entry: &Arc<ClassEntry>,
    name: &str,
    descriptor: &str,
) -> Option<(Arc<ClassEntry>, Arc<MethodData>)> {
    let mut cur = Arc::clone(entry);
    let mut visited: Vec<*const ClassEntry> = vec![Arc::as_ptr(&cur)];
    loop {
        if let Some(m) = find_declared_method(&cur, name, descriptor) {
            return Some((Arc::clone(&cur), Arc::clone(m)));
        }
        let next = cur.super_name.as_deref().and_then(|name| scoped_lookup(classes, parents, cur.scope, name));
        let Some(next) = next.filter(|next| !visited.contains(&Arc::as_ptr(next))) else { break };
        visited.push(Arc::as_ptr(next));
        cur = Arc::clone(next);
    }
    find_superinterface_method(classes, parents, entry, name, descriptor)
}

/// The method a class inherits from its interfaces (JVMS 5.4.3.3): the one of the most specific ones
/// that has code, else any.
fn find_superinterface_method(
    classes: &ClassTable,
    parents: &HashMap<ScopeId, ScopeId>,
    class: &Arc<ClassEntry>,
    name: &str,
    descriptor: &str,
) -> Option<(Arc<ClassEntry>, Arc<MethodData>)> {
    let found = most_specific_methods(classes, parents, class, name, descriptor);
    let mut with_code = found.iter().filter(|(_, m)| !m.is(AccessFlags::ABSTRACT));
    match (with_code.next(), with_code.next()) {
        (Some(only), None) => Some(only.clone()),
        _ => found.first().cloned(),
    }
}

/// The maximally-specific superinterface methods of `class` (JVMS 5.4.3.3): what its superinterfaces
/// declare, static and private methods apart, without those another of them overrides.
pub(crate) fn most_specific_methods(
    classes: &ClassTable,
    parents: &HashMap<ScopeId, ScopeId>,
    class: &Arc<ClassEntry>,
    name: &str,
    descriptor: &str,
) -> Vec<(Arc<ClassEntry>, Arc<MethodData>)> {
    let declared = |i: &&&Arc<ClassEntry>| {
        i.is_interface
            && find_declared_method(i, name, descriptor)
                .is_some_and(|m| !m.is(AccessFlags::STATIC | AccessFlags::PRIVATE))
    };
    let all = supertypes(classes, parents, class);
    let declaring: Vec<&Arc<ClassEntry>> = all.iter().skip(1).filter(declared).copied().collect();
    let overridden = |i: &Arc<ClassEntry>| {
        declaring.iter().any(|other| {
            !Arc::ptr_eq(other, i) && supertypes(classes, parents, other).iter().any(|s| Arc::ptr_eq(s, i))
        })
    };
    let specific = declaring.iter().filter(|i| declaring.len() == 1 || !overridden(i));
    specific
        .filter_map(|i| Some((Arc::clone(i), Arc::clone(find_declared_method(i, name, descriptor)?))))
        .collect()
}

/// `class`, then every class and interface above it. Iterative, as a hostile hierarchy may be deep or
/// cyclic.
fn supertypes<'a>(
    classes: &'a ClassTable,
    parents: &'a HashMap<ScopeId, ScopeId>,
    class: &'a Arc<ClassEntry>,
) -> Vec<&'a Arc<ClassEntry>> {
    let mut found = vec![class];
    let mut i = 0;
    while let Some(&cur) = found.get(i) {
        i += 1;
        for name in cur.super_name.iter().chain(&cur.interface_names) {
            let next = scoped_lookup(classes, parents, cur.scope, name);
            found.extend(next.filter(|next| !found.iter().any(|f| Arc::ptr_eq(f, next))));
        }
    }
    found
}

/// Resolve a method on an interface and its superinterfaces (JVMS 5.4.3.4).
pub fn find_interface_method(
    classes: &ClassTable,
    parents: &HashMap<ScopeId, ScopeId>,
    iface: &Arc<ClassEntry>,
    name: &str,
    descriptor: &str,
) -> Option<(Arc<ClassEntry>, Arc<MethodData>)> {
    match find_declared_method(iface, name, descriptor) {
        Some(m) => Some((Arc::clone(iface), Arc::clone(m))),
        None => find_superinterface_method(classes, parents, iface, name, descriptor),
    }
}

pub fn parse_type(descriptor: &str) -> Option<Type> {
    Type::parse(descriptor).ok()
}