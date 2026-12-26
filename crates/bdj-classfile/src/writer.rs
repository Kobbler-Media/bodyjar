//! Serializes a [`ClassFile`] to `.class` bytes.

use crate::attribute::*;
use crate::classfile::ClassFile;
use crate::constant_pool::Constant;

/// Serializes a [`ClassFile`] to `.class` bytes. The result equals the parsed input, except that
/// trailing bytes are dropped.
pub fn to_bytes(cf: &ClassFile) -> Vec<u8> {
    let mut out = Vec::with_capacity(1024);
    out.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
    write_u16(&mut out, cf.minor_version());
    write_u16(&mut out, cf.major_version());
    write_constant_pool(&mut out, cf.constant_pool());
    write_u16(&mut out, cf.access_flags().bits());
    write_u16(&mut out, cf.this_class());
    write_u16(&mut out, cf.super_class());
    write_u16_slice(&mut out, cf.interfaces());
    write_u16(&mut out, cf.fields().len() as u16);
    for f in cf.fields() {
        write_u16(&mut out, f.access_flags());
        write_u16(&mut out, f.name_index());
        write_u16(&mut out, f.descriptor_index());
        write_attributes(&mut out, f.attributes());
    }
    write_u16(&mut out, cf.methods().len() as u16);
    for m in cf.methods() {
        write_u16(&mut out, m.access_flags());
        write_u16(&mut out, m.name_index());
        write_u16(&mut out, m.descriptor_index());
        write_attributes(&mut out, m.attributes());
    }
    write_attributes(&mut out, cf.attributes());
    out
}

fn write_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_be_bytes());
}

fn write_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_be_bytes());
}

fn write_u16_slice(out: &mut Vec<u8>, v: &[u16]) {
    write_u16(out, v.len() as u16);
    for &x in v {
        write_u16(out, x);
    }
}

/// Write a `CONSTANT_Utf8` in modified UTF-8: NUL takes two bytes and every surrogate three.
fn write_utf8(out: &mut Vec<u8>, units: impl Iterator<Item = u16>) {
    let mut body = Vec::new();
    for unit in units {
        let last = 0x80 | (unit & 0x3F) as u8;
        match unit {
            0x01..=0x7F => body.push(unit as u8),
            0 | 0x80..=0x7FF => body.extend([0xC0 | (unit >> 6) as u8, last]),
            _ => body.extend([0xE0 | (unit >> 12) as u8, 0x80 | (unit >> 6 & 0x3F) as u8, last]),
        }
    }
    out.push(1);
    write_u16(out, body.len() as u16);
    out.extend_from_slice(&body);
}

fn write_constant_pool(out: &mut Vec<u8>, pool: &crate::constant_pool::ConstantPool) {
    write_u16(out, pool.count());
    for (_, c) in pool.iter() {
        match c {
            Constant::Utf8(s) => write_utf8(out, s.encode_utf16()),
            Constant::Utf16(units) => write_utf8(out, units.iter().copied()),
            Constant::Integer(v) => {
                out.push(3);
                write_u32(out, *v as u32);
            }
            Constant::Float(v) => {
                out.push(4);
                write_u32(out, v.to_bits());
            }
            Constant::Long(v) => {
                out.push(5);
                write_u32(out, (*v >> 32) as u32);
                write_u32(out, (*v & 0xFFFF_FFFF) as u32);
            }
            Constant::Double(v) => {
                out.push(6);
                write_u32(out, (v.to_bits() >> 32) as u32);
                write_u32(out, v.to_bits() as u32);
            }
            Constant::Class { name_index } => {
                out.push(7);
                write_u16(out, *name_index);
            }
            Constant::String { string_index } => {
                out.push(8);
                write_u16(out, *string_index);
            }
            Constant::FieldRef {
                class_index,
                name_and_type_index,
            } => {
                out.push(9);
                write_u16(out, *class_index);
                write_u16(out, *name_and_type_index);
            }
            Constant::MethodRef {
                class_index,
                name_and_type_index,
            } => {
                out.push(10);
                write_u16(out, *class_index);
                write_u16(out, *name_and_type_index);
            }
            Constant::InterfaceMethodRef {
                class_index,
                name_and_type_index,
            } => {
                out.push(11);
                write_u16(out, *class_index);
                write_u16(out, *name_and_type_index);
            }
            Constant::NameAndType {
                name_index,
                descriptor_index,
            } => {
                out.push(12);
                write_u16(out, *name_index);
                write_u16(out, *descriptor_index);
            }
            Constant::MethodHandle {
                kind,
                reference_index,
            } => {
                out.push(15);
                out.push(kind.as_u8());
                write_u16(out, *reference_index);
            }
            Constant::MethodType { descriptor_index } => {
                out.push(16);
                write_u16(out, *descriptor_index);
            }
            Constant::Dynamic {
                class_index,
                name_and_type_index,
            } => {
                out.push(17);
                write_u16(out, *class_index);
                write_u16(out, *name_and_type_index);
            }
            Constant::InvokeDynamic {
                name_and_type_index,
                bootstrap_method_attr_index,
            } => {
                out.push(18);
                write_u16(out, *bootstrap_method_attr_index);
                write_u16(out, *name_and_type_index);
            }
            Constant::Module { name_index } => {
                out.push(19);
                write_u16(out, *name_index);
            }
            Constant::Package { name_index } => {
                out.push(20);
                write_u16(out, *name_index);
            }
        }
    }
}

