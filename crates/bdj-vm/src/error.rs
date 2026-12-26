//! The errors of the VM. A [`Trap`] means broken bytecode or a bug in the VM and ends execution. A
//! [`JavaFault`] is an exception raised by the VM or a native, which Java code can catch.


use core::fmt;

use crate::mem::JRef;
use crate::values::Value;

pub type Result<T> = core::result::Result<T, VmError>;

#[derive(Debug, Clone, PartialEq)]
pub enum VmError {
    Trap(Trap),
    /// A fault raised by the VM or a native that nothing caught, or a class that failed to load.
    /// There is no exception object and no stack trace.
    Java(JavaFault),
    /// An exception object thrown by Java code that nothing caught. The machine stays usable.
    Thrown(Thrown),
}

impl From<Trap> for VmError {
    fn from(t: Trap) -> Self {
        VmError::Trap(t)
    }
}

impl From<JavaFault> for VmError {
    fn from(j: JavaFault) -> Self {
        match j {
            JavaFault::Thrown(t) => VmError::Thrown(*t),
            j => VmError::Java(j),
        }
    }
}

impl From<VmError> for JavaFault {
    fn from(e: VmError) -> Self {
        match e {
            VmError::Java(f) => f,
            VmError::Thrown(t) => JavaFault::Thrown(Box::new(t)),
            VmError::Trap(t) => JavaFault::IncompatibleClassChangeError { what: t.to_string() },
        }
    }
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VmError::Trap(t) => write!(f, "vm trap: {t}"),
            VmError::Java(j) => write!(f, "java fault: {j}"),
            VmError::Thrown(t) => write!(f, "uncaught {}", t.class_name),
        }
    }
}

/// One frame of an uncaught exception's stack trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackElement {
    pub class: String,
    pub method: String,
    /// Bytecode offset of the throwing instruction, or of the call in an outer frame.
    pub bci: usize,
}

/// An exception object on its way out of the frames.
#[derive(Debug, Clone)]
pub struct Thrown {
    pub class_name: String,
    /// Always present when thrown by `athrow`. Without it, a handler gets a new instance of the
    /// class.
    pub obj: Option<JRef>,
    /// The frames left by the exception, innermost first. Empty until it leaves the outermost call.
    pub trace: Vec<StackElement>,
}

impl Thrown {
    /// The class name without its package and enclosing classes.
    pub fn simple_name(&self) -> &str {
        let after_pkg = match self.class_name.rfind('/') {
            Some(i) => &self.class_name[i + 1..],
            None => &self.class_name,
        };
        match after_pkg.rfind('$') {
            Some(i) => &after_pkg[i + 1..],
            None => after_pkg,
        }
    }
}

// The object is not compared.
impl PartialEq for Thrown {
    fn eq(&self, other: &Self) -> bool {
        self.class_name == other.class_name && self.trace == other.trace
    }
}

impl Eq for Thrown {}

impl std::error::Error for VmError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trap {
    /// An instruction popped more than the operand stack held.
    StackUnderflow {
        pc: usize,
    },
    /// A single method's operand stack grew past the hard cap. Endless recursion is
    /// [`JavaFault::StackOverflowError`].
    OperandStackOverflow {
        pc: usize,
    },
    /// A jump left the code, for example through a bad switch table.
    PcOutOfBounds {
        pc: usize,
    },
    InvalidOpcode {
        pc: usize,
        opcode: u8,
    },
    TruncatedInstruction {
        pc: usize,
        opcode: u8,
    },
    LocalIndexOutOfBounds {
        index: u16,
    },
    /// An access to the second slot of a `long` or `double` local.
    LocalSlotHole {
        index: u16,
    },
    StackTypeMismatch {
        pc: usize,
        expected: &'static str,
        got: &'static str,
    },
    /// A switch table that cannot be valid, or a `multianewarray` with no dimensions.
    BadSwitchTable {
        pc: usize,
        reason: &'static str,
    },
    /// The step limit set by the host ran out.
    StepBudgetExhausted,
}

