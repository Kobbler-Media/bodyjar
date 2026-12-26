//! `HAnimateLook`: draws the current picture of an animation.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::list;
use crate::natutil::{int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, ClassDef, Ret};

use super::fields::is_a;
use super::{draw, graphiclook, look};

pub const LOOK: &str = "org/havi/ui/HAnimateLook";
const PICTURES: &str = "[Ljava/awt/Image;";

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(LOOK, "java/lang/Object")
    .implements(&["org/havi/ui/HExtendedLook"])
    .with(&[&look::BASE])
    .methods(&[
        m("fillBackground", look::DRAW, look::fill_content),
        m("renderVisible", look::DRAW, render),
    ])];

fn render(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, g, v) = (recv(a, "HAnimateLook.renderVisible")?, ref_arg(a, 1), ref_arg(a, 2));
    let all = look::content(c, v, int_arg(a, 3), ("getAnimateContent", "(I)[Ljava/awt/Image;"))?;
    let all = list::array_items(c.machine(), all);
    let at = if is_a(c, v, "org/havi/ui/HAnimateEffect")? {
        int_arg(&[c.call_method(v, "getPosition", "()I", &[])?], 0)
    } else {
        0
    };
    let Some(img) = all.get((at.max(0) as usize).min(all.len().saturating_sub(1))) else {
        return Ok(None);
    };
    if let (false, Some(area)) = (img.is_null(), look::content_area(c, this, v)?) {
        graphiclook::draw_in(c, s, g, *img, v, area)?;
    }
    Ok(None)
}

/// The size that fits every picture of every state.
pub fn natural_size(
    c: &mut NativeCtx<'_>,
    s: &Session,
    v: JRef,
) -> Result<Option<(i32, i32)>, JavaFault> {
    look::over_states(c, v, |c, o| {
        if !is_a(c, o, PICTURES)? {
            return Ok(None);
        }
        let mut best: Option<(i32, i32)> = None;
        for img in list::array_items(c.machine(), o) {
            if let Some((w, h)) = draw::image_size(c, s, img)? {
                let (bw, bh) = best.unwrap_or((0, 0));
                best = Some((bw.max(w), bh.max(h)));
            }
        }
        Ok(best)
    })
}
