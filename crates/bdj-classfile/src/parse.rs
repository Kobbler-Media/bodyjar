//! The class file parser. Malformed input gives an [`Error`], never a panic.
//!
//! Bytecode, stack map consistency and the order of exception table rows are not checked here.

use crate::attribute::__private as p;
use crate::attribute::*;
use crate::classfile::{AccessFlags, ClassFile, MAX_MAJOR_VERSION, MIN_MAJOR_VERSION};
use crate::constant_pool::{Constant, ConstantPool, MethodHandleKind};
use crate::descriptor::{MemberDescriptor, Type};
use crate::error::{Error, Result};

/// Limits recursion on nested annotation values, which a crafted file could use to overflow the
/// stack.
const MAX_ANNOTATION_DEPTH: u32 = 32;

/// Cached because it is asked on every read.
fn trace_enabled() -> bool {
    static TRACE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *TRACE.get_or_init(|| std::env::var_os("CF_TRACE").is_some())
}

struct Cursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Cursor { bytes, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn need(&self, n: usize) -> Result<()> {
        if trace_enabled() {
            eprintln!("CF need {n} at {}", self.pos);
        }
        if self.remaining() < n {
            Err(Error::Truncated {
                offset: self.pos,
                needed: n,
            })
        } else {
            Ok(())
        }
    }

    fn u1(&mut self) -> Result<u8> {
        self.need(1)?;
        let b = self.bytes[self.pos];
        self.pos += 1;
        Ok(b)
    }

