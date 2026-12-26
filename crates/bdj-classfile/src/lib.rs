//! Parser and writer for Java class files of versions 45 (Java 1.1) to 52 (Java 8), the ones found
//! on BD-J discs.
//!
//! # Example
//!
//! ```
//! use bdj_classfile::{parse, Type};
//!
//! // A minimal Java-1.1-era class, hand-assembled:
//! let bytes = {
//!     let mut b = Vec::new();
//!     b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]); // magic
//!     b.extend_from_slice(&[0x00, 0x00, 0x00, 0x31]); // major 49
//!     b.extend_from_slice(&[0x00, 0x01]);            // constant_pool_count = 1 (empty pool)
//!     b.extend_from_slice(&[0x00, 0x21]);            // access_flags = ACC_PUBLIC
//!     b.extend_from_slice(&[0x00, 0x00]);            // this_class
//!     b.extend_from_slice(&[0x00, 0x00]);            // super_class
//!     b.extend_from_slice(&[0x00, 0x00]);            // interfaces_count
//!     b.extend_from_slice(&[0x00, 0x00]);            // fields_count
//!     b.extend_from_slice(&[0x00, 0x00]);            // methods_count
//!     b.extend_from_slice(&[0x00, 0x00]);            // attributes_count
//!     b
//! };
//! let cf = parse(&bytes).expect("minimal class parses");
//! assert_eq!(cf.major_version(), 49);
//! assert!(cf.fields().is_empty());
//! let _ = Type::Int;
//! ```
#![forbid(unsafe_code)]

pub mod attribute;
pub mod classfile;
pub mod constant_pool;
pub mod descriptor;
pub mod error;
pub mod writer;

mod parse;

pub use attribute::{
    Annotation, AnnotationElementValue, Attribute, AttributeValue, BootstrapMethod,
    BootstrapMethodsAttribute, Code, ExceptionHandler, Exceptions, FieldInfo, InnerClassInfo,
    LineNumberEntry, LineNumberTable, LocalVariableEntry, LocalVariableTable,
    LocalVariableTarget, LocalVariableTypeTable, MethodParameterInfo, MethodParametersAttribute,
    MethodInfo, StackMapFrame, StackMapTable, TypeAnnotation, TypeAnnotationTarget,
    TypeAnnotationsAttribute, TypePathStep, VerificationType,
};
pub use classfile::{AccessFlags, ClassFile};
pub use constant_pool::{Constant, ConstantPool, MethodHandleKind};
pub use descriptor::{MethodDescriptor, Type};
pub use error::{Error, Result};

/// Parses a Java `.class` file. Bytes after the last class attribute are ignored.
pub fn parse(bytes: &[u8]) -> Result<ClassFile> {
    ClassFile::parse(bytes)
}

/// Serializes a [`ClassFile`] to `.class` bytes. The result equals the parsed input, except that
/// trailing bytes are dropped.
pub fn write(cf: &ClassFile) -> Vec<u8> {
    writer::to_bytes(cf)
}