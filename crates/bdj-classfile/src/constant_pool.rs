use crate::descriptor::MemberDescriptor;
use crate::error::Result;

#[derive(Debug, Clone)]
pub enum Constant {
    Utf8(String),
    /// `CONSTANT_Utf8` with surrogates no Rust string can hold, as they have no partner.
    /// Only the text of a string is like that, never a name in use.
    Utf16(Vec<u16>),
    Integer(i32),
    Float(f32),
    /// Two slots.
    Long(i64),
    /// Two slots.
    Double(f64),
    Class {
        /// Index of the `Utf8` entry holding the internal name, such as `java/lang/String`.
        name_index: u16,
    },
    String {
        /// Index of the `Utf8` entry holding the string value.
        string_index: u16,
    },
    FieldRef {
        class_index: u16,
        name_and_type_index: u16,
    },
    MethodRef {
        class_index: u16,
        name_and_type_index: u16,
    },
    InterfaceMethodRef {
        class_index: u16,
        name_and_type_index: u16,
    },
    NameAndType {
        /// Index of the `Utf8` entry with the name.
        name_index: u16,
        /// Index of the `Utf8` entry with the descriptor.
        descriptor_index: u16,
    },
    MethodHandle {
        kind: MethodHandleKind,
        /// Index of the referenced `Fieldref` (kinds 1..=4), `Methodref`
        /// (kinds 5..=8) or `InterfaceMethodref` (kind 9).
        reference_index: u16,
    },
    MethodType {
        /// Index of the `Utf8` entry with the method descriptor.
        descriptor_index: u16,
    },
    /// Valid class files only have it from version 55.
    Dynamic {
        /// The first index of the entry. The class file format puts a `BootstrapMethods` index
        /// here.
        class_index: u16,
        /// Index of the `NameAndType` entry.
        name_and_type_index: u16,
    },
    InvokeDynamic {
        /// The first index of the entry. The class file format puts the `BootstrapMethods` index
        /// here.
        name_and_type_index: u16,
        /// The second index of the entry. The class file format puts the `NameAndType` index here.
        bootstrap_method_attr_index: u16,
    },
    /// Valid class files only have it from version 53.
    Module {
        /// Index of the `Utf8` entry with the module name.
        name_index: u16,
    },
    /// Valid class files only have it from version 53.
    Package {
        /// Index of the `Utf8` entry with the package name.
        name_index: u16,
    },
}

/// Method handle kinds (JVMS 4.4.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum MethodHandleKind {
    GetField = 1,
    GetStatic = 2,
    PutField = 3,
    PutStatic = 4,
    InvokeVirtual = 5,
    InvokeStatic = 6,
    InvokeSpecial = 7,
    /// `REF_newInvokeSpecial` (8): `new` + `invokespecial <init>`.
    NewInvokeSpecial = 8,
    InvokeInterface = 9,
}

impl MethodHandleKind {
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// The kind for a stored byte; `None` unless it is 1 to 9.
    pub fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            1 => MethodHandleKind::GetField,
            2 => MethodHandleKind::GetStatic,
            3 => MethodHandleKind::PutField,
            4 => MethodHandleKind::PutStatic,
            5 => MethodHandleKind::InvokeVirtual,
            6 => MethodHandleKind::InvokeStatic,
            7 => MethodHandleKind::InvokeSpecial,
            8 => MethodHandleKind::NewInvokeSpecial,
            9 => MethodHandleKind::InvokeInterface,
            _ => return None,
        })
    }
}

/// The constant pool. Indices start at 1, and a `Long` or `Double` is followed by an unused slot.
#[derive(Debug, Clone)]
pub struct ConstantPool {
    count: u16,
    entries: Vec<Option<Constant>>,
}

impl ConstantPool {
    pub(crate) fn new(count: u16, entries: Vec<Option<Constant>>) -> Self {
        ConstantPool { count, entries }
    }

    /// The declared `constant_pool_count`, one more than the number of slots.
    pub fn count(&self) -> u16 {
        self.count
    }

    /// The entry at `index`. `None` for index 0, past the end, and the unused slot after a `Long`
    /// or `Double`.
    pub fn slot(&self, index: u16) -> Option<&Constant> {
        self.entries.get(index.checked_sub(1)? as usize)?.as_ref()
    }

    pub fn utf8(&self, index: u16) -> Option<&str> {
        match self.slot(index) {
            Some(Constant::Utf8(s)) => Some(s),
            _ => None,
        }
    }

    /// The text at `index` as UTF-16, if that slot holds any.
    pub fn utf16(&self, index: u16) -> Option<Vec<u16>> {
        match self.slot(index)? {
            Constant::Utf8(s) => Some(s.encode_utf16().collect()),
            Constant::Utf16(units) => Some(units.clone()),
            _ => None,
        }
    }

    /// The internal name of the `Class` constant at `index`.
    pub fn class_name(&self, index: u16) -> Option<&str> {
        match self.slot(index) {
            Some(Constant::Class { name_index }) => self.utf8(*name_index),
            _ => None,
        }
    }

    pub fn name_and_type_name(&self, index: u16) -> Option<&str> {
        match self.slot(index) {
            Some(Constant::NameAndType { name_index, .. }) => self.utf8(*name_index),
            _ => None,
        }
    }

    pub fn name_and_type_descriptor(&self, index: u16) -> Option<&str> {
        match self.slot(index) {
            Some(Constant::NameAndType { descriptor_index, .. }) => self.utf8(*descriptor_index),
            _ => None,
        }
    }