impl fmt::Display for Trap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trap::StackUnderflow { pc } => write!(f, "operand stack underflow at pc {pc}"),
            Trap::OperandStackOverflow { pc } => {
                write!(f, "operand stack overflow at pc {pc}")
            }
            Trap::PcOutOfBounds { pc } => write!(f, "pc {pc} outside code array"),
            Trap::InvalidOpcode { pc, opcode } => {
                write!(f, "unassigned opcode {opcode:#04x} at pc {pc}")
            }
            Trap::TruncatedInstruction { pc, opcode } => {
                write!(f, "truncated instruction {opcode:#04x} at pc {pc}")
            }
            Trap::LocalIndexOutOfBounds { index } => {
                write!(f, "local variable index {index} outside frame")
            }
            Trap::LocalSlotHole { index } => {
                write!(f, "access to slot-pair hole at local index {index}")
            }
            Trap::StackTypeMismatch { pc, expected, got } => {
                write!(f, "pc {pc}: expected {expected} on stack, found {got}")
            }
            Trap::BadSwitchTable { pc, reason } => {
                write!(f, "malformed switch table at pc {pc}: {reason}")
            }
            Trap::StepBudgetExhausted => write!(f, "step budget exhausted"),
        }
    }
}

/// A Java exception raised by the VM or a native. `what` is the exception's message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JavaFault {
    /// An exception object: thrown by Java code a native called, or by the native itself. It stays
    /// reachable until the native that received it returns.
    Thrown(Box<Thrown>),
    NullPointerException,
    /// Integer division by zero.
    ArithmeticByZero,
    ArrayIndexOutOfBounds {
        index: i32,
        length: i32,
    },
    /// A single index out of range, as in `charAt`.
    StringIndexOutOfBounds {
        index: i32,
        length: i32,
    },
    /// A range out of bounds, as in `substring`.
    StringIndexOutOfBoundsRange {
        begin: i32,
        /// The string length for `substring(begin)`.
        end: i32,
        length: i32,
    },
    /// A bad range given to a `String` constructor. The JDK prints the end as an unevaluated sum,
    /// `Range [1, 1 + 5)`.
    StringIndexOutOfBoundsCtorRange {
        offset: i32,
        count: i32,
        length: i32,
    },
    NegativeArraySize {
        size: i32,
    },
    ArrayStoreException,
    ClassCastException {
        from: Option<String>,
        to: String,
    },
    IllegalArgumentException {
        what: String,
    },
    IllegalStateException {
        what: String,
    },
    NumberFormatException {
        what: String,
    },
    /// Overflow in `Math.addExact` and the like.
    ArithmeticOverflow {
        what: String,
    },
    /// A bounds violation in `System.arraycopy`, whose message is a sentence.
    ArrayCopyOutOfBounds {
        what: String,
    },
    /// An element type violation in `System.arraycopy`, which has a message.
    ArrayStoreMessage {
        what: String,
    },
    SecurityException {
        what: String,
    },
    StackOverflowError,
    OutOfMemory {
        what: &'static str,
    },
    NoSuchMethodError {
        owner: String,
        name: String,
        descriptor: String,
    },
    NoSuchFieldError {
        owner: String,
        name: String,
        descriptor: String,
    },
    IllegalAccessError {
        member: String,
    },
    IncompatibleClassChangeError {
        what: String,
    },
    AbstractMethodError {
        method: String,
    },
    InstantiationError {
        what: String,
    },
    InstantiationException,
    UnsatisfiedLinkError {
        method: String,
    },
    NoClassDefFoundError {
        name: String,
    },
    ClassCircularityError {
        name: String,
    },
    ClassFormatError {
        reason: String,
    },
    VerifyError {
        reason: String,
    },
    /// Empty `what` means no message, here and in the other faults that [`JavaFault::java_message`]
    /// checks for it.
    ConcurrentModification {
        what: String,
    },
    NoSuchElement {
        what: String,
    },
    /// The collections' `IndexOutOfBoundsException`, whose message differs between classes and
    /// methods.
    IndexOutOfBoundsMessage {
        what: String,
    },
    UnsupportedOperation {
        what: String,
    },
    IOException {
        what: String,
    },
    FileNotFound {
        what: String,
    },
    UtfDataFormat {
        what: String,
    },
    Eof {
        what: String,
    },
    InterruptedException,
    IllegalThreadStateException {
        what: String,
    },
    IllegalMonitorState {
        what: String,
    },
    /// Something the VM cannot do. Java code cannot catch it.
    Unsupported {
        what: &'static str,
    },
}

