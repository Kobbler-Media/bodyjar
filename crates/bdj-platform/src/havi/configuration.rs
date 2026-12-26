//! `HScreenConfiguration` and the graphics and video kinds of it.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component::{geometry, visible_bounds};
use crate::awt::{color, geom, list};
use crate::gui::{self, paint};
use crate::natutil::{alloc, fget_i32, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, m, nop, prot, zero, ClassDef, Ret};

use super::shapes::{new_screen_rect, read_screen_rect, screen_rect};
use super::template::template_for;

/// The superclass of every configuration.
pub const CONFIGURATION: &str = "org/havi/ui/HScreenConfiguration";

pub static CLASSES: [ClassDef; 3] = [
    ClassDef::abstract_class(CONFIGURATION, "java/lang/Object")
        .fields(&[
            field("width", "I"),
            field("height", "I"),
            field("aspectX", "I"),
            field("aspectY", "I"),
        ])
        .methods(&[
            m("getPixelResolution", "()Ljava/awt/Dimension;", |a, c, _| pair(a, c, "width", "height")),
            m("getPixelAspectRatio", "()Ljava/awt/Dimension;", |a, c, _| pair(a, c, "aspectX", "aspectY")),
            m("getFlickerFilter", "()Z", zero),
            m("getInterlaced", "()Z", zero),
            m("getScreenArea", "()Lorg/havi/ui/HScreenRectangle;", |_, c, _| {
                Ok(Some(Value::Ref(new_screen_rect(c.machine(), [0.0, 0.0, 1.0, 1.0])?)))
            }),
            m("getOffset", "(Lorg/havi/ui/HScreenConfiguration;)Ljava/awt/Dimension;", |_, c, _| {
                Ok(Some(Value::Ref(geom::new_dimension(c.machine(), 0, 0)?)))
            }),
            m("convertTo", "(Lorg/havi/ui/HScreenConfiguration;Ljava/awt/Point;)Ljava/awt/Point;", convert_to),
        ]),
    ClassDef::class("org/havi/ui/HGraphicsConfiguration", CONFIGURATION).methods(&[
            prot("<init>", "()V", nop),
            m("getDevice", "()Lorg/havi/ui/HGraphicsDevice;", |_, c, s| {
                Ok(Some(Value::Ref(gui::singleton(c.machine(), s, "org/havi/ui/HGraphicsDevice")?)))
            }),
            m("getConfigTemplate", "()Lorg/havi/ui/HGraphicsConfigTemplate;", |a, c, _| {
                template_for(a, c, "org/havi/ui/HGraphicsConfigTemplate")
            }),
            m("getComponentHScreenRectangle", "(Ljava/awt/Component;)Lorg/havi/ui/HScreenRectangle;", component_area),
            m("getPixelCoordinatesHScreenRectangle", "(Lorg/havi/ui/HScreenRectangle;Ljava/awt/Container;)Ljava/awt/Rectangle;", pixel_area),
            m("getCompatibleImage", "(Ljava/awt/Image;Lorg/havi/ui/HImageHints;)Ljava/awt/Image;", |a, _, _| {
                Ok(Some(Value::Ref(ref_arg(a, 1))))
            }),
            m("getAllFonts", "()[Ljava/awt/Font;", |_, c, _| {
                let mut fonts = Vec::new();
                for n in ["Dialog", "SansSerif", "Serif", "Monospaced"] {
                    fonts.push(crate::awt::font::new_font(c, n, 0, 12, 0)?);
                }
                Ok(Some(Value::Ref(list::new_array(c.machine(), "java/awt/Font", &fonts)?)))
            }),
            m("getPunchThroughToBackgroundColor", "(I)Ljava/awt/Color;", |a, c, _| punch(c, JRef::NULL, int_arg(a, 1))),
            m("getPunchThroughToBackgroundColor", "(ILorg/havi/ui/HVideoDevice;)Ljava/awt/Color;", |a, c, _| punch(c, JRef::NULL, int_arg(a, 1))),
            m("getPunchThroughToBackgroundColor", "(Ljava/awt/Color;I)Ljava/awt/Color;", |a, c, _| punch(c, ref_arg(a, 1), int_arg(a, 2))),
            m("getPunchThroughToBackgroundColor", "(Ljava/awt/Color;ILorg/havi/ui/HVideoDevice;)Ljava/awt/Color;", |a, c, _| punch(c, ref_arg(a, 1), int_arg(a, 2))),
            m("dispose", "(Ljava/awt/Color;)V", nop),
    ]),
    ClassDef::class("org/havi/ui/HVideoConfiguration", CONFIGURATION).methods(&[
            prot("<init>", "()V", nop),
            m("getDevice", "()Lorg/havi/ui/HVideoDevice;", |_, c, s| {
                Ok(Some(Value::Ref(gui::singleton(c.machine(), s, "org/havi/ui/HVideoDevice")?)))
            }),
            m("getConfigTemplate", "()Lorg/havi/ui/HVideoConfigTemplate;", |a, c, _| {
                template_for(a, c, "org/havi/ui/HVideoConfigTemplate")
            }),
    ]),
];

