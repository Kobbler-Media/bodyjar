//! `AlphaComposite` and `DVBAlphaComposite`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt2d::composite::{Composite, Rule};
use crate::natutil::{self, fget_f32, fget_i32, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{constant, field, int, m, stat, ClassDef, Ret};

use super::component::int_field;

pub const ALPHA_COMPOSITE: &str = "java/awt/AlphaComposite";
pub const DVB_ALPHA_COMPOSITE: &str = "org/dvb/ui/DVBAlphaComposite";
const AWT_DESC: &str = "Ljava/awt/AlphaComposite;";
const DVB_DESC: &str = "Lorg/dvb/ui/DVBAlphaComposite;";

pub static CLASSES: [ClassDef; 3] = [
    ClassDef::interface("java/awt/Composite"),
    ClassDef::class(ALPHA_COMPOSITE, "java/lang/Object")
        .implements(&["java/awt/Composite"])
        .fields(&[
            int("CLEAR", 1),
            int("SRC", 2),
            int("SRC_OVER", 3),
            int("DST_OVER", 4),
            int("SRC_IN", 5),
            int("DST_IN", 6),
            int("SRC_OUT", 7),
            int("DST_OUT", 8),
            int("DST", 9),
            int("SRC_ATOP", 10),
            int("DST_ATOP", 11),
            int("XOR", 12),
            constant("Clear", AWT_DESC),
            constant("Src", AWT_DESC),
            constant("SrcOver", AWT_DESC),
            constant("DstOver", AWT_DESC),
            constant("SrcIn", AWT_DESC),
            constant("DstIn", AWT_DESC),
            constant("SrcOut", AWT_DESC),
            constant("DstOut", AWT_DESC),
            constant("Dst", AWT_DESC),
            constant("SrcAtop", AWT_DESC),
            constant("DstAtop", AWT_DESC),
            constant("Xor", AWT_DESC),
            field("rule", "I"),
            field("alpha", "F"),
        ])
        .clinit(|c| constants(c, ALPHA_COMPOSITE, AWT_DESC, 12))
        .methods(&[
            stat("getInstance", "(I)Ljava/awt/AlphaComposite;", |a, c, _| {
                instance(c, ALPHA_COMPOSITE, AWT_DESC, 12, int_arg(a, 0), 1.0)
            }),
            stat("getInstance", "(IF)Ljava/awt/AlphaComposite;", |a, c, _| {
                instance(c, ALPHA_COMPOSITE, AWT_DESC, 12, int_arg(a, 0), float_arg(a, 1))
            }),
            m("getRule", "()I", |a, c, _| int_field(a, c, "rule")),
            m("getAlpha", "()F", get_alpha),
            m("derive", "(I)Ljava/awt/AlphaComposite;", |a, c, _| {
                let alpha = fget_f32(c.machine(), recv(a, "AlphaComposite.derive")?, "alpha")?;
                instance(c, ALPHA_COMPOSITE, AWT_DESC, 12, int_arg(a, 1), alpha)
            }),
            m("derive", "(F)Ljava/awt/AlphaComposite;", |a, c, _| {
                let rule = fget_i32(c.machine(), recv(a, "AlphaComposite.derive")?, "rule")?;
                instance(c, ALPHA_COMPOSITE, AWT_DESC, 12, rule, float_arg(a, 1))
            }),
            m("equals", "(Ljava/lang/Object;)Z", equals),
            m("hashCode", "()I", hash_code),
        ]),
    ClassDef::class(DVB_ALPHA_COMPOSITE, "java/lang/Object")
        .fields(&[
            int("CLEAR", 1),
            int("SRC", 2),
            int("SRC_OVER", 3),
            int("DST_OVER", 4),
            int("SRC_IN", 5),
            int("DST_IN", 6),
            int("SRC_OUT", 7),
            int("DST_OUT", 8),
            constant("Clear", DVB_DESC),
            constant("Src", DVB_DESC),
            constant("SrcOver", DVB_DESC),
            constant("DstOver", DVB_DESC),
            constant("SrcIn", DVB_DESC),
            constant("DstIn", DVB_DESC),
            constant("SrcOut", DVB_DESC),
            constant("DstOut", DVB_DESC),
            field("rule", "I"),
            field("alpha", "F"),
        ])
        .clinit(|c| constants(c, DVB_ALPHA_COMPOSITE, DVB_DESC, 8))
        .methods(&[
            stat("getInstance", "(I)Lorg/dvb/ui/DVBAlphaComposite;", |a, c, _| {
                instance(c, DVB_ALPHA_COMPOSITE, DVB_DESC, 8, int_arg(a, 0), 1.0)
            }),
            stat("getInstance", "(IF)Lorg/dvb/ui/DVBAlphaComposite;", |a, c, _| {
                instance(c, DVB_ALPHA_COMPOSITE, DVB_DESC, 8, int_arg(a, 0), float_arg(a, 1))
            }),
            m("getRule", "()I", |a, c, _| int_field(a, c, "rule")),
            m("getAlpha", "()F", get_alpha),
            m("equals", "(Ljava/lang/Object;)Z", equals),
            m("hashCode", "()I", hash_code),
        ]),
];

/// Constant names in rule order, starting at rule 1.
const NAMES: [&str; 12] = [
    "Clear", "Src", "SrcOver", "DstOver", "SrcIn", "DstIn", "SrcOut", "DstOut", "Dst", "SrcAtop",
    "DstAtop", "Xor",
];

fn constants(
    c: &mut NativeCtx<'_>,
    class: &str,
    desc: &str,
    count: usize,
) -> Result<(), JavaFault> {
    for (i, name) in NAMES.iter().take(count).enumerate() {
        let o = create(c.machine(), class, i as i32 + 1, 1.0)?;
        c.set_static(class, name, desc, Value::Ref(o))?;
    }
    Ok(())
}

fn create(machine: &mut Machine, class: &str, rule: i32, alpha: f32) -> Result<JRef, JavaFault> {
    let o = natutil::alloc(machine, class)?;
    fset(machine, o, "rule", "I", Value::Int(rule))?;
    fset(machine, o, "alpha", "F", Value::Float(alpha))?;
    Ok(o)
}

/// Applications compare the shared constants by identity, so full alpha returns those.
fn instance(
    c: &mut NativeCtx<'_>,
    class: &str,
    desc: &str,
    count: i32,
    rule: i32,
    alpha: f32,
) -> Ret {
    if !(1..=count).contains(&rule) {
        return Err(JavaFault::IllegalArgumentException { what: "unknown composite rule".into() });
    }
    if !(0.0..=1.0).contains(&alpha) {
        return Err(JavaFault::IllegalArgumentException {
            what: "alpha value out of range".into(),
        });
    }
    if alpha == 1.0 {
        c.ensure_class_initialized(class)?;
        return Ok(Some(c.get_static(class, NAMES[rule as usize - 1], desc)?));
    }
    Ok(Some(Value::Ref(create(c.machine(), class, rule, alpha)?)))
}

pub fn read(machine: &mut Machine, o: JRef) -> Result<Composite, JavaFault> {
    let rule = Rule::from_awt(fget_i32(machine, o, "rule")?).ok_or_else(|| {
        JavaFault::IllegalArgumentException { what: "unknown composite rule".into() }
    })?;
    Ok(Composite { rule, alpha: fget_f32(machine, o, "alpha")? })
}

/// Convert between the AWT and DVB classes.
pub fn convert(c: &mut NativeCtx<'_>, o: JRef, dvb: bool) -> Ret {
    if o.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let rule = fget_i32(c.machine(), o, "rule")?;
    let alpha = fget_f32(c.machine(), o, "alpha")?;
    if dvb {
        instance(c, DVB_ALPHA_COMPOSITE, DVB_DESC, 8, rule, alpha)
    } else {
        instance(c, ALPHA_COMPOSITE, AWT_DESC, 12, rule, alpha)
    }
}

pub fn src_over(c: &mut NativeCtx<'_>) -> Ret {
    instance(c, ALPHA_COMPOSITE, AWT_DESC, 12, 3, 1.0)
}

fn float_arg(a: &[Value], i: usize) -> f32 {
    match a.get(i) {
        Some(Value::Float(f)) => *f,
        _ => 0.0,
    }
}

fn get_alpha(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    Ok(Some(Value::Float(fget_f32(c.machine(), recv(a, "getAlpha")?, "alpha")?)))
}

fn equals(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, other) = (recv(a, "equals")?, ref_arg(a, 1));
    let same = !other.is_null()
        && c.dotted_type_name(this) == c.dotted_type_name(other)
        && fget_i32(c.machine(), this, "rule")? == fget_i32(c.machine(), other, "rule")?
        && fget_f32(c.machine(), this, "alpha")? == fget_f32(c.machine(), other, "alpha")?;
    Ok(Some(Value::Int(same as i32)))
}

fn hash_code(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "hashCode")?;
    let alpha = fget_f32(c.machine(), this, "alpha")?.to_bits() as i32;
    let rule = fget_i32(c.machine(), this, "rule")?;
    Ok(Some(Value::Int(alpha.wrapping_mul(31).wrapping_add(rule))))
}
