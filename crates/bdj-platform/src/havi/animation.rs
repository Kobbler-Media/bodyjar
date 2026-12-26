//! `HStaticAnimation` and `HAnimation`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::natutil::{int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, ClassDef, Mixin, Ret};

use super::component::bounds_arg;
use super::effect::{Settings, EFFECT};
use super::look::look_accessors;
use super::navigate::{NAVIGABLE, NAVIGATION_EVENTS};
use super::visible::{self, FIRST_STATE, FOCUSED, STATES};
use super::{animatelook, look};

const STATIC: &str = "org/havi/ui/HStaticAnimation";
const ANIMATION: &str = "org/havi/ui/HAnimation";

static STATIC_LOOK: Mixin = look_accessors!(STATIC, "org/havi/ui/HAnimateLook");
static ANIMATION_LOOK: Mixin = look_accessors!(ANIMATION, "org/havi/ui/HAnimateLook");

pub static CLASSES: [ClassDef; 2] = [
    ClassDef::class(STATIC, visible::VISIBLE)
        .implements(&["org/havi/ui/HNoInputPreferred", "org/havi/ui/HAnimateEffect"])
        .with(&[&STATIC_LOOK, &EFFECT])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, STATIC, 0, None)),
            m("<init>", "([Ljava/awt/Image;III)V", |a, c, s| init(a, c, s, STATIC, 1, None)),
            m("<init>", "([Ljava/awt/Image;IIIIIII)V", |a, c, s| init(a, c, s, STATIC, 1, Some(5))),
            m("setLook", "(Lorg/havi/ui/HLook;)V", |a, c, s| visible::set_look(a, c, s, animatelook::LOOK)),
        ]),
    ClassDef::class(ANIMATION, STATIC)
        .implements(&["org/havi/ui/HNavigable"])
        .with(&[&ANIMATION_LOOK, &NAVIGABLE, &NAVIGATION_EVENTS])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, ANIMATION, 0, None)),
            m("<init>", "([Ljava/awt/Image;III)V", |a, c, s| init(a, c, s, ANIMATION, 1, None)),
            m("<init>", "([Ljava/awt/Image;IIIIIII)V", |a, c, s| {
                init(a, c, s, ANIMATION, 1, Some(5))
            }),
            m("<init>", "([Ljava/awt/Image;[Ljava/awt/Image;III)V", |a, c, s| {
                init(a, c, s, ANIMATION, 2, None)
            }),
            m("<init>", "([Ljava/awt/Image;[Ljava/awt/Image;IIIIIII)V", |a, c, s| {
                init(a, c, s, ANIMATION, 2, Some(6))
            }),
        ]),
];

/// Constructor arguments: `sets` picture arrays, delay, play mode, repeat count, bounds.
fn init(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    class: &'static str,
    sets: usize,
    bounds: Option<usize>,
) -> Ret {
    let this = recv(a, "HStaticAnimation.<init>")?;
    let look = look::default_look(c, s, class, animatelook::LOOK)?;
    visible::init(c, this, look, bounds.map_or([0; 4], |i| bounds_arg(a, i)))?;
    let mut settings = Settings::default();
    if sets > 0 {
        visible::fill_content(c, this, ref_arg(a, 1), &[FIRST_STATE])?;
        settings = Settings::new(int_arg(a, sets + 1), int_arg(a, sets + 2), int_arg(a, sets + 3))?;
    }
    if sets > 1 {
        let focused: Vec<i32> =
            (FIRST_STATE..FIRST_STATE + STATES).filter(|s| s & FOCUSED != 0).collect();
        visible::fill_content(c, this, ref_arg(a, 2), &focused)?;
    }
    settings.store(c.machine(), this)?;
    Ok(None)
}

/// The number of pictures for the current state.
pub fn length(c: &mut NativeCtx<'_>, this: JRef) -> Result<i32, JavaFault> {
    let state = visible::state(c, this)?;
    let all = look::content(c, this, state, ("getAnimateContent", "(I)[Ljava/awt/Image;"))?;
    if all.is_null() { Ok(0) } else { Ok(c.machine().arr_len_of(all)? as i32) }
}
