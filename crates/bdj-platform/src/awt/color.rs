//! `java.awt.Color`, `javax.tv.graphics.AlphaColor` and `org.dvb.ui.DVBColor`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::natutil::{self, fget_i32, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{constant, field, m, stat, ClassDef, Ret};

pub const COLOR: &str = "java/awt/Color";
pub const DVB_COLOR: &str = "org/dvb/ui/DVBColor";
const ALPHA_COLOR: &str = "javax/tv/graphics/AlphaColor";
const DESC: &str = "Ljava/awt/Color;";

const NAMED: [(&str, i32); 13] = [
    ("white", 0xFFFFFF),
    ("lightGray", 0xC0C0C0),
    ("gray", 0x808080),
    ("darkGray", 0x404040),
    ("black", 0x000000),
    ("red", 0xFF0000),
    ("pink", 0xFFAFAF),
    ("orange", 0xFFC800),
    ("yellow", 0xFFFF00),
    ("green", 0x00FF00),
    ("magenta", 0xFF00FF),
    ("cyan", 0x00FFFF),
    ("blue", 0x0000FF),
];

pub static CLASSES: [ClassDef; 3] = [
    ClassDef::class(COLOR, "java/lang/Object")
        .implements(&["java/io/Serializable"])
        .fields(&[
            constant("white", DESC),
            constant("lightGray", DESC),
            constant("gray", DESC),
            constant("darkGray", DESC),
            constant("black", DESC),
            constant("red", DESC),
            constant("pink", DESC),
            constant("orange", DESC),
            constant("yellow", DESC),
            constant("green", DESC),
            constant("magenta", DESC),
            constant("cyan", DESC),
            constant("blue", DESC),
            constant("WHITE", DESC),
            constant("LIGHT_GRAY", DESC),
            constant("GRAY", DESC),
            constant("DARK_GRAY", DESC),
            constant("BLACK", DESC),
            constant("RED", DESC),
            constant("PINK", DESC),
            constant("ORANGE", DESC),
            constant("YELLOW", DESC),
            constant("GREEN", DESC),
            constant("MAGENTA", DESC),
            constant("CYAN", DESC),
            constant("BLUE", DESC),
            field("argb", "I"),
        ])
        .delegates(&[&super::members::color::COLOR])
        .clinit(named_colours)
        .methods(&[
            m("<init>", "(I)V", init_rgb),
            m("<init>", "(IZ)V", init_argb),
            m("<init>", "(III)V", init_components),
            m("<init>", "(IIII)V", init_components),
            m("<init>", "(FFF)V", init_floats),
            m("<init>", "(FFFF)V", init_floats),
            m("getRGB", "()I", |a, c, _| part(a, c, 0, -1)),
            m("getRed", "()I", |a, c, _| part(a, c, 16, 0xFF)),
            m("getGreen", "()I", |a, c, _| part(a, c, 8, 0xFF)),
            m("getBlue", "()I", |a, c, _| part(a, c, 0, 0xFF)),
            m("getAlpha", "()I", |a, c, _| part(a, c, 24, 0xFF)),
            m("brighter", "()Ljava/awt/Color;", |a, c, _| {
                shade(a, c, |v| if v < 3 { if v == 0 { 0 } else { 4 } } else { (v * 10 / 7).min(255) })
            }),
            m("darker", "()Ljava/awt/Color;", |a, c, _| shade(a, c, |v| v * 7 / 10)),
            m("hashCode", "()I", |a, c, _| part(a, c, 0, -1)),
            m("equals", "(Ljava/lang/Object;)Z", equals),
            m("toString", "()Ljava/lang/String;", to_string),
            stat("decode", "(Ljava/lang/String;)Ljava/awt/Color;", decode),
        ]),
    ClassDef::class(ALPHA_COLOR, COLOR).methods(&[
        m("<init>", "(IZ)V", init_argb),
        m("<init>", "(IIII)V", init_components),
        m("<init>", "(FFFF)V", init_floats),
        m("<init>", "(Ljava/awt/Color;)V", init_copy),
        m("brighter", "()Ljava/awt/Color;", |a, c, _| {
            shade(a, c, |v| if v < 3 { if v == 0 { 0 } else { 4 } } else { (v * 10 / 7).min(255) })
        }),
    ]),
    ClassDef::class(DVB_COLOR, ALPHA_COLOR).methods(&[
        m("<init>", "(IZ)V", init_argb),
        m("<init>", "(IIII)V", init_components),
        m("<init>", "(FFFF)V", init_floats),
        m("<init>", "(Ljava/awt/Color;)V", init_copy),
        m("getAlpha", "()I", |a, c, _| part(a, c, 24, 0xFF)),
        m("getRGB", "()I", |a, c, _| part(a, c, 0, -1)),
    ]),
];