impl fmt::Display for JavaFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JavaFault::Thrown(t) => write!(f, "{}", t.class_name),
            JavaFault::NullPointerException => write!(f, "NullPointerException"),
            JavaFault::ArithmeticByZero => write!(f, "ArithmeticException: / by zero"),
            JavaFault::ArrayIndexOutOfBounds { index, length } => {
                write!(f, "ArrayIndexOutOfBounds: {index} out of bounds for length {length}")
            }
            JavaFault::StringIndexOutOfBounds { index, length } => {
                write!(
                    f,
                    "StringIndexOutOfBoundsException: Index {index} out of bounds for length {length}"
                )
            }
            JavaFault::StringIndexOutOfBoundsRange { begin, end, length } => {
                write!(
                    f,
                    "StringIndexOutOfBoundsException: Range [{begin}, {end}) out of bounds for length {length}"
                )
            }
            JavaFault::StringIndexOutOfBoundsCtorRange { offset, count, length } => {
                write!(
                    f,
                    "StringIndexOutOfBoundsException: Range [{offset}, {offset} + {count}) out of bounds for length {length}"
                )
            }
            JavaFault::NegativeArraySize { size } => {
                write!(f, "NegativeArraySizeException: {size}")
            }
            JavaFault::ArrayStoreException => write!(f, "ArrayStoreException"),
            JavaFault::ClassCastException { from, to } => match from {
                Some(from) => write!(f, "ClassCastException: {from} cannot be cast to {to}"),
                None => write!(f, "ClassCastException: cannot be cast to {to}"),
            },
            JavaFault::IllegalArgumentException { what } => {
                write!(f, "IllegalArgumentException: {what}")
            }
            JavaFault::IllegalStateException { what } => {
                write!(f, "IllegalStateException: {what}")
            }
            JavaFault::NumberFormatException { what } => {
                write!(f, "NumberFormatException: {what}")
            }
            JavaFault::ArithmeticOverflow { what } => write!(f, "ArithmeticException: {what}"),
            JavaFault::ArrayCopyOutOfBounds { what } => {
                write!(f, "ArrayIndexOutOfBoundsException: {what}")
            }
            JavaFault::ArrayStoreMessage { what } => write!(f, "ArrayStoreException: {what}"),
            JavaFault::SecurityException { what } => write!(f, "SecurityException: {what}"),
            JavaFault::InterruptedException => write!(f, "InterruptedException"),
            JavaFault::IllegalThreadStateException { what } if what.is_empty() => {
                write!(f, "IllegalThreadStateException")
            }
            JavaFault::IllegalThreadStateException { what } => {
                write!(f, "IllegalThreadStateException: {what}")
            }
            JavaFault::IllegalMonitorState { what } if what.is_empty() => {
                write!(f, "IllegalMonitorStateException")
            }
            JavaFault::IllegalMonitorState { what } => {
                write!(f, "IllegalMonitorStateException: {what}")
            }
            JavaFault::ConcurrentModification { what } if what.is_empty() => {
                write!(f, "ConcurrentModificationException")
            }
            JavaFault::ConcurrentModification { what } => {
                write!(f, "ConcurrentModificationException: {what}")
            }
            JavaFault::NoSuchElement { what } if what.is_empty() => {
                write!(f, "NoSuchElementException")
            }
            JavaFault::NoSuchElement { what } => write!(f, "NoSuchElementException: {what}"),
            JavaFault::IndexOutOfBoundsMessage { what } => {
                write!(f, "IndexOutOfBoundsException: {what}")
            }
            JavaFault::UnsupportedOperation { what } if what.is_empty() => {
                write!(f, "UnsupportedOperationException")
            }
            JavaFault::UnsupportedOperation { what } => {
                write!(f, "UnsupportedOperationException: {what}")
            }
            JavaFault::IOException { what } if what.is_empty() => write!(f, "IOException"),
            JavaFault::IOException { what } => write!(f, "IOException: {what}"),
            JavaFault::FileNotFound { what } if what.is_empty() => {
                write!(f, "FileNotFoundException")
            }
            JavaFault::FileNotFound { what } => write!(f, "FileNotFoundException: {what}"),
            JavaFault::UtfDataFormat { what } if what.is_empty() => {
                write!(f, "UTFDataFormatException")
            }
            JavaFault::UtfDataFormat { what } => write!(f, "UTFDataFormatException: {what}"),
            JavaFault::Eof { what } if what.is_empty() => write!(f, "EOFException"),
            JavaFault::Eof { what } => write!(f, "EOFException: {what}"),
            JavaFault::StackOverflowError => write!(f, "StackOverflowError"),
            JavaFault::OutOfMemory { what } => write!(f, "OutOfMemoryError: {what}"),
            JavaFault::NoSuchMethodError { owner, name, descriptor } => {
                write!(f, "NoSuchMethodError: {owner}.{name}{descriptor}")
            }
            JavaFault::NoSuchFieldError { owner, name, descriptor } => {
                write!(f, "NoSuchFieldError: {owner}.{name} {descriptor}")
            }
            JavaFault::IllegalAccessError { member } => {
                write!(f, "IllegalAccessError: {member}")
            }
            JavaFault::IncompatibleClassChangeError { what } => {
                write!(f, "IncompatibleClassChangeError: {what}")
            }
            JavaFault::AbstractMethodError { method } => {
                write!(f, "AbstractMethodError: {method}")
            }
            JavaFault::InstantiationError { what } => {
                write!(f, "InstantiationError: {what}")
            }
            JavaFault::InstantiationException => write!(f, "InstantiationException"),
            JavaFault::UnsatisfiedLinkError { method } => {
                write!(f, "UnsatisfiedLinkError: {method}")
            }
            JavaFault::NoClassDefFoundError { name } => {
                write!(f, "NoClassDefFoundError: {name}")
            }
            JavaFault::ClassCircularityError { name } => write!(f, "ClassCircularityError: {name}"),
            JavaFault::ClassFormatError { reason } => {
                write!(f, "ClassFormatError: {reason}")
            }
            JavaFault::VerifyError { reason } => write!(f, "VerifyError: {reason}"),
            JavaFault::Unsupported { what } => write!(f, "unsupported in this phase: {what}"),
        }
    }
}