fn write_attributes(out: &mut Vec<u8>, attrs: &[Attribute]) {
    write_u16(out, attrs.len() as u16);
    for a in attrs {
        write_attribute(out, a);
    }
}

fn write_attribute(out: &mut Vec<u8>, a: &Attribute) {
    let payload = attribute_payload(a.value());
    write_u16(out, a.name_index());
    write_u32(out, payload.len() as u32);
    out.extend_from_slice(&payload);
}

fn attribute_payload(a: &AttributeValue) -> Vec<u8> {
    let mut out = Vec::new();
    match a {
        AttributeValue::ConstantValue { value_index } => write_u16(&mut out, *value_index),
        AttributeValue::Code(code) => {
            write_u16(&mut out, code.max_stack());
            write_u16(&mut out, code.max_locals());
            write_u32(&mut out, code.code().len() as u32);
            out.extend_from_slice(code.code());
            write_u16(&mut out, code.exception_table().len() as u16);
            for h in code.exception_table() {
                write_u16(&mut out, h.start_pc());
                write_u16(&mut out, h.end_pc());
                write_u16(&mut out, h.handler_pc());
                write_u16(&mut out, h.catch_type());
            }
            write_attributes(&mut out, code.attributes());
        }
        AttributeValue::Exceptions(e) => write_u16_slice(&mut out, e.classes()),
        AttributeValue::InnerClasses(entries) => {
            write_u16(&mut out, entries.len() as u16);
            for e in entries {
                write_u16(&mut out, e.inner_class_info_index());
                write_u16(&mut out, e.outer_class_info_index());
                write_u16(&mut out, e.inner_name_index());
                write_u16(&mut out, e.inner_class_access_flags());
            }
        }
        AttributeValue::EnclosingMethod {
            class_index,
            method_index,
        } => {
            write_u16(&mut out, *class_index);
            write_u16(&mut out, *method_index);
        }
        AttributeValue::Synthetic | AttributeValue::Deprecated => {}
        AttributeValue::Signature { signature_index } => write_u16(&mut out, *signature_index),
        AttributeValue::SourceFile { source_file_index } => write_u16(&mut out, *source_file_index),
        AttributeValue::SourceDebugExtension { debug_extension } => {
            out.extend_from_slice(debug_extension);
        }
        AttributeValue::LineNumberTable(t) => {
            write_u16(&mut out, t.entries().len() as u16);
            for e in t.entries() {
                write_u16(&mut out, e.start_pc());
                write_u16(&mut out, e.line_number());
            }
        }
        AttributeValue::LocalVariableTable(t) => write_local_variables(&mut out, t.entries()),
        AttributeValue::LocalVariableTypeTable(t) => write_local_variables(&mut out, t.entries()),
        AttributeValue::RuntimeVisibleAnnotations(a)
        | AttributeValue::RuntimeInvisibleAnnotations(a) => write_annotations(&mut out, a),
        AttributeValue::AnnotationDefault { value } => write_element_value(&mut out, value),
        AttributeValue::RuntimeVisibleParameterAnnotations(a)
        | AttributeValue::RuntimeInvisibleParameterAnnotations(a) => {
            out.push(a.len() as u8);
            for params in a {
                write_annotations(&mut out, params);
            }
        }
        AttributeValue::RuntimeVisibleTypeAnnotations(t)
        | AttributeValue::RuntimeInvisibleTypeAnnotations(t) => {
            write_u16(&mut out, t.annotations().len() as u16);
            for ta in t.annotations() {
                write_type_annotation(&mut out, ta);
            }
        }
        AttributeValue::MethodParameters(mp) => {
            out.push(mp.parameters().len() as u8);
            for prm in mp.parameters() {
                write_u16(&mut out, prm.name_index());
                write_u16(&mut out, prm.access_flags());
            }
        }
        AttributeValue::StackMapTable(t) => {
            write_u16(&mut out, t.frames().len() as u16);
            for f in t.frames() {
                write_frame(&mut out, f);
            }
        }
        AttributeValue::BootstrapMethods(b) => {
            write_u16(&mut out, b.methods().len() as u16);
            for m in b.methods() {
                write_u16(&mut out, m.bootstrap_method_ref());
                // This also writes the argument count.
                write_u16_slice(&mut out, m.arguments());
            }
        }
        AttributeValue::Unknown(raw) => out.extend_from_slice(raw),
    }
    out
}

