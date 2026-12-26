//! `HStaticIcon`, `HIcon`, `HGraphicButton` and `HToggleButton`.

use bdj_vm::native::NativeCtx;
use bdj_vm::Value;

use crate::natutil::{fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, ClassDef, Mixin, Ret};

use super::component::bounds_arg;
use super::look::look_accessors;
use super::navigate::{ACTIONABLE, NAVIGABLE, NAVIGATION_EVENTS, SWITCHABLE};
use super::visible::{self, ACTIONED, FIRST_STATE, FOCUSED};
use super::{graphiclook, look, toggle};

const STATIC: &str = "org/havi/ui/HStaticIcon";
const ICON: &str = "org/havi/ui/HIcon";
const BUTTON: &str = "org/havi/ui/HGraphicButton";
const TOGGLE: &str = "org/havi/ui/HToggleButton";

const FOCUSED_STATE: i32 = FIRST_STATE | FOCUSED;
const ACTIONED_STATE: i32 = FIRST_STATE | ACTIONED;
const ACTIONED_FOCUSED_STATE: i32 = FIRST_STATE | ACTIONED | FOCUSED;

static STATIC_LOOK: Mixin = look_accessors!(STATIC, "org/havi/ui/HGraphicLook");
static ICON_LOOK: Mixin = look_accessors!(ICON, "org/havi/ui/HGraphicLook");
static BUTTON_LOOK: Mixin = look_accessors!(BUTTON, "org/havi/ui/HGraphicLook");
static TOGGLE_LOOK: Mixin = look_accessors!(TOGGLE, "org/havi/ui/HGraphicLook");

pub static CLASSES: [ClassDef; 4] = [
    ClassDef::class(STATIC, visible::VISIBLE)
        .implements(&["org/havi/ui/HNoInputPreferred"])
        .with(&[&STATIC_LOOK])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, STATIC, 0, None)),
            m("<init>", "(Ljava/awt/Image;)V", |a, c, s| init(a, c, s, STATIC, 1, None)),
            m("<init>", "(Ljava/awt/Image;IIII)V", |a, c, s| init(a, c, s, STATIC, 1, Some(2))),
            m("setLook", "(Lorg/havi/ui/HLook;)V", |a, c, s| visible::set_look(a, c, s, graphiclook::LOOK)),
        ]),
    ClassDef::class(ICON, STATIC)
        .implements(&["org/havi/ui/HNavigable"])
        .with(&[&ICON_LOOK, &NAVIGABLE, &NAVIGATION_EVENTS])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, ICON, 0, None)),
            m("<init>", "(Ljava/awt/Image;)V", |a, c, s| init(a, c, s, ICON, 1, None)),
            m("<init>", "(Ljava/awt/Image;IIII)V", |a, c, s| init(a, c, s, ICON, 1, Some(2))),
            m("<init>", "(Ljava/awt/Image;Ljava/awt/Image;IIII)V", |a, c, s| {
                init(a, c, s, ICON, 2, Some(3))
            }),
        ]),
    ClassDef::class(BUTTON, ICON)
        .implements(&["org/havi/ui/HActionable"])
        .with(&[&BUTTON_LOOK, &ACTIONABLE])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, BUTTON, 0, None)),
            m("<init>", "(Ljava/awt/Image;)V", |a, c, s| init(a, c, s, BUTTON, 1, None)),
            m("<init>", "(Ljava/awt/Image;IIII)V", |a, c, s| init(a, c, s, BUTTON, 1, Some(2))),
            m("<init>", "(Ljava/awt/Image;Ljava/awt/Image;Ljava/awt/Image;)V", |a, c, s| {
                init(a, c, s, BUTTON, 3, None)
            }),
            m("<init>", "(Ljava/awt/Image;Ljava/awt/Image;Ljava/awt/Image;IIII)V", |a, c, s| {
                init(a, c, s, BUTTON, 3, Some(4))
            }),
        ]),
    ClassDef::class(TOGGLE, BUTTON)
        .implements(&["org/havi/ui/HSwitchable"])
        .with(&[&TOGGLE_LOOK, &SWITCHABLE, &toggle::MEMBER])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, TOGGLE, 0, None)),
            m("<init>", "(Ljava/awt/Image;)V", |a, c, s| init(a, c, s, TOGGLE, 1, None)),
            m("<init>", "(Ljava/awt/Image;IIII)V", |a, c, s| init(a, c, s, TOGGLE, 1, Some(2))),
            m("<init>", "(Ljava/awt/Image;IIIIZ)V", |a, c, s| init_toggle(a, c, s, 1, Some(2))),
            m("<init>", "(Ljava/awt/Image;IIIIZLorg/havi/ui/HToggleGroup;)V", |a, c, s| {
                init_toggle(a, c, s, 1, Some(2))
            }),
            m("<init>", "(Ljava/awt/Image;ZLorg/havi/ui/HToggleGroup;)V", |a, c, s| init_toggle(a, c, s, 1, None)),
            m("<init>", "(Ljava/awt/Image;Ljava/awt/Image;Ljava/awt/Image;Ljava/awt/Image;Z)V", |a, c, s| {
                init_toggle(a, c, s, 4, None)
            }),
            m("<init>", "(Ljava/awt/Image;Ljava/awt/Image;Ljava/awt/Image;Ljava/awt/Image;ZLorg/havi/ui/HToggleGroup;)V", |a, c, s| {
                init_toggle(a, c, s, 4, None)
            }),
            m("<init>", "(Ljava/awt/Image;Ljava/awt/Image;Ljava/awt/Image;Ljava/awt/Image;IIIIZ)V", |a, c, s| {
                init_toggle(a, c, s, 4, Some(5))
            }),
            m("<init>", "(Ljava/awt/Image;Ljava/awt/Image;Ljava/awt/Image;Ljava/awt/Image;IIIIZLorg/havi/ui/HToggleGroup;)V", |a, c, s| {
                init_toggle(a, c, s, 4, Some(5))
            }),
        ]),
];

/// Constructor arguments: `images` images, then the bounds if any.
fn init(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    class: &'static str,
    images: usize,
    bounds: Option<usize>,
) -> Ret {
    let this = recv(a, "HStaticIcon.<init>")?;
    let look = look::default_look(c, s, class, graphiclook::LOOK)?;
    visible::init(c, this, look, bounds.map_or([0; 4], |i| bounds_arg(a, i)))?;
    // The fourth image is the one for a switched-on button without the focus.
    let states: [&[i32]; 4] = [
        &[FIRST_STATE],
        &[FOCUSED_STATE],
        if images == 4 { &[ACTIONED_FOCUSED_STATE] } else { &[ACTIONED_STATE, ACTIONED_FOCUSED_STATE] },
        &[ACTIONED_STATE],
    ];
    for (i, states) in states.iter().enumerate().take(images) {
        visible::fill_content(c, this, ref_arg(a, i + 1), states)?;
    }
    Ok(None)
}

fn init_toggle(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    images: usize,
    bounds: Option<usize>,
) -> Ret {
    init(a, c, s, TOGGLE, images, bounds)?;
    let this = recv(a, "HToggleButton.<init>")?;
    let on = bounds.map_or(images + 1, |i| i + 4);
    if int_arg(a, on) != 0 {
        fset(c.machine(), this, "state", "I", Value::Int(ACTIONED_STATE))?;
    }
    toggle::join(c, this, ref_arg(a, on + 1))
}