    fn u2(&mut self) -> Result<u16> {
        self.need(2)?;
        let v = u16::from_be_bytes([self.bytes[self.pos], self.bytes[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }

    fn u4(&mut self) -> Result<u32> {
        self.need(4)?;
        let v = u32::from_be_bytes([
            self.bytes[self.pos],
            self.bytes[self.pos + 1],
            self.bytes[self.pos + 2],
            self.bytes[self.pos + 3],
        ]);
        self.pos += 4;
        Ok(v)
    }

    fn bytes_slice(&mut self, n: usize) -> Result<&'a [u8]> {
        self.need(n)?;
        let s = &self.bytes[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn count(&mut self, max: usize, what: &'static str) -> Result<usize> {
        let n = self.u2()? as usize;
        if n > max {
            return Err(Error::Structural { what });
        }
        Ok(n)
    }
}

/// The one overlong form there is.
const NUL: [u8; 2] = [0xC0, 0x80];

/// Decode a `CONSTANT_Utf8_info` payload, which is **modified UTF-8** (JVMS 4.4.7): NUL
/// is `C0 80`, characters beyond the BMP are two surrogates of three bytes each, and a
/// surrogate may also stand alone. `None` for overlong forms, four-byte sequences and
/// stray or missing continuation bytes.
///
/// The writer encodes the result to the same bytes.
fn decode_cp_utf8(raw: &[u8]) -> Option<Constant> {
    // Plain UTF-8 is by far the most common, but its four-byte sequences are not allowed.
    if !raw.iter().any(|&b| b >= 0xF0) {
        if let Ok(s) = std::str::from_utf8(raw) {
            return Some(Constant::Utf8(s.to_string()));
        }
    }
    let mut units = Vec::with_capacity(raw.len());
    let mut rest = raw;
    while let Some((&lead, after)) = rest.split_first() {
        let continuations = match lead {
            0x00..=0x7F => 0,
            0xC0..=0xDF => 1,
            0xE0..=0xEF => 2,
            _ => return None,
        };
        let (tail, next) = after.split_at_checked(continuations)?;
        if tail.iter().any(|b| b & 0xC0 != 0x80) {
            return None;
        }
        let first = u16::from(lead) & [0x7F, 0x1F, 0x0F][continuations];
        let unit = tail.iter().fold(first, |unit, b| unit << 6 | u16::from(b & 0x3F));
        if unit < [0, 0x80, 0x800][continuations] && [lead, tail[0]] != NUL {
            return None;
        }
        units.push(unit);
        rest = next;
    }
    Some(match String::from_utf16(&units) {
        Ok(s) => Constant::Utf8(s),
        Err(_) => Constant::Utf16(units),
    })
}

pub(crate) fn parse_class(bytes: &[u8]) -> Result<ClassFile> {
    let mut c = Cursor::new(bytes);
    if c.bytes_slice(4)? != [0xCA, 0xFE, 0xBA, 0xBE] {
        return Err(Error::BadMagic);
    }
    let minor = c.u2()?;
    let major = c.u2()?;
    if !(MIN_MAJOR_VERSION..=MAX_MAJOR_VERSION).contains(&major) {
        return Err(Error::UnsupportedVersion { minor, major });
    }
    let constant_pool = parse_constant_pool(&mut c)?;
    let access_flags = AccessFlags::new(c.u2()?);
    let this_class = c.u2()?;
    let super_class = c.u2()?;
    let interfaces_count = c.count(usize::from(u16::MAX), "interfaces_count")?;
    let mut interfaces = Vec::with_capacity(interfaces_count);
    for _ in 0..interfaces_count {
        interfaces.push(c.u2()?);
    }
    let fields = parse_fields(&mut c, &constant_pool)?;
    let methods = parse_methods(&mut c, &constant_pool)?;
    let attributes = parse_attributes(&mut c, &constant_pool)?;
    Ok(ClassFile::new(
        minor,
        major,
        constant_pool,
        access_flags,
        this_class,
        super_class,
        interfaces,
        fields,
        methods,
        attributes,
    ))
}

fn parse_constant_pool(c: &mut Cursor<'_>) -> Result<ConstantPool> {
    let count = c.u2()?;
    if count < 1 {
        return Err(Error::Structural {
            what: "constant_pool_count",
        });
    }
    let mut entries: Vec<Option<Constant>> = Vec::with_capacity(usize::from(count) - 1);
    while (entries.len() + 1) < usize::from(count) {
        let tag_offset = c.pos;
        let tag = c.u1()?;
        let entry = match tag {
            1 => {
                let len = c.u2()? as usize;
                let raw = c.bytes_slice(len)?;
                match decode_cp_utf8(raw) {
                    Some(text) => text,
                    None => {
                        return Err(Error::InvalidUtf8 {
                            index: entries.len() as u16 + 1,
                        })
                    }
                }
            }
            3 => Constant::Integer(c.u4()? as i32),
            4 => Constant::Float(f32::from_bits(c.u4()?)),
            5 => {
                let hi = c.u4()? as i64;
                let lo = i64::from(c.u4()?);
                Constant::Long(hi << 32 | lo)
            }
            6 => {
                let hi = u64::from(c.u4()?);
                let lo = u64::from(c.u4()?);
                Constant::Double(f64::from_bits(hi << 32 | lo))
            }
            7 => Constant::Class { name_index: c.u2()? },
            8 => Constant::String {
                string_index: c.u2()?,
            },
            9 => Constant::FieldRef {
                class_index: c.u2()?,
                name_and_type_index: c.u2()?,
            },
            10 => Constant::MethodRef {
                class_index: c.u2()?,
                name_and_type_index: c.u2()?,
            },
            11 => Constant::InterfaceMethodRef {
                class_index: c.u2()?,
                name_and_type_index: c.u2()?,
            },
            12 => Constant::NameAndType {
                name_index: c.u2()?,
                descriptor_index: c.u2()?,
            },
            15 => {
                let kind_byte = c.u1()?;
                let kind = MethodHandleKind::from_u8(kind_byte).ok_or(Error::InvalidConstantTag {
                    offset: c.pos - 1,
                    tag: kind_byte,
                })?;
                Constant::MethodHandle {
                    kind,
                    reference_index: c.u2()?,
                }
            }
            16 => Constant::MethodType {
                descriptor_index: c.u2()?,
            },
            17 => Constant::Dynamic {
                class_index: c.u2()?,
                name_and_type_index: c.u2()?,
            },
            18 => Constant::InvokeDynamic {
                bootstrap_method_attr_index: c.u2()?,
                name_and_type_index: c.u2()?,
            },
            19 => Constant::Module { name_index: c.u2()? },
            20 => Constant::Package { name_index: c.u2()? },
            other => {
                return Err(Error::InvalidConstantTag {
                    offset: tag_offset,
                    tag: other,
                })
            }
        };
        let two_slot = matches!(entry, Constant::Long(_) | Constant::Double(_));
        entries.push(Some(entry));
        if two_slot {
            if (entries.len() + 1) >= usize::from(count) {
                return Err(Error::Structural {
                    what: "constant_pool two-slot entry at end of pool",
                });
            }
            entries.push(None);
        }
    }
    Ok(ConstantPool::new(count, entries))
}

fn parse_fields(c: &mut Cursor<'_>, pool: &ConstantPool) -> Result<Vec<FieldInfo>> {
    let count = c.count(usize::from(u16::MAX), "fields_count")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let access_flags = c.u2()?;
        let name_index = c.u2()?;
        let descriptor_index = c.u2()?;
        let attributes = parse_attributes(c, pool)?;
        let desc = pool.utf8(descriptor_index).ok_or(Error::Structural {
            what: "field descriptor_index",
        })?;
        let field_type = Type::parse(desc)?;
        out.push(p::field_info(
            access_flags,
            name_index,
            descriptor_index,
            field_type,
            attributes,
        ));
    }
    Ok(out)
}

fn parse_methods(c: &mut Cursor<'_>, pool: &ConstantPool) -> Result<Vec<MethodInfo>> {
    let count = c.count(usize::from(u16::MAX), "methods_count")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let access_flags = c.u2()?;
        let name_index = c.u2()?;
        let descriptor_index = c.u2()?;
        let attributes = parse_attributes(c, pool)?;
        let desc = pool.utf8(descriptor_index).ok_or(Error::Structural {
            what: "method descriptor_index",
        })?;
        let method_descriptor = match MemberDescriptor::parse(desc)? {
            MemberDescriptor::Method(md) => md,
            MemberDescriptor::Field(_) => {
                return Err(Error::InvalidDescriptor {
                    descriptor: desc.to_string(),
                    reason: "method table entry with a field descriptor",
                })
            }
        };
        out.push(p::method_info(
            access_flags,
            name_index,
            descriptor_index,
            method_descriptor,
            attributes,
        ));
    }
    Ok(out)
}

fn parse_attributes(c: &mut Cursor<'_>, pool: &ConstantPool) -> Result<Vec<Attribute>> {
    let count = c.count(usize::from(u16::MAX), "attributes_count")?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push(parse_attribute(c, pool)?);
    }
    Ok(out)
}

/// Parses a known attribute into its model. An unknown one, or one whose payload is longer than its
/// content, is kept as raw bytes.
fn parse_attribute(c: &mut Cursor<'_>, pool: &ConstantPool) -> Result<Attribute> {
    let name_index = c.u2()?;
    let length = c.u4()? as usize;
    
    let payload = c.bytes_slice(length)?;
    let name = pool.utf8(name_index);
    let mut sub = Cursor::new(payload);
    let value = match name {
        Some("Code") => parse_code(&mut sub, pool)?,
        Some("Exceptions") => {
            let n = sub.count(usize::from(u16::MAX), "Exceptions length")?;
            let mut classes = Vec::with_capacity(n);
            for _ in 0..n {
                classes.push(sub.u2()?);
            }
            AttributeValue::Exceptions(p::exceptions(classes))
        }
        Some("InnerClasses") => {
            let n = sub.count(usize::from(u16::MAX), "InnerClasses length")?;
            let mut entries = Vec::with_capacity(n);
            for _ in 0..n {
                entries.push(p::inner_class_info(
                    sub.u2()?,
                    sub.u2()?,
                    sub.u2()?,
                    sub.u2()?,
                ));
            }
            AttributeValue::InnerClasses(entries)
        }
        Some("EnclosingMethod") => AttributeValue::EnclosingMethod {
            class_index: sub.u2()?,
            method_index: sub.u2()?,
        },
        Some("Synthetic") => AttributeValue::Synthetic,
        Some("Signature") => AttributeValue::Signature {
            signature_index: sub.u2()?,
        },
        Some("SourceFile") => AttributeValue::SourceFile {
            source_file_index: sub.u2()?,
        },
        Some("SourceDebugExtension") => AttributeValue::SourceDebugExtension {
            debug_extension: sub.bytes_slice(sub.remaining())?.to_vec(),
        },
        Some("LineNumberTable") => {
            let n = sub.count(usize::from(u16::MAX), "LineNumberTable length")?;
            let mut entries = Vec::with_capacity(n);
            for _ in 0..n {
                entries.push(p::line_number_entry(sub.u2()?, sub.u2()?));
            }
            AttributeValue::LineNumberTable(p::line_number_table(entries))
        }
        Some("LocalVariableTable") => {
            AttributeValue::LocalVariableTable(p::local_variable_table(parse_local_variables(
                &mut sub,
            )?))
        }
        Some("LocalVariableTypeTable") => {
            AttributeValue::LocalVariableTypeTable(p::local_variable_type_table(parse_local_variables(
                &mut sub,
            )?))
        }
        Some("Deprecated") => AttributeValue::Deprecated,
        Some("RuntimeVisibleAnnotations") => {
            AttributeValue::RuntimeVisibleAnnotations(parse_annotations(&mut sub)?)
        }
        Some("RuntimeInvisibleAnnotations") => {
            AttributeValue::RuntimeInvisibleAnnotations(parse_annotations(&mut sub)?)
        }
        Some("AnnotationDefault") => AttributeValue::AnnotationDefault {
            value: parse_element_value(&mut sub, 0)?,
        },
        Some("RuntimeVisibleParameterAnnotations") => {
            AttributeValue::RuntimeVisibleParameterAnnotations(parse_parameter_annotations(&mut sub)?)
        }
        Some("RuntimeInvisibleParameterAnnotations") => {
            AttributeValue::RuntimeInvisibleParameterAnnotations(parse_parameter_annotations(
                &mut sub,
            )?)
        }
        Some("RuntimeVisibleTypeAnnotations") => AttributeValue::RuntimeVisibleTypeAnnotations(
            p::type_annotations(parse_type_annotations(&mut sub)?),
        ),
        Some("RuntimeInvisibleTypeAnnotations") => AttributeValue::RuntimeInvisibleTypeAnnotations(
            p::type_annotations(parse_type_annotations(&mut sub)?),
        ),
        Some("MethodParameters") => {
            let n = sub.u1()? as usize;
            let mut params = Vec::with_capacity(n);
            for _ in 0..n {
                let name_index = sub.u2()?;
                let access_flags = sub.u2()?;
                params.push(p::method_parameter_info(access_flags, name_index));
            }
            AttributeValue::MethodParameters(p::method_parameters(params))
        }
        Some("StackMapTable") => parse_stack_map_table(&mut sub)?,
        Some("ConstantValue") => AttributeValue::ConstantValue {
            value_index: sub.u2()?,
        },
        Some("BootstrapMethods") => {
            let n = sub.count(usize::from(u16::MAX), "BootstrapMethods length")?;
            let mut methods = Vec::with_capacity(n);
            for _ in 0..n {
                let reference = sub.u2()?;
                let args = sub.count(usize::from(u16::MAX), "BootstrapMethods arguments")?;
                let mut arguments = Vec::with_capacity(args);
                for _ in 0..args {
                    arguments.push(sub.u2()?);
                }
                methods.push(p::bootstrap_method(reference, arguments));
            }
            AttributeValue::BootstrapMethods(p::bootstrap_methods(methods))
        }
        _ => AttributeValue::Unknown(payload.to_vec()),
    };
    if sub.pos != payload.len() {
        return Ok(p::attribute(name_index, AttributeValue::Unknown(payload.to_vec())));
    }
    Ok(p::attribute(name_index, value))
}

fn parse_code(c: &mut Cursor<'_>, pool: &ConstantPool) -> Result<AttributeValue> {
    let max_stack = c.u2()?;
    let max_locals = c.u2()?;
    let code_length = c.u4()? as usize;
    let code = c.bytes_slice(code_length)?.to_vec();
    let table_length = c.count(usize::from(u16::MAX), "Code exception_table_length")?;
    let mut exception_table = Vec::with_capacity(table_length);
    for _ in 0..table_length {
        exception_table.push(p::exception_handler(
            c.u2()?,
            c.u2()?,
            c.u2()?,
            c.u2()?,
        ));
    }
    let attributes = parse_attributes(c, pool)?;
    for h in &exception_table {
        if h.start_pc() > h.end_pc() || usize::from(h.end_pc()) > code_length {
            return Err(Error::Structural {
                what: "Code exception_table range (start_pc <= end_pc <= code_length)",
            });
        }
        // 0 catches everything. Whether the entry is a `Class` constant is not checked here.
        if h.catch_type() != 0 && pool.slot(h.catch_type()).is_none() {
            return Err(Error::Structural {
                what: "Code exception_table catch_type (not 0 and not a pool index)",
            });
        }
    }
    Ok(AttributeValue::Code(p::code(
        max_stack,
        max_locals,
        code,
        exception_table,
        attributes,
    )))
}

fn parse_local_variables(c: &mut Cursor<'_>) -> Result<Vec<LocalVariableEntry>> {
    let n = c.count(usize::from(u16::MAX), "LocalVariableTable length")?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(p::local_variable_entry(
            c.u2()?,
            c.u2()?,
            c.u2()?,
            c.u2()?,
            c.u2()?,
        ));
    }
    Ok(out)
}