fn pair(a: &[Value], c: &mut NativeCtx<'_>, x: &str, y: &str) -> Ret {
    let this = recv(a, x)?;
    let (x, y) = (fget_i32(c.machine(), this, x)?, fget_i32(c.machine(), this, y)?);
    Ok(Some(Value::Ref(geom::new_dimension(c.machine(), x, y)?)))
}

fn convert_to(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, to, at) = (recv(a, "convertTo")?, ref_arg(a, 1), ref_arg(a, 2));
    if to.is_null() || at.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let machine = c.machine();
    let mut out = [0i32; 2];
    for (o, (axis, size)) in out.iter_mut().zip([("x", "width"), ("y", "height")]) {
        let v = i64::from(fget_i32(machine, at, axis)?);
        let (from, to) = (fget_i32(machine, this, size)?, fget_i32(machine, to, size)?);
        *o = (v * i64::from(to) / i64::from(from.max(1))) as i32;
    }
    Ok(Some(Value::Ref(geom::new_point(machine, out[0], out[1])?)))
}

fn component_area(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (machine, o) = (c.machine(), ref_arg(a, 1));
    if o.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    if paint::scene_of(machine, s, o).is_none() {
        return Ok(Some(Value::Ref(JRef::NULL)));
    }
    let (at, _) = visible_bounds(machine, o);
    let g = geometry(machine, o)?;
    Ok(Some(Value::Ref(screen_rect(machine, s, [at.0, at.1, g.w, g.h])?)))
}

fn pixel_area(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (machine, container) = (c.machine(), ref_arg(a, 2));
    if container.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let [x, y, w, h] = read_screen_rect(machine, ref_arg(a, 1))?;
    let (sw, sh) = gui::screen_size(s);
    let nearest = |share: f32, size: i32| (share * size as f32).round() as i32;
    let ((ox, oy), _) = visible_bounds(machine, container);
    let (x, y) = (nearest(x, sw).saturating_sub(ox), nearest(y, sh).saturating_sub(oy));
    Ok(Some(Value::Ref(geom::new_rectangle(machine, x, y, nearest(w, sw), nearest(h, sh))?)))
}

/// A colour that leaves `percentage` of itself over the video.
fn punch(c: &mut NativeCtx<'_>, base: JRef, percentage: i32) -> Ret {
    let rgb = if base.is_null() { 0 } else { color::argb_of(c.machine(), base)? & 0xFF_FFFF };
    let alpha = percentage.clamp(0, 100) * 255 / 100;
    let o = alloc(c.machine(), color::DVB_COLOR)?;
    fset(c.machine(), o, "argb", "I", Value::Int(alpha << 24 | rgb))?;
    Ok(Some(Value::Ref(o)))
}