    /// The parsed descriptor of the member that the constant at `index` refers to. `None` when it
    /// is not a member reference or its indices do not resolve.
    pub fn member_descriptor(&self, index: u16) -> Option<Result<MemberDescriptor>> {
        let nat_index = match self.slot(index)? {
            Constant::FieldRef { name_and_type_index, .. }
            | Constant::MethodRef { name_and_type_index, .. }
            | Constant::InterfaceMethodRef { name_and_type_index, .. }
            | Constant::Dynamic { name_and_type_index, .. }
            | Constant::InvokeDynamic { name_and_type_index, .. } => *name_and_type_index,
            _ => return None,
        };
        let desc = self.name_and_type_descriptor(nat_index)?;
        Some(MemberDescriptor::parse(desc))
    }

    /// The entries with their indices, without unused slots.
    pub fn iter(&self) -> impl Iterator<Item = (u16, &Constant)> {
        self.entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.as_ref().map(|c| (i as u16 + 1, c)))
    }
}

impl PartialEq for ConstantPool {
    fn eq(&self, other: &Self) -> bool {
        self.count == other.count && self.entries == other.entries
    }
}

impl Eq for ConstantPool {}

/// Floats are equal when their bits are, so NaN constants compare equal.
impl Eq for Constant {}

impl PartialEq for Constant {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Constant::Float(a), Constant::Float(b)) => a.to_bits() == b.to_bits(),
            (Constant::Double(a), Constant::Double(b)) => a.to_bits() == b.to_bits(),
            (Constant::Utf8(a), Constant::Utf8(b)) => a == b,
            (Constant::Utf16(a), Constant::Utf16(b)) => a == b,
            (Constant::Integer(a), Constant::Integer(b)) => a == b,
            (Constant::Long(a), Constant::Long(b)) => a == b,
            (
                Constant::Class { name_index: a },
                Constant::Class { name_index: b },
            ) => a == b,
            (
                Constant::String { string_index: a },
                Constant::String { string_index: b },
            ) => a == b,
            (
                Constant::FieldRef {
                    class_index: c1,
                    name_and_type_index: n1,
                },
                Constant::FieldRef {
                    class_index: c2,
                    name_and_type_index: n2,
                },
            ) => c1 == c2 && n1 == n2,
            (
                Constant::MethodRef {
                    class_index: c1,
                    name_and_type_index: n1,
                },
                Constant::MethodRef {
                    class_index: c2,
                    name_and_type_index: n2,
                },
            ) => c1 == c2 && n1 == n2,
            (
                Constant::InterfaceMethodRef {
                    class_index: c1,
                    name_and_type_index: n1,
                },
                Constant::InterfaceMethodRef {
                    class_index: c2,
                    name_and_type_index: n2,
                },
            ) => c1 == c2 && n1 == n2,
            (
                Constant::NameAndType {
                    name_index: a,
                    descriptor_index: b,
                },
                Constant::NameAndType {
                    name_index: c,
                    descriptor_index: d,
                },
            ) => a == c && b == d,
            (
                Constant::MethodHandle { kind: k1, reference_index: r1 },
                Constant::MethodHandle { kind: k2, reference_index: r2 },
            ) => k1 == k2 && r1 == r2,
            (
                Constant::MethodType { descriptor_index: a },
                Constant::MethodType { descriptor_index: b },
            ) => a == b,
            (
                Constant::Dynamic {
                    class_index: c1,
                    name_and_type_index: n1,
                },
                Constant::Dynamic {
                    class_index: c2,
                    name_and_type_index: n2,
                },
            ) => c1 == c2 && n1 == n2,
            (
                Constant::InvokeDynamic {
                    name_and_type_index: a,
                    bootstrap_method_attr_index: b,
                },
                Constant::InvokeDynamic {
                    name_and_type_index: c,
                    bootstrap_method_attr_index: d,
                },
            ) => a == c && b == d,
            (
                Constant::Module { name_index: a },
                Constant::Module { name_index: b },
            ) => a == b,
            (
                Constant::Package { name_index: a },
                Constant::Package { name_index: b },
            ) => a == b,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn method_handle_kind_roundtrip() {
        for v in 1u8..=9 {
            let k = MethodHandleKind::from_u8(v).unwrap();
            assert_eq!(k.as_u8(), v);
        }
        assert_eq!(MethodHandleKind::from_u8(0), None);
        assert_eq!(MethodHandleKind::from_u8(10), None);
        assert_eq!(MethodHandleKind::from_u8(5), Some(MethodHandleKind::InvokeVirtual));
        assert_eq!(MethodHandleKind::from_u8(6), Some(MethodHandleKind::InvokeStatic));
        assert_eq!(MethodHandleKind::from_u8(7), Some(MethodHandleKind::InvokeSpecial));
        assert_eq!(MethodHandleKind::from_u8(8), Some(MethodHandleKind::NewInvokeSpecial));
        assert_eq!(MethodHandleKind::from_u8(9), Some(MethodHandleKind::InvokeInterface));
    }

    #[test]
    fn two_slot_hole_lookup() {
        let pool = ConstantPool::new(
            4,
            vec![
                Some(Constant::Long(0x0102_0304_0506_0708)),
                None,
                Some(Constant::Utf8("x".to_string())),
            ],
        );
        assert!(matches!(pool.slot(1), Some(Constant::Long(_))));
        assert_eq!(pool.slot(2), None, "second slot of a two-slot entry is a hole");
        assert!(pool.utf8(2).is_none(), "hole lookups must not resolve");
        assert_eq!(pool.utf8(3), Some("x"));
        assert_eq!(pool.slot(0), None, "index 0 does not exist");
        assert_eq!(pool.slot(4), None, "out-of-range index");
    }
}