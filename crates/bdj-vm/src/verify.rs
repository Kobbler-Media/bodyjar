//! The structural checks a class gets when it is loaded: instructions decode, constant-pool
//! operands have the right tag, branch targets and handlers lie inside the code, and debug tables
//! are sane.
//!
//! Types are not checked, nor that a branch lands on the start of an instruction. The interpreter
//! must cope with both.

use bdj_classfile::attribute::AttributeValue;
use bdj_classfile::Constant;

use crate::decoder::{decode, Ins, InvokeKind};
use crate::error::JavaFault;
use crate::resolve::{ClassEntry, MethodData};

pub fn verify_class(entry: &ClassEntry) -> Result<(), JavaFault> {
    for m in &entry.methods {
        verify_method(entry, m)?;
    }
    Ok(())
}

fn verify_method(entry: &ClassEntry, m: &MethodData) -> Result<(), JavaFault> {
    let Some(code) = &m.code else {
        return Ok(());
    };
    let bytes = &code.bytes;
    let len = bytes.len();

    let mut pc = 0usize;
    while pc < len {
        let (ins, next) = decode(bytes, pc, entry.major_version).map_err(|t| {
            JavaFault::VerifyError {
                reason: format!("{} in {}.{}{}", t, entry.name, m.name, m.descriptor),
            }
        })?;
        if next <= pc {
            return Err(JavaFault::VerifyError {
                reason: format!("no progress at pc {pc}"),
            });
        }
        validate_operands(entry, &ins, pc, len)?;
        pc = next;
    }

    verify_exception_table(entry, code, len)?;
    verify_debug_attributes(entry, m, len)
}

