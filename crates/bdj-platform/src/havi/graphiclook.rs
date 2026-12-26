use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component;
use crate::natutil::{fget_i32, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, prot_stat, ClassDef, Ret};

use super::fields::is_a;
use super::look::{self, Edges};
use super::draw;

pub const LOOK: &str = "org/havi/ui/HGraphicLook";

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(LOOK, "java/lang/Object")
    .implements(&["org/havi/ui/HExtendedLook"])
    .with(&[&look::BASE])
    .methods(&[
        m("fillBackground", look::DRAW, look::fill_content),
        m("renderVisible", look::DRAW, render),
        prot_stat(
            "drawImage",
            "(Ljava/awt/Graphics;Ljava/awt/Image;Lorg/havi/ui/HVisible;Ljava/awt/Insets;)Z",
            |a, c, s| {
                let e = Edges::read(c, ref_arg(a, 3))?;
                let own = component::geometry(c.machine(), ref_arg(a, 2))?;
                let area = e.inside(own.w, own.h);
                let drawn = draw_in(c, s, ref_arg(a, 0), ref_arg(a, 1), ref_arg(a, 2), area)?;
                Ok(Some(Value::Int(drawn as i32)))
            },
        ),
    ])];

fn render(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, g, v) = (recv(a, "HGraphicLook.renderVisible")?, ref_arg(a, 1), ref_arg(a, 2));
    let img = look::content(c, v, int_arg(a, 3), ("getGraphicContent", "(I)Ljava/awt/Image;"))?;
    if let (false, Some(area)) = (img.is_null(), look::content_area(c, this, v)?) {
        draw_in(c, s, g, img, v, area)?;
    }
    Ok(None)
}

/// Draw an image into a widget's area under its alignment and resize modes.
pub fn draw_in(
    c: &mut NativeCtx<'_>,
    s: &Session,
    g: JRef,
    img: JRef,
    v: JRef,
    area: [i32; 4],
) -> Result<bool, JavaFault> {
    if area[2] <= 0 || area[3] <= 0 {
        return Ok(false);
    }
    let Some(size) = draw::image_size(c, s, img)? else { return Ok(false) };
    let mut option = |name| fget_i32(c.machine(), v, name);
    let align = (option("halign")?, option("valign")?);
    let resize = option("resizeMode")?;
    draw::image(c, g, img, draw::place(area, size, align, resize), v)
}

/// The size that fits the image of every state.
pub fn natural_size(
    c: &mut NativeCtx<'_>,
    s: &Session,
    v: JRef,
) -> Result<Option<(i32, i32)>, JavaFault> {
    look::over_states(c, v, |c, o| {
        if is_a(c, o, "java/awt/Image")? { draw::image_size(c, s, o) } else { Ok(None) }
    })
}