fn parse_verification_type(c: &mut Cursor<'_>) -> Result<VerificationType> {
    let tag = c.u1()?;
    Ok(match tag {
        0 => VerificationType::Top,
        1 => VerificationType::Integer,
        2 => VerificationType::Float,
        3 => VerificationType::Double,
        4 => VerificationType::Long,
        5 => VerificationType::Null,
        6 => VerificationType::UninitializedThis,
        7 => VerificationType::Object {
            name_index: c.u2()?,
        },
        8 => VerificationType::Uninitialized { offset: c.u2()? },
        _ => {
            return Err(Error::InvalidStackMap {
                offset: c.pos - 1,
                reason: "unknown verification type tag",
            })
        }
    })
}

fn parse_verification_types(c: &mut Cursor<'_>, n: usize) -> Result<Vec<VerificationType>> {
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(parse_verification_type(c)?);
    }
    Ok(out)
}

fn parse_stack_map_table(c: &mut Cursor<'_>) -> Result<AttributeValue> {
    let n = c.count(usize::from(u16::MAX), "StackMapTable number_of_frames")?;
    let mut frames = Vec::with_capacity(n);
    for _ in 0..n {
        let frame_type = c.u1()?;
        let frame = match frame_type {
            0..=63 => p::stack_map_frame(frame_type, u16::from(frame_type), Vec::new(), Vec::new()),
            64..=127 => p::stack_map_frame(
                frame_type,
                u16::from(frame_type) - 64,
                Vec::new(),
                vec![parse_verification_type(c)?],
            ),
            247 => p::stack_map_frame(
                frame_type,
                c.u2()?,
                Vec::new(),
                vec![parse_verification_type(c)?],
            ),
            // Chop frames (248 to 250) carry no locals: the frame type says how many are dropped.
            248..=251 => p::stack_map_frame(frame_type, c.u2()?, Vec::new(), Vec::new()),
            252..=254 => {
                let delta = c.u2()?;
                let locals = parse_verification_types(c, usize::from(frame_type) - 251)?;
                p::stack_map_frame(frame_type, delta, locals, Vec::new())
            }
            255 => {
                let delta = c.u2()?;
                let n_locals = c.count(usize::from(u16::MAX), "StackMapTable locals count")?;
                let locals = parse_verification_types(c, n_locals)?;
                let n_stack = c.count(usize::from(u16::MAX), "StackMapTable stack count")?;
                let stack = parse_verification_types(c, n_stack)?;
                p::stack_map_frame(frame_type, delta, locals, stack)
            }
            _ => {
                return Err(Error::InvalidStackMap {
                    offset: c.pos - 1,
                    reason: "unknown frame type",
                })
            }
        };
        frames.push(frame);
    }
    if c.pos != c.bytes.len() {
        return Err(Error::InvalidStackMap {
            offset: c.pos,
            reason: "trailing bytes after last frame",
        });
    }
    Ok(AttributeValue::StackMapTable(p::stack_map_table(frames)))
}