fn write_local_variables(out: &mut Vec<u8>, entries: &[LocalVariableEntry]) {
    write_u16(out, entries.len() as u16);
    for e in entries {
        write_u16(out, e.start_pc());
        write_u16(out, e.length());
        write_u16(out, e.name_index());
        write_u16(out, e.descriptor_index());
        write_u16(out, e.index());
    }
}

fn write_verification_type(out: &mut Vec<u8>, v: &VerificationType) {
    out.push(v.tag());
    match v {
        VerificationType::Object { name_index } => write_u16(out, *name_index),
        VerificationType::Uninitialized { offset } => write_u16(out, *offset),
        _ => {}
    }
}

fn write_frame(out: &mut Vec<u8>, f: &StackMapFrame) {
    let ft = f.frame_type();
    out.push(ft);
    match ft {
        0..=63 => {} // the type is the delta
        64..=127 => write_same_frame_stack_item(out, f),
        247 => {
            write_u16(out, f.offset_delta());
            write_same_frame_stack_item(out, f);
        }
        // A chop frame's type says how many locals it drops.
        248..=251 => write_u16(out, f.offset_delta()),
        252..=254 => {
            write_u16(out, f.offset_delta());
            for l in f.locals() {
                write_verification_type(out, l);
            }
        }
        255 => {
            write_u16(out, f.offset_delta());
            write_u16(out, f.locals().len() as u16);
            for l in f.locals() {
                write_verification_type(out, l);
            }
            write_u16(out, f.stack().len() as u16);
            for s in f.stack() {
                write_verification_type(out, s);
            }
        }
        _ => {}
    }
}

/// These frames always have one stack item when they come from the parser. `TOP` keeps the output
/// well formed if one ever does not.
fn write_same_frame_stack_item(out: &mut Vec<u8>, f: &StackMapFrame) {
    match f.stack().first() {
        Some(v) => write_verification_type(out, v),
        None => out.push(VerificationType::Top.tag()),
    }
}

fn write_annotations(out: &mut Vec<u8>, annotations: &[Annotation]) {
    write_u16(out, annotations.len() as u16);
    for a in annotations {
        write_annotation(out, a);
    }
}

fn write_annotation(out: &mut Vec<u8>, a: &Annotation) {
    write_u16(out, a.type_name_index());
    write_u16(out, a.elements().len() as u16);
    for (name_index, value) in a.elements() {
        write_u16(out, *name_index);
        write_element_value(out, value);
    }
}