fn named_colours(c: &mut NativeCtx<'_>) -> Result<(), JavaFault> {
    for (name, rgb) in NAMED {
        let v = Value::Ref(new_color(c.machine(), rgb | OPAQUE)?);
        c.set_static(COLOR, name, DESC, v.clone())?;
        let upper = match name {
            "lightGray" => "LIGHT_GRAY".to_string(),
            "darkGray" => "DARK_GRAY".to_string(),
            n => n.to_uppercase(),
        };
        c.set_static(COLOR, &upper, DESC, v)?;
    }
    Ok(())
}

const OPAQUE: i32 = 0xFF00_0000u32 as i32;

pub fn new_color(machine: &mut Machine, argb: i32) -> Result<JRef, JavaFault> {
    let o = natutil::alloc(machine, COLOR)?;
    fset(machine, o, "argb", "I", Value::Int(argb))?;
    Ok(o)
}

pub fn argb_of(machine: &mut Machine, color: JRef) -> Result<i32, JavaFault> {
    fget_i32(machine, color, "argb")
}

fn store(a: &[Value], c: &mut NativeCtx<'_>, argb: i32) -> Ret {
    fset(c.machine(), recv(a, "Color.<init>")?, "argb", "I", Value::Int(argb))?;
    Ok(None)
}

fn init_rgb(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    store(a, c, int_arg(a, 1) | OPAQUE)
}

fn init_argb(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let v = int_arg(a, 1);
    store(a, c, if int_arg(a, 2) != 0 { v } else { v | OPAQUE })
}

fn init_components(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let alpha = if a.len() > 4 { int_arg(a, 4) } else { 255 };
    let parts = [alpha, int_arg(a, 1), int_arg(a, 2), int_arg(a, 3)];
    if parts.iter().any(|p| !(0..=255).contains(p)) {
        return Err(JavaFault::IllegalArgumentException {
            what: "Color parameter outside of expected range".into(),
        });
    }
    store(a, c, parts.iter().fold(0, |v, p| (v << 8) | p))
}

fn init_floats(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let mut ints = vec![a[0].clone()];
    for v in &a[1..] {
        let Value::Float(f) = v else { continue };
        ints.push(Value::Int(if (0.0..=1.0).contains(f) { (f * 255.0 + 0.5) as i32 } else { -1 }));
    }
    init_components(&ints, c, s)
}

fn init_copy(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let v = argb_of(c.machine(), ref_arg(a, 1))?;
    store(a, c, v)
}

fn part(a: &[Value], c: &mut NativeCtx<'_>, shift: u32, mask: i32) -> Ret {
    Ok(Some(Value::Int((argb_of(c.machine(), recv(a, "Color")?)? >> shift) & mask)))
}

fn shade(a: &[Value], c: &mut NativeCtx<'_>, f: fn(i32) -> i32) -> Ret {
    let this = recv(a, "Color")?;
    let v = argb_of(c.machine(), this)?;
    let ch = |s: u32| f((v >> s) & 0xFF) << s;
    let class = c.machine().runtime_type_name(this)?.replace('.', "/");
    let out = natutil::alloc(c.machine(), &class)?;
    let argb = (v & OPAQUE) | ch(16) | ch(8) | ch(0);
    fset(c.machine(), out, "argb", "I", Value::Int(argb))?;
    Ok(Some(Value::Ref(out)))
}

fn equals(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let other = ref_arg(a, 1);
    let theirs = if other.is_null() { None } else { argb_of(c.machine(), other).ok() };
    let same = theirs == Some(argb_of(c.machine(), recv(a, "Color.equals")?)?);
    Ok(Some(Value::Int(same as i32)))
}

fn to_string(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "Color.toString")?;
    let v = argb_of(c.machine(), this)?;
    let name = c.dotted_type_name(this);
    let text =
        format!("{name}[r={},g={},b={}]", (v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF);
    Ok(Some(Value::Ref(c.new_string(&text)?)))
}

fn decode(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let text = natutil::string_arg(c.machine(), a.first())?.ok_or(JavaFault::NullPointerException)?;
    let digits = text.trim_start_matches("0x").trim_start_matches("0X").trim_start_matches('#');
    let radix = if digits.len() == text.len() { 10 } else { 16 };
    let rgb = i32::from_str_radix(digits, radix)
        .map_err(|_| JavaFault::NumberFormatException { what: text.clone() })?;
    Ok(Some(Value::Ref(new_color(c.machine(), rgb | OPAQUE)?)))
}