fn parse_annotations(c: &mut Cursor<'_>) -> Result<Vec<Annotation>> {
    let n = c.count(usize::from(u16::MAX), "annotations count")?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(parse_annotation(c, 0)?);
    }
    Ok(out)
}

fn parse_annotation(c: &mut Cursor<'_>, depth: u32) -> Result<Annotation> {
    let type_name_index = c.u2()?;
    let n = c.count(usize::from(u16::MAX), "annotation elements count")?;
    let mut elements = Vec::with_capacity(n);
    for _ in 0..n {
        let name_index = c.u2()?;
        let value = parse_element_value(c, depth)?;
        elements.push((name_index, value));
    }
    Ok(p::annotation(type_name_index, elements))
}

fn parse_element_value(c: &mut Cursor<'_>, depth: u32) -> Result<AnnotationElementValue> {
    if depth >= MAX_ANNOTATION_DEPTH {
        return Err(Error::Structural {
            what: "annotation element_value nesting depth",
        });
    }
    let tag = c.u1()?;
    Ok(match tag {
        b'B' | b'C' | b'D' | b'F' | b'I' | b'J' | b'S' | b'Z' | b's' => AnnotationElementValue::Const {
            tag,
            value_index: c.u2()?,
        },
        b'e' => AnnotationElementValue::EnumConst {
            type_name_index: c.u2()?,
            const_name_index: c.u2()?,
        },
        b'c' => AnnotationElementValue::ClassInfo {
            class_info_index: c.u2()?,
        },
        b'@' => AnnotationElementValue::Annotation(Box::new(parse_annotation(c, depth + 1)?)),
        b'[' => {
            let n = c.count(usize::from(u16::MAX), "element value array length")?;
            let mut values = Vec::with_capacity(n);
            for _ in 0..n {
                values.push(parse_element_value(c, depth + 1)?);
            }
            AnnotationElementValue::Array { values }
        }
        _ => {
            return Err(Error::Structural {
                what: "element_value tag",
            })
        }
    })
}