impl std::error::Error for JavaFault {}

impl JavaFault {
    /// The exception class of this fault. `None` only for [`JavaFault::Unsupported`], which is not
    /// a Java exception.
    pub fn java_class(&self) -> Option<&str> {
        Some(match self {
            JavaFault::Thrown(t) => &t.class_name,
            JavaFault::NullPointerException => "java/lang/NullPointerException",
            JavaFault::ArithmeticByZero => "java/lang/ArithmeticException",
            JavaFault::ArrayIndexOutOfBounds { .. } => {
                "java/lang/ArrayIndexOutOfBoundsException"
            }
            JavaFault::StringIndexOutOfBounds { .. } => {
                "java/lang/StringIndexOutOfBoundsException"
            }
            JavaFault::StringIndexOutOfBoundsRange { .. } => {
                "java/lang/StringIndexOutOfBoundsException"
            }
            JavaFault::StringIndexOutOfBoundsCtorRange { .. } => {
                "java/lang/StringIndexOutOfBoundsException"
            }
            JavaFault::NegativeArraySize { .. } => "java/lang/NegativeArraySizeException",
            JavaFault::ArrayStoreException => "java/lang/ArrayStoreException",
            JavaFault::ClassCastException { .. } => "java/lang/ClassCastException",
            JavaFault::IllegalArgumentException { .. } => "java/lang/IllegalArgumentException",
            JavaFault::IllegalStateException { .. } => "java/lang/IllegalStateException",
            JavaFault::NumberFormatException { .. } => "java/lang/NumberFormatException",
            JavaFault::ArithmeticOverflow { .. } => "java/lang/ArithmeticException",
            JavaFault::ArrayCopyOutOfBounds { .. } => {
                "java/lang/ArrayIndexOutOfBoundsException"
            }
            JavaFault::ArrayStoreMessage { .. } => "java/lang/ArrayStoreException",
            JavaFault::SecurityException { .. } => "java/lang/SecurityException",
            JavaFault::InterruptedException => "java/lang/InterruptedException",
            JavaFault::IllegalThreadStateException { .. } => {
                "java/lang/IllegalThreadStateException"
            }
            JavaFault::IllegalMonitorState { .. } => {
                "java/lang/IllegalMonitorStateException"
            }
            JavaFault::ConcurrentModification { .. } => {
                "java/util/ConcurrentModificationException"
            }
            JavaFault::NoSuchElement { .. } => "java/util/NoSuchElementException",
            JavaFault::IndexOutOfBoundsMessage { .. } => "java/lang/IndexOutOfBoundsException",
            JavaFault::UnsupportedOperation { .. } => "java/lang/UnsupportedOperationException",
            JavaFault::IOException { .. } => "java/io/IOException",
            JavaFault::FileNotFound { .. } => "java/io/FileNotFoundException",
            JavaFault::UtfDataFormat { .. } => "java/io/UTFDataFormatException",
            JavaFault::Eof { .. } => "java/io/EOFException",
            JavaFault::StackOverflowError => "java/lang/StackOverflowError",
            JavaFault::OutOfMemory { .. } => "java/lang/OutOfMemoryError",
            JavaFault::NoSuchMethodError { .. } => "java/lang/NoSuchMethodError",
            JavaFault::NoSuchFieldError { .. } => "java/lang/NoSuchFieldError",
            JavaFault::IllegalAccessError { .. } => "java/lang/IllegalAccessError",
            JavaFault::IncompatibleClassChangeError { .. } => {
                "java/lang/IncompatibleClassChangeError"
            }
            JavaFault::AbstractMethodError { .. } => "java/lang/AbstractMethodError",
            JavaFault::InstantiationError { .. } => "java/lang/InstantiationError",
            JavaFault::InstantiationException => "java/lang/InstantiationException",
            JavaFault::UnsatisfiedLinkError { .. } => "java/lang/UnsatisfiedLinkError",
            JavaFault::NoClassDefFoundError { .. } => "java/lang/NoClassDefFoundError",
            JavaFault::ClassCircularityError { .. } => "java/lang/ClassCircularityError",
            JavaFault::ClassFormatError { .. } => "java/lang/ClassFormatError",
            JavaFault::VerifyError { .. } => "java/lang/VerifyError",
            JavaFault::Unsupported { .. } => return None,
        })
    }

