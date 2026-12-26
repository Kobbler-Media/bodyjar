//! The parsed class file and its access flags.

use crate::attribute::{Attribute, FieldInfo, MethodInfo};
use crate::constant_pool::ConstantPool;
use crate::error::Result;
use crate::parse::parse_class;

/// Access flags of a class, field or method. The meaning of some bits depends on which one it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AccessFlags(u16);

impl AccessFlags {
    pub const PUBLIC: u16 = 0x0001;
    pub const PRIVATE: u16 = 0x0002;
    pub const PROTECTED: u16 = 0x0004;
    pub const STATIC: u16 = 0x0008;
    pub const FINAL: u16 = 0x0010;
    /// `ACC_SUPER` on classes.
    pub const SYNCHRONIZED: u16 = 0x0020;
    /// `ACC_BRIDGE` on methods.
    pub const VOLATILE: u16 = 0x0040;
    /// `ACC_VARARGS` on methods.
    pub const TRANSIENT: u16 = 0x0080;
    pub const NATIVE: u16 = 0x0100;
    pub const INTERFACE: u16 = 0x0200;
    pub const ABSTRACT: u16 = 0x0400;
    pub const STRICT: u16 = 0x0800;
    pub const SYNTHETIC: u16 = 0x1000;
    pub const ANNOTATION: u16 = 0x2000;
    pub const ENUM: u16 = 0x4000;

    pub fn new(bits: u16) -> Self {
        AccessFlags(bits)
    }

    pub fn bits(self) -> u16 {
        self.0
    }

    /// Whether all of the given bits are set.
    pub fn contains(self, bits: u16) -> bool {
        self.0 & bits == bits
    }

    pub fn is_interface(self) -> bool {
        self.contains(Self::INTERFACE)
    }

    pub fn is_annotation(self) -> bool {
        self.contains(Self::ANNOTATION)
    }

    pub fn is_enum(self) -> bool {
        self.contains(Self::ENUM)
    }
}

/// The oldest class file version accepted (Java 1.1).
pub const MIN_MAJOR_VERSION: u16 = 45;
/// The newest class file version accepted (Java 8).
pub const MAX_MAJOR_VERSION: u16 = 52;

/// A parsed Java `.class` file, made by [`crate::parse`]. Constant pool references are not checked,
/// so the accessors that resolve one return `Option`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassFile {
    minor_version: u16,
    major_version: u16,
    constant_pool: ConstantPool,
    access_flags: AccessFlags,
    this_class: u16,
    super_class: u16,
    interfaces: Vec<u16>,
    fields: Vec<FieldInfo>,
    methods: Vec<MethodInfo>,
    attributes: Vec<Attribute>,
}

impl ClassFile {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        minor_version: u16,
        major_version: u16,
        constant_pool: ConstantPool,
        access_flags: AccessFlags,
        this_class: u16,
        super_class: u16,
        interfaces: Vec<u16>,
        fields: Vec<FieldInfo>,
        methods: Vec<MethodInfo>,
        attributes: Vec<Attribute>,
    ) -> Self {
        ClassFile {
            minor_version,
            major_version,
            constant_pool,
            access_flags,
            this_class,
            super_class,
            interfaces,
            fields,
            methods,
            attributes,
        }
    }

    pub(crate) fn parse(bytes: &[u8]) -> Result<Self> {
        parse_class(bytes)
    }

    pub fn minor_version(&self) -> u16 {
        self.minor_version
    }

    /// The major version, 45 to 52.
    pub fn major_version(&self) -> u16 {
        self.major_version
    }

    pub fn constant_pool(&self) -> &ConstantPool {
        &self.constant_pool
    }

    pub fn access_flags(&self) -> AccessFlags {
        self.access_flags
    }

    /// Index of the `Class` constant for this class.
    pub fn this_class(&self) -> u16 {
        self.this_class
    }

    /// Index of the `Class` constant for the superclass, or 0 for `java/lang/Object`.
    pub fn super_class(&self) -> u16 {
        self.super_class
    }

    /// Indices of the `Class` constants for the implemented interfaces.
    pub fn interfaces(&self) -> &[u16] {
        &self.interfaces
    }

    pub fn fields(&self) -> &[FieldInfo] {
        &self.fields
    }

    pub fn methods(&self) -> &[MethodInfo] {
        &self.methods
    }

    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// This class's internal name, such as `a/b/C`.
    pub fn this_class_name(&self) -> Option<&str> {
        self.constant_pool.class_name(self.this_class)
    }

    pub fn super_class_name(&self) -> Option<&str> {
        self.constant_pool.class_name(self.super_class)
    }

    pub fn interface_names(&self) -> Vec<Option<&str>> {
        self.interfaces
            .iter()
            .map(|&i| self.constant_pool.class_name(i))
            .collect()
    }

    /// The first field with this name.
    pub fn field(&self, name: &str) -> Option<&FieldInfo> {
        self.fields.iter().find(|f| {
            self.constant_pool
                .utf8(f.name_index())
                .is_some_and(|n| n == name)
        })
    }

    pub fn method(&self, name: &str, descriptor: &str) -> Option<&MethodInfo> {
        self.methods.iter().find(|m| {
            self.constant_pool.utf8(m.name_index()).is_some_and(|n| n == name)
                && self
                    .constant_pool
                    .utf8(m.descriptor_index())
                    .is_some_and(|d| d == descriptor)
        })
    }
}