fn parse_parameter_annotations(c: &mut Cursor<'_>) -> Result<Vec<Vec<Annotation>>> {
    let n = c.u1()? as usize;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(parse_annotations(c)?);
    }
    Ok(out)
}

fn parse_type_annotations(c: &mut Cursor<'_>) -> Result<Vec<TypeAnnotation>> {
    let n = c.count(usize::from(u16::MAX), "type annotations count")?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let target_type = c.u1()?;
        let target = match target_type {
            0x00 => TypeAnnotationTarget::ClassTypeParameter(c.u1()? as u16),
            0x01 => TypeAnnotationTarget::MethodTypeParameter(c.u1()? as u16),
            0x10 => TypeAnnotationTarget::ClassTypeParameterBound {
                parameter_ref: c.u1()?,
                bound_ref: c.u1()?,
            },
            0x11 => TypeAnnotationTarget::MethodTypeParameterBound {
                parameter_ref: c.u1()?,
                bound_ref: c.u1()?,
            },
            0x12 => TypeAnnotationTarget::ClassExtends(c.u2()?),
            0x13 => TypeAnnotationTarget::Field,
            0x14 => TypeAnnotationTarget::MethodReturn,
            0x15 => TypeAnnotationTarget::MethodReceiver,
            0x16 => TypeAnnotationTarget::FormalParameter(c.u1()? as u16),
            0x17 => TypeAnnotationTarget::Throws(c.u2()?),
            0x40 | 0x41 => {
                let table_len = c.count(usize::from(u16::MAX), "type annotation local table")?;
                let mut rows = Vec::with_capacity(table_len);
                for _ in 0..table_len {
                    rows.push(p::local_variable_target(c.u2()?, c.u2()?, c.u2()?));
                }
                if target_type == 0x40 {
                    TypeAnnotationTarget::LocalVariable(rows)
                } else {
                    TypeAnnotationTarget::ResourceVariable(rows)
                }
            }
            0x42 => TypeAnnotationTarget::Catch(c.u2()?),
            0x43 => TypeAnnotationTarget::InstanceOf(c.u2()?),
            0x44 => TypeAnnotationTarget::New(c.u2()?),
            0x45 => TypeAnnotationTarget::ConstructorReference(c.u2()?),
            0x46 => TypeAnnotationTarget::MethodReference(c.u2()?),
            0x47 => TypeAnnotationTarget::ConstructorInvocationTypeArgument(
                c.u2()?,
                c.u1()?,
            ),
            0x48 => {
                TypeAnnotationTarget::MethodInvocationTypeArgument(c.u2()?, c.u1()?)
            }
            0x49 => {
                TypeAnnotationTarget::ConstructorReferenceTypeArgument(c.u2()?, c.u1()?)
            }
            0x4A => TypeAnnotationTarget::MethodReferenceTypeArgument(c.u2()?, c.u1()?),
            _ => {
                return Err(Error::Structural {
                    what: "type_annotation target_type",
                })
            }
        };
        let path_len = c.u1()? as usize;
        c.need(path_len * 2)?;
        let mut path = Vec::with_capacity(path_len);
        for _ in 0..path_len {
            path.push(p::type_path_step(c.u1()?, c.u1()?));
        }
        let annotation = parse_annotation(c, 0)?;
        out.push(p::type_annotation(target, path, annotation));
    }
    if c.pos != c.bytes.len() {
        return Err(Error::Structural {
            what: "type annotations length",
        });
    }
    Ok(out)
}