    /// The message of the Java exception, in the JDK's words where it has fixed ones. `None` means
    /// a null message. NullPointerException, ClassCastException and the plain ArrayStoreException
    /// have none here, unlike in the JDK, whose messages depend on the call site or the modules.
    pub fn java_message(&self) -> Option<String> {
        let message = match self {
            JavaFault::ArithmeticByZero => "/ by zero".to_string(),
            JavaFault::ArrayIndexOutOfBounds { index, length }
            | JavaFault::StringIndexOutOfBounds { index, length } => {
                format!("Index {index} out of bounds for length {length}")
            }
            JavaFault::StringIndexOutOfBoundsRange { begin, end, length } => {
                format!("Range [{begin}, {end}) out of bounds for length {length}")
            }
            JavaFault::StringIndexOutOfBoundsCtorRange { offset, count, length } => {
                format!("Range [{offset}, {offset} + {count}) out of bounds for length {length}")
            }
            JavaFault::NegativeArraySize { size } => size.to_string(),
            // An empty message stays one here.
            JavaFault::IllegalArgumentException { what }
            | JavaFault::NumberFormatException { what }
            | JavaFault::ArithmeticOverflow { what }
            | JavaFault::ArrayCopyOutOfBounds { what }
            | JavaFault::ArrayStoreMessage { what }
            | JavaFault::SecurityException { what } => return Some(what.clone()),
            JavaFault::IllegalThreadStateException { what }
            | JavaFault::IllegalMonitorState { what }
            | JavaFault::ConcurrentModification { what }
            | JavaFault::NoSuchElement { what }
            | JavaFault::IndexOutOfBoundsMessage { what }
            | JavaFault::UnsupportedOperation { what }
            | JavaFault::IllegalStateException { what }
            | JavaFault::IOException { what }
            | JavaFault::FileNotFound { what }
            | JavaFault::UtfDataFormat { what }
            | JavaFault::Eof { what }
            | JavaFault::IncompatibleClassChangeError { what } => what.clone(),
            JavaFault::OutOfMemory { what } => what.to_string(),
            // Not the JDK's words, but they tell what is missing.
            JavaFault::NoSuchMethodError { owner, name, descriptor } => format!("{owner}.{name}{descriptor}"),
            JavaFault::NoSuchFieldError { owner, name, descriptor } => format!("{owner}.{name}:{descriptor}"),
            JavaFault::NoClassDefFoundError { name } | JavaFault::ClassCircularityError { name } => name.clone(),
            JavaFault::IllegalAccessError { member } => member.clone(),
            JavaFault::AbstractMethodError { method } | JavaFault::UnsatisfiedLinkError { method } => method.clone(),
            JavaFault::InstantiationError { what } => what.replace('/', "."),
            JavaFault::ClassFormatError { reason } | JavaFault::VerifyError { reason } => reason.clone(),
            _ => return None,
        };
        (!message.is_empty()).then_some(message)
    }
}

impl Value {
    pub(crate) fn kind_name(&self) -> &'static str {
        match self {
            Value::Int(_) => "int",
            Value::Long(_) => "long",
            Value::Float(_) => "float",
            Value::Double(_) => "double",
            Value::Ref(_) => "reference",
            Value::SlotHole => "slot-pair hole",
            Value::ReturnAddr(_) => "jsr return address",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::JavaFault;

    #[test]
    fn linkage_errors_say_what_is_wrong() {
        let text = || "a/B".to_string();
        for (fault, message) in [
            (JavaFault::UnsatisfiedLinkError { method: text() }, "a/B"),
            (JavaFault::InstantiationError { what: text() }, "a.B"),
            (JavaFault::ClassFormatError { reason: text() }, "a/B"),
            (JavaFault::VerifyError { reason: text() }, "a/B"),
            (JavaFault::OutOfMemory { what: "Java heap space" }, "Java heap space"),
        ] {
            assert_eq!(fault.java_message().as_deref(), Some(message), "{fault:?}");
        }
    }

    #[test]
    fn empty_what_maps_to_none_message() {
        assert_eq!(
            JavaFault::IndexOutOfBoundsMessage { what: String::new() }.java_message(),
            None
        );
        assert_eq!(
            JavaFault::ConcurrentModification { what: String::new() }.java_message(),
            None
        );
        assert_eq!(
            JavaFault::UnsupportedOperation { what: String::new() }.java_message(),
            None
        );
        assert_eq!(
            JavaFault::NoSuchElement { what: String::new() }.java_message(),
            None
        );
        assert_eq!(
            JavaFault::IllegalStateException { what: String::new() }.java_message(),
            None
        );
        assert_eq!(
            JavaFault::IndexOutOfBoundsMessage { what: "boom".to_string() }.java_message(),
            Some("boom".to_string())
        );
        assert_eq!(
            JavaFault::IllegalStateException { what: "boom".to_string() }.java_message(),
            Some("boom".to_string())
        );
        assert_eq!(
            JavaFault::IllegalMonitorState { what: String::new() }.java_message(),
            None
        );
        assert_eq!(
            JavaFault::IllegalMonitorState { what: "boom".to_string() }.java_message(),
            Some("boom".to_string())
        );
        assert_eq!(
            JavaFault::IOException { what: String::new() }.java_message(),
            None
        );
        assert_eq!(
            JavaFault::FileNotFound { what: String::new() }.java_message(),
            None
        );
        assert_eq!(
            JavaFault::UtfDataFormat { what: String::new() }.java_message(),
            None
        );
        assert_eq!(JavaFault::Eof { what: String::new() }.java_message(), None);
        assert_eq!(
            JavaFault::IOException { what: "Stream Closed".to_string() }.java_message(),
            Some("Stream Closed".to_string())
        );
        assert_eq!(
            JavaFault::FileNotFound { what: "/nope".to_string() }.java_message(),
            Some("/nope".to_string())
        );
    }
}