fn write_element_value(out: &mut Vec<u8>, v: &AnnotationElementValue) {
    match v {
        AnnotationElementValue::Const { tag, value_index } => {
            out.push(*tag);
            write_u16(out, *value_index);
        }
        AnnotationElementValue::EnumConst {
            type_name_index,
            const_name_index,
        } => {
            out.push(b'e');
            write_u16(out, *type_name_index);
            write_u16(out, *const_name_index);
        }
        AnnotationElementValue::ClassInfo { class_info_index } => {
            out.push(b'c');
            write_u16(out, *class_info_index);
        }
        AnnotationElementValue::Annotation(inner) => {
            out.push(b'@');
            write_annotation(out, inner);
        }
        AnnotationElementValue::Array { values } => {
            out.push(b'[');
            write_u16(out, values.len() as u16);
            for v in values {
                write_element_value(out, v);
            }
        }
    }
}

fn write_type_annotation(out: &mut Vec<u8>, ta: &TypeAnnotation) {
    match ta.target() {
        TypeAnnotationTarget::ClassTypeParameter(i) => {
            out.push(0x00);
            out.push(*i as u8);
        }
        TypeAnnotationTarget::MethodTypeParameter(i) => {
            out.push(0x01);
            out.push(*i as u8);
        }
        TypeAnnotationTarget::ClassTypeParameterBound {
            parameter_ref,
            bound_ref,
        } => {
            out.push(0x10);
            out.push(*parameter_ref);
            out.push(*bound_ref);
        }
        TypeAnnotationTarget::MethodTypeParameterBound {
            parameter_ref,
            bound_ref,
        } => {
            out.push(0x11);
            out.push(*parameter_ref);
            out.push(*bound_ref);
        }
        TypeAnnotationTarget::ClassExtends(i) => {
            out.push(0x12);
            write_u16(out, *i);
        }
        TypeAnnotationTarget::Field => out.push(0x13),
        TypeAnnotationTarget::MethodReturn => out.push(0x14),
        TypeAnnotationTarget::MethodReceiver => out.push(0x15),
        TypeAnnotationTarget::FormalParameter(i) => {
            out.push(0x16);
            out.push(*i as u8);
        }
        TypeAnnotationTarget::Throws(i) => {
            out.push(0x17);
            write_u16(out, *i);
        }
        TypeAnnotationTarget::LocalVariable(rows) => {
            out.push(0x40);
            write_local_variable_targets(out, rows);
        }
        TypeAnnotationTarget::ResourceVariable(rows) => {
            out.push(0x41);
            write_local_variable_targets(out, rows);
        }
        TypeAnnotationTarget::Catch(i) => {
            out.push(0x42);
            write_u16(out, *i);
        }
        TypeAnnotationTarget::InstanceOf(i) => {
            out.push(0x43);
            write_u16(out, *i);
        }
        TypeAnnotationTarget::New(i) => {
            out.push(0x44);
            write_u16(out, *i);
        }
        TypeAnnotationTarget::ConstructorReference(i) => {
            out.push(0x45);
            write_u16(out, *i);
        }
        TypeAnnotationTarget::MethodReference(i) => {
            out.push(0x46);
            write_u16(out, *i);
        }
        TypeAnnotationTarget::ConstructorInvocationTypeArgument(i, a) => {
            out.push(0x47);
            write_u16(out, *i);
            out.push(*a);
        }
        TypeAnnotationTarget::MethodInvocationTypeArgument(i, a) => {
            out.push(0x48);
            write_u16(out, *i);
            out.push(*a);
        }
        TypeAnnotationTarget::ConstructorReferenceTypeArgument(i, a) => {
            out.push(0x49);
            write_u16(out, *i);
            out.push(*a);
        }
        TypeAnnotationTarget::MethodReferenceTypeArgument(i, a) => {
            out.push(0x4A);
            write_u16(out, *i);
            out.push(*a);
        }
    }
    out.push(ta.type_path().len() as u8);
    for step in ta.type_path() {
        out.push(step.kind());
        out.push(step.argument_index());
    }
    write_annotation(out, ta.annotation());
}

fn write_local_variable_targets(out: &mut Vec<u8>, rows: &[LocalVariableTarget]) {
    write_u16(out, rows.len() as u16);
    for r in rows {
        write_u16(out, r.start_pc());
        write_u16(out, r.length());
        write_u16(out, r.index());
    }
}