/// `pc` is where `ins` starts.
fn validate_operands(
    entry: &ClassEntry,
    ins: &Ins,
    pc: usize,
    code_len: usize,
) -> Result<(), JavaFault> {
    let pool = entry.cf.constant_pool();
    let bad = |reason: String| JavaFault::VerifyError { reason };

    fn cp_tag(pool: &bdj_classfile::ConstantPool, idx: u16, f: impl Fn(&Constant) -> bool) -> bool {
        pool.slot(idx).is_some_and(&f)
    }
    match ins {
        Ins::Ldc(idx) | Ins::LdcW(idx) => {
            if !cp_tag(
                pool,
                *idx,
                |c| {
                    matches!(
                        c,
                        Constant::Integer(_)
                            | Constant::Float(_)
                            | Constant::String { .. }
                            | Constant::Class { .. }
                    )
                },
            ) {
                return Err(bad(format!("ldc index {idx} is not a loadable constant")));
            }
        }
        Ins::Ldc2W(idx) => {
            if !cp_tag(pool, *idx, |c| matches!(c, Constant::Long(_) | Constant::Double(_))) {
                return Err(bad(format!("ldc2_w index {idx} is not long/double")));
            }
        }
        Ins::GetStatic(idx) | Ins::PutStatic(idx) | Ins::GetField(idx) | Ins::PutField(idx) => {
            if !cp_tag(pool, *idx, |c| matches!(c, Constant::FieldRef { .. })) {
                return Err(bad(format!("field index {idx} is not a Fieldref")));
            }
        }
        Ins::Invoke(kind, idx) => {
            let ok = cp_tag(pool, *idx, |c| match kind {
                InvokeKind::Interface => {
                    matches!(c, Constant::InterfaceMethodRef { .. })
                }
                // Interfaces have had static and default methods since Java 8.
                InvokeKind::Static | InvokeKind::Special if entry.cf.major_version() >= 52 => {
                    matches!(c, Constant::MethodRef { .. } | Constant::InterfaceMethodRef { .. })
                }
                _ => matches!(c, Constant::MethodRef { .. }),
            });
            if !ok {
                return Err(bad(format!(
                    "invoke index {idx} is not a {:?} methodref",
                    kind
                )));
            }
        }
        Ins::New(idx) | Ins::ANewArray(idx) | Ins::CheckCast(idx) | Ins::InstanceOf(idx) => {
            if !cp_tag(pool, *idx, |c| matches!(c, Constant::Class { .. })) {
                return Err(bad(format!("class index {idx} is not a Class constant")));
            }
        }
        Ins::MultiANewArray { index, dims } => {
            if !cp_tag(pool, *index, |c| matches!(c, Constant::Class { .. })) {
                return Err(bad(format!("class index {index} is not a Class constant")));
            }
            if let Some(name) = pool.class_name(*index) {
                let depth = name.chars().take_while(|&c| c == '[').count();
                if depth < usize::from(*dims) {
                    return Err(bad(format!(
                        "multianewarray index {index}: {dims} dims but {name} has {depth}"
                    )));
                }
            }
        }
        Ins::NewArray(atype) => {
            if crate::objects::PrimType::from_atype(*atype).is_none() {
                return Err(bad(format!("newarray atype {atype} is not valid")));
            }
        }
        Ins::InvokeDynamic(_) => {
            return Err(JavaFault::VerifyError {
                reason: "invokedynamic is not supported"
                    .into(),
            });
        }
        _ => {}
    }

    let in_range = |rel: i32| -> Result<(), JavaFault> {
        let abs = i64::from(pc as i32) + i64::from(rel);
        if abs < 0 || abs >= code_len as i64 {
            return Err(bad(format!(
                "branch offset {rel} from pc {pc} lands outside the code array (len {code_len})"
            )));
        }
        Ok(())
    };
    match ins {
        Ins::If { target, .. }
        | Ins::IfICmp { target, .. }
        | Ins::IfAcmp { target, .. }
        | Ins::IfNull { target, .. }
        | Ins::Goto(target)
        | Ins::Jsr(target)
        | Ins::GotoW(target)
        | Ins::JsrW(target) => in_range(*target)?,
        Ins::TableSwitch { default, targets, .. } => {
            in_range(*default)?;
            for &t in targets {
                in_range(t)?;
            }
        }
        Ins::LookupSwitch { default, pairs } => {
            in_range(*default)?;
            for &(_, t) in pairs {
                in_range(t)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Rows may come in any order: JVMS 4.7.3 does not sort them, and javac puts the close handlers of
/// a try-with-resources first.
fn verify_exception_table(
    entry: &ClassEntry,
    code: &crate::resolve::CodeData,
    code_len: usize,
) -> Result<(), JavaFault> {
    let table = &code.exception_table;
    for (i, row) in table.iter().enumerate() {
        if row.start_pc() >= row.end_pc() {
            return Err(bad_table(i, "start_pc >= end_pc"));
        }
        if usize::from(row.handler_pc()) >= code_len {
            return Err(bad_table(i, "handler_pc outside code array"));
        }
        // 0 catches everything.
        if row.catch_type() != 0 {
            let ok = entry
                .cf
                .constant_pool()
                .slot(row.catch_type())
                .is_some_and(|c| matches!(c, bdj_classfile::Constant::Class { .. }));
            if !ok {
                return Err(bad_table(i, "catch_type is not a Class constant"));
            }
        }
    }
    Ok(())
}

fn bad_table(row: usize, reason: &str) -> JavaFault {
    JavaFault::VerifyError {
        reason: format!("exception table row {row}: {reason}"),
    }
}

fn verify_debug_attributes(
    entry: &ClassEntry,
    m: &MethodData,
    code_len: usize,
) -> Result<(), JavaFault> {
    // `MethodData` does not keep these tables.
    let Some(mi) = entry.cf.method(&m.name, &m.descriptor) else {
        return Ok(());
    };
    let code = mi.attributes().iter().find_map(|a| match a.value() {
        AttributeValue::Code(c) => Some(c),
        _ => None,
    });
    let Some(code) = code else {
        return Ok(());
    };
    let where_ = || {
        format!(
            "{}.{}{}",
            entry.name,
            m.name,
            m.descriptor
        )
    };
    for attr in code.attributes() {
        match attr.value() {
            AttributeValue::LineNumberTable(lnt) => {
                for e in lnt.entries() {
                    if usize::from(e.start_pc()) >= code_len {
                        return Err(JavaFault::VerifyError {
                            reason: format!("LineNumberTable of {}: pc outside code", where_()),
                        });
                    }
                }
            }
            AttributeValue::LocalVariableTable(lvt) => {
                for e in lvt.entries() {
                    if usize::from(e.start_pc()) >= code_len
                        || usize::from(e.start_pc()) + usize::from(e.length()) > code_len
                    {
                        return Err(JavaFault::VerifyError {
                            reason: format!(
                                "LocalVariableTable of {}: row outside code",
                                where_()
                            ),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}