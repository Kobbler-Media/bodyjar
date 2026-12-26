use core::fmt;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The four magic bytes `CA FE BA BE` are missing.
    BadMagic,
    /// The major version is outside 45 to 52.
    UnsupportedVersion {
        minor: u16,
        major: u16,
    },
    Truncated {
        offset: usize,
        needed: usize,
    },
    InvalidConstantTag {
        offset: usize,
        tag: u8,
    },
    /// A `Utf8` constant is not valid modified UTF-8 (JVMS 4.4.7).
    InvalidUtf8 {
        index: u16,
    },
    InvalidDescriptor {
        descriptor: String,
        reason: &'static str,
    },
    InvalidStackMap {
        /// Offset within the attribute payload.
        offset: usize,
        reason: &'static str,
    },
    /// A count, index or range contradicts the rest of the class file.
    Structural {
        what: &'static str,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadMagic => write!(f, "bad magic: not a Java .class file"),
            Error::UnsupportedVersion { minor, major } => write!(
                f,
                "unsupported classfile version {}.{} (supported: 45..=52 per ADR-0001)",
                minor, major
            ),
            Error::Truncated { offset, needed } => write!(
                f,
                "unexpected end of file at offset {offset}: needed {needed} more byte(s)"
            ),
            Error::InvalidConstantTag { offset, tag } => {
                write!(f, "invalid constant pool tag {tag:#04x} at offset {offset}")
            }
            Error::InvalidUtf8 { index } => write!(f, "constant pool entry {index} is not valid UTF-8"),
            Error::InvalidDescriptor { descriptor, reason } => {
                write!(f, "invalid descriptor {descriptor:?}: {reason}")
            }
            Error::InvalidStackMap { offset, reason } => {
                write!(f, "malformed StackMapTable at offset {offset}: {reason}")
            }
            Error::Structural { what } => write!(f, "structural inconsistency in {what}"),
        }
    }
}

impl std::error::Error for Error {}