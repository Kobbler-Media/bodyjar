//! `HStaticText`, `HText` and `HTextButton`.

use bdj_vm::native::NativeCtx;
use bdj_vm::Value;

use crate::natutil::{fset, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, ClassDef, Mixin, Ret};

use super::component::bounds_arg;
use super::look::look_accessors;
use super::navigate::{ACTIONABLE, NAVIGABLE, NAVIGATION_EVENTS};
use super::visible::{self, FIRST_STATE, FOCUSED, STATES};
use super::{look, textlook};

const STATIC: &str = "org/havi/ui/HStaticText";
const TEXT: &str = "org/havi/ui/HText";
const BUTTON: &str = "org/havi/ui/HTextButton";

static STATIC_LOOK: Mixin = look_accessors!(STATIC, "org/havi/ui/HTextLook");
static TEXT_LOOK: Mixin = look_accessors!(TEXT, "org/havi/ui/HTextLook");
static BUTTON_LOOK: Mixin = look_accessors!(BUTTON, "org/havi/ui/HTextLook");

pub static CLASSES: [ClassDef; 3] = [
    ClassDef::class(STATIC, visible::VISIBLE)
        .implements(&["org/havi/ui/HNoInputPreferred"])
        .with(&[&STATIC_LOOK])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, STATIC, ARGS)),
            m("<init>", "(Ljava/lang/String;)V", |a, c, s| init(a, c, s, STATIC, ARGS)),
            m("<init>", "(Ljava/lang/String;IIII)V", |a, c, s| init(a, c, s, STATIC, ARGS.at(2))),
            m("<init>", "(Ljava/lang/String;Ljava/awt/Font;Ljava/awt/Color;Ljava/awt/Color;Lorg/havi/ui/HTextLayoutManager;)V", |a, c, s| {
                init(a, c, s, STATIC, ARGS.styled(2))
            }),
            m("<init>", "(Ljava/lang/String;IIIILjava/awt/Font;Ljava/awt/Color;Ljava/awt/Color;Lorg/havi/ui/HTextLayoutManager;)V", |a, c, s| {
                init(a, c, s, STATIC, ARGS.at(2).styled(6))
            }),
            m("setLook", "(Lorg/havi/ui/HLook;)V", |a, c, s| visible::set_look(a, c, s, textlook::LOOK)),
        ]),
    ClassDef::class(TEXT, STATIC)
        .implements(&["org/havi/ui/HNavigable"])
        .with(&[&TEXT_LOOK, &NAVIGABLE, &NAVIGATION_EVENTS])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, TEXT, ARGS)),
            m("<init>", "(Ljava/lang/String;)V", |a, c, s| init(a, c, s, TEXT, ARGS)),
            m("<init>", "(Ljava/lang/String;Ljava/lang/String;)V", |a, c, s| {
                init(a, c, s, TEXT, ARGS.focused(2))
            }),
            m("<init>", "(Ljava/lang/String;IIII)V", |a, c, s| init(a, c, s, TEXT, ARGS.at(2))),
            m("<init>", "(Ljava/lang/String;Ljava/lang/String;IIII)V", |a, c, s| {
                init(a, c, s, TEXT, ARGS.focused(2).at(3))
            }),
            m("<init>", "(Ljava/lang/String;Ljava/awt/Font;Ljava/awt/Color;Ljava/awt/Color;Lorg/havi/ui/HTextLayoutManager;)V", |a, c, s| {
                init(a, c, s, TEXT, ARGS.styled(2))
            }),
            m("<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/awt/Font;Ljava/awt/Color;Ljava/awt/Color;Lorg/havi/ui/HTextLayoutManager;)V", |a, c, s| {
                init(a, c, s, TEXT, ARGS.focused(2).styled(3))
            }),
            m("<init>", "(Ljava/lang/String;IIIILjava/awt/Font;Ljava/awt/Color;Ljava/awt/Color;Lorg/havi/ui/HTextLayoutManager;)V", |a, c, s| {
                init(a, c, s, TEXT, ARGS.at(2).styled(6))
            }),
            m("<init>", "(Ljava/lang/String;Ljava/lang/String;IIIILjava/awt/Font;Ljava/awt/Color;Ljava/awt/Color;Lorg/havi/ui/HTextLayoutManager;)V", |a, c, s| {
                init(a, c, s, TEXT, ARGS.focused(2).at(3).styled(7))
            }),
        ]),
    ClassDef::class(BUTTON, TEXT)
        .implements(&["org/havi/ui/HActionable"])
        .with(&[&BUTTON_LOOK, &ACTIONABLE])
        .methods(&[
            m("<init>", "()V", |a, c, s| init(a, c, s, BUTTON, ARGS)),
            m("<init>", "(Ljava/lang/String;)V", |a, c, s| init(a, c, s, BUTTON, ARGS)),
            m("<init>", "(Ljava/lang/String;IIII)V", |a, c, s| init(a, c, s, BUTTON, ARGS.at(2))),
            m("<init>", "(Ljava/lang/String;Ljava/awt/Font;Ljava/awt/Color;Ljava/awt/Color;Lorg/havi/ui/HTextLayoutManager;)V", |a, c, s| {
                init(a, c, s, BUTTON, ARGS.styled(2))
            }),
            m("<init>", "(Ljava/lang/String;IIIILjava/awt/Font;Ljava/awt/Color;Ljava/awt/Color;Lorg/havi/ui/HTextLayoutManager;)V", |a, c, s| {
                init(a, c, s, BUTTON, ARGS.at(2).styled(6))
            }),
        ]),
];

/// Which constructor arguments are present, by index; the text is always the first.
#[derive(Clone, Copy)]
struct Args {
    focused: Option<usize>,
    bounds: Option<usize>,
    style: Option<usize>,
}

const ARGS: Args = Args { focused: None, bounds: None, style: None };

impl Args {
    fn focused(self, i: usize) -> Args {
        Args { focused: Some(i), ..self }
    }

    fn at(self, i: usize) -> Args {
        Args { bounds: Some(i), ..self }
    }

    fn styled(self, i: usize) -> Args {
        Args { style: Some(i), ..self }
    }
}

fn init(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, class: &'static str, args: Args) -> Ret {
    let this = recv(a, "HStaticText.<init>")?;
    let look = look::default_look(c, s, class, textlook::LOOK)?;
    visible::init(c, this, look, args.bounds.map_or([0; 4], |i| bounds_arg(a, i)))?;
    let all: Vec<i32> = (FIRST_STATE..FIRST_STATE + STATES).collect();
    visible::fill_content(c, this, ref_arg(a, 1), &all)?;
    if let Some(i) = args.focused.filter(|i| !ref_arg(a, *i).is_null()) {
        let focused: Vec<i32> = all.into_iter().filter(|s| s & FOCUSED != 0).collect();
        visible::fill_content(c, this, ref_arg(a, i), &focused)?;
    }
    if let Some(i) = args.style {
        for (at, (name, desc)) in [
            ("font", "Ljava/awt/Font;"),
            ("foreground", "Ljava/awt/Color;"),
            ("background", "Ljava/awt/Color;"),
            ("textLayout", "Lorg/havi/ui/HTextLayoutManager;"),
        ]
        .into_iter()
        .enumerate()
        {
            fset(c.machine(), this, name, desc, Value::Ref(ref_arg(a, i + at)))?;
        }
    }
    Ok(None)
}
