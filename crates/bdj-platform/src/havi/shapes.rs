//! `HScreenRectangle`, `HScreenPoint` and `HScreenDimension`: shares of the screen; and
//! `HImageHints`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::gui;
use crate::natutil::{alloc, fget_f32, fset, int_arg, recv};
use crate::session::Session;
use crate::table::{field, int, m, pub_field, ClassDef, Ret};

const RECTANGLE: &str = "org/havi/ui/HScreenRectangle";
const SIDES: [&str; 4] = ["x", "y", "width", "height"];

pub static CLASSES: [ClassDef; 4] = [
    ClassDef::class(RECTANGLE, "java/lang/Object")
        .fields(&[pub_field("x", "F"), pub_field("y", "F"), pub_field("width", "F"), pub_field("height", "F")])
        .methods(&[
            m("<init>", "(FFFF)V", |a, c, _| floats(a, c, &["x", "y", "width", "height"])),
            m("setLocation", "(FF)V", |a, c, _| floats(a, c, &["x", "y"])),
            m("setSize", "(FF)V", |a, c, _| floats(a, c, &["width", "height"])),
        ]),
    ClassDef::class("org/havi/ui/HScreenPoint", "java/lang/Object")
        .fields(&[pub_field("x", "F"), pub_field("y", "F")])
        .methods(&[
            m("<init>", "(FF)V", |a, c, _| floats(a, c, &["x", "y"])),
            m("setLocation", "(FF)V", |a, c, _| floats(a, c, &["x", "y"])),
        ]),
    ClassDef::class("org/havi/ui/HScreenDimension", "java/lang/Object")
        .fields(&[pub_field("width", "F"), pub_field("height", "F")])
        .methods(&[
            m("<init>", "(FF)V", |a, c, _| floats(a, c, &["width", "height"])),
            m("setSize", "(FF)V", |a, c, _| floats(a, c, &["width", "height"])),
        ]),
    ClassDef::class("org/havi/ui/HImageHints", "java/lang/Object")
        .fields(&[
            int("NATURAL_IMAGE", 1),
            int("CARTOON", 2),
            int("BUSINESS_GRAPHICS", 3),
            int("LINE_ART", 4),
            field("type", "I"),
        ])
        .methods(&[
            m("<init>", "()V", |a, c, _| {
                fset(c.machine(), recv(a, "HImageHints.<init>")?, "type", "I", Value::Int(1))?;
                Ok(None)
            }),
            m("setType", "(I)V", |a, c, _| {
                fset(c.machine(), recv(a, "HImageHints.setType")?, "type", "I", Value::Int(int_arg(a, 1)))?;
                Ok(None)
            }),
            m("getType", "()I", |a, c, _| crate::awt::component::int_field(a, c, "type")),
        ]),
];

fn floats(a: &[Value], c: &mut NativeCtx<'_>, names: &[&str]) -> Ret {
    let this = recv(a, "<init>")?;
    for (n, v) in names.iter().zip(&a[1..]) {
        fset(c.machine(), this, n, "F", v.clone())?;
    }
    Ok(None)
}

pub fn new_screen_rect(machine: &mut Machine, r: [f32; 4]) -> Result<JRef, JavaFault> {
    let o = alloc(machine, RECTANGLE)?;
    for (n, v) in SIDES.into_iter().zip(r) {
        fset(machine, o, n, "F", Value::Float(v))?;
    }
    Ok(o)
}

/// Plane pixels as an `HScreenRectangle`.
pub fn screen_rect(
    machine: &mut Machine,
    s: &Session,
    [x, y, w, h]: [i32; 4],
) -> Result<JRef, JavaFault> {
    let (sw, sh) = gui::screen_size(s);
    let (sw, sh) = (sw as f32, sh as f32);
    new_screen_rect(machine, [x as f32 / sw, y as f32 / sh, w as f32 / sw, h as f32 / sh])
}

pub fn read_screen_rect(machine: &mut Machine, r: JRef) -> Result<[f32; 4], JavaFault> {
    if r.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let mut out = [0.0; 4];
    for (o, n) in out.iter_mut().zip(SIDES) {
        *o = fget_f32(machine, r, n)?;
    }
    Ok(out)
}
