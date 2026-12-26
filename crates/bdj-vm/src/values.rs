//! What locals and the operand stack hold: a JVM value, or one of two markers of the interpreter's
//! own.

use bdj_classfile::Type;

use crate::mem::JRef;

#[derive(Clone, Debug)]
pub enum Value {
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    /// [`JRef::NULL`] is `null`.
    Ref(JRef),
    /// The second slot of a `long` or `double` local. Never on the operand stack.
    SlotHole,
    /// The return address `jsr` pushes. A variant of its own, so that the collector never takes it
    /// for a reference.
    ReturnAddr(u16),
}

impl Value {
    /// Whether this value takes two slots (JVMS category 2).
    pub fn is_category2(&self) -> bool {
        matches!(self, Value::Long(_) | Value::Double(_))
    }

    /// The zero or null value of a type.
    pub fn zero_for(ty: &Type) -> Value {
        match ty {
            Type::Int | Type::Short | Type::Byte | Type::Char | Type::Boolean => Value::Int(0),
            Type::Long => Value::Long(0),
            Type::Float => Value::Float(0.0),
            Type::Double => Value::Double(0.0),
            _ => Value::Ref(JRef::NULL),
        }
    }
}

/// References are equal when they are the same object, as an object has one handle (see
/// `MemoryCore::globalize` for the exception). `NaN` is not equal to itself.
impl PartialEq for Value {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => a == b,
            (Value::Long(a), Value::Long(b)) => a == b,
            (Value::Float(a), Value::Float(b)) => a == b,
            (Value::Double(a), Value::Double(b)) => a == b,
            (Value::Ref(a), Value::Ref(b)) => a == b,
            (Value::SlotHole, Value::SlotHole) => true,
            (Value::ReturnAddr(a), Value::ReturnAddr(b)) => a == b,
            _ => false,
        }
    }
}