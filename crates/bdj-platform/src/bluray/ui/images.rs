//! `ImageFrameAccurateAnimation`: an image sequence shown at the animation's frame rate.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::{image, list};
use crate::bean::{illegal, non_null};
use crate::gui::queue;
use crate::natutil::{alloc, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, int, m, prot, stat, ClassDef, Ret};

use super::animation::{self, player_of, ANIMATION};
use super::player::Show;
use super::sequence::{Sequence, ONCE, REPEATING};
use super::{params, runner};

pub const IMAGES: &str = "org/bluray/ui/ImageFrameAccurateAnimation";
const ARRAY: &str = "[Ljava/awt/Image;";

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(IMAGES, ANIMATION)
    .implements(&["java/awt/image/ImageObserver"])
    .fields(&[
        int("PLAY_REPEATING", 1),
        int("PLAY_ALTERNATING", 2),
        int("PLAY_ONCE", 3),
        field("images", ARRAY),
    ])
    .methods(&[
        stat(
            "getInstance",
            "([Ljava/awt/Image;Ljava/awt/Dimension;Lorg/bluray/ui/AnimationParameters;I)Lorg/bluray/ui/ImageFrameAccurateAnimation;",
            new_instance,
        ),
        m("getAnimationParameters", "()Lorg/bluray/ui/AnimationParameters;", |a, c, _| {
            let own = fget_ref(c.machine(), recv(a, "getAnimationParameters")?, "params")?;
            Ok(Some(Value::Ref(params::copy(c, own)?)))
        }),
        m("getImages", "()[Ljava/awt/Image;", |a, c, _| {
            let items = list::items(c.machine(), recv(a, "getImages")?, "images");
            Ok(Some(Value::Ref(list::new_array(c.machine(), image::IMAGE, &items)?)))
        }),
        m("getPlayMode", "()I", |a, c, s| sequence(a, c, s, |q| Ok(q.mode()))),
        m("setPlayMode", "(I)V", |a, c, s| {
            let mode = int_arg(a, 1);
            check_mode(mode)?;
            sequence(a, c, s, |q| {
                q.set_mode(mode);
                Ok(0)
            })?;
            Ok(None)
        }),
        m("getPosition", "()I", |a, c, s| sequence(a, c, s, |q| Ok(q.position() as i32))),
        m("setPosition", "(I)V", |a, c, s| {
            sequence(a, c, s, |q| {
                if q.set_position(int_arg(a, 1)) { Ok(0) } else { Err(illegal("no such image")) }
            })?;
            Ok(None)
        }),
        m("prepareImages", "()V", |a, c, s| {
            prepare(c, s, recv(a, "prepareImages")?)?;
            Ok(None)
        }),
        prot("startImpl", "()V", |a, c, s| {
            let this = recv(a, "startImpl")?;
            prepare(c, s, this)?;
            runner::launch(c, s, this)?;
            Ok(None)
        }),
        prot("stopImpl", "()V", |a, c, s| {
            if let Some(p) = player_of(c.machine(), s, recv(a, "stopImpl")?)? {
                p.halt();
            }
            Ok(None)
        }),
        prot("destroyImpl", "()V", |a, c, _| {
            fset(c.machine(), recv(a, "destroyImpl")?, "images", ARRAY, Value::Ref(JRef::NULL))?;
            Ok(None)
        }),
        m("paint", "(Ljava/awt/Graphics;)V", paint),
    ])];

fn check_mode(mode: i32) -> Result<(), JavaFault> {
    if (REPEATING..=ONCE).contains(&mode) { Ok(()) } else { Err(illegal("invalid play mode")) }
}

fn new_instance(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (_, size, from) = (non_null(a, 0)?, non_null(a, 1)?, non_null(a, 2)?);
    let mode = int_arg(a, 3);
    check_mode(mode)?;
    let images = animation::image_items(c, a, 0)?;
    if images.is_empty() {
        return Err(illegal("no images"));
    }
    if fget_i32(c.machine(), from, "scaleFactor")? <= 0 {
        return Err(illegal("invalid scale factor"));
    }
    params::check_repeats(c, from, images.len())?;
    let repeats = params::repeats(c, from)?;
    let this = alloc(c.machine(), IMAGES)?;
    let show = Show::Images(Sequence::new(images.len(), &repeats, mode));
    animation::init(c, s, this, from, show)?;
    let arr = list::new_array(c.machine(), image::IMAGE, &images)?;
    fset(c.machine(), this, "images", ARRAY, Value::Ref(arr))?;
    animation::set_size(c, this, size, from)?;
    Ok(Some(Value::Ref(this)))
}

fn sequence(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    f: impl FnOnce(&mut Sequence) -> Result<i32, JavaFault>,
) -> Ret {
    let p = player_of(c.machine(), s, recv(a, "ImageFrameAccurateAnimation")?)?
        .ok_or(JavaFault::IllegalStateException { what: "the animation was destroyed".into() })?;
    let mut st = p.lock();
    match &mut st.show {
        Show::Images(q) => f(q).map(|v| Some(Value::Int(v))),
        _ => Ok(Some(Value::Int(0))),
    }
}

fn prepare(c: &mut NativeCtx<'_>, s: &Session, this: JRef) -> Result<(), JavaFault> {
    let images = list::items(c.machine(), this, "images");
    let decoder = crate::gui::GuiState::lock(s).decoder();
    for i in &images {
        if let Some(p) = image::pixels(c.machine(), s, *i)? {
            decoder.request(&p);
        }
    }
    for i in images {
        image::drawable(c, s, i)?;
    }
    Ok(())
}

fn paint(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, g) = (recv(a, "ImageFrameAccurateAnimation.paint")?, ref_arg(a, 1));
    let Some(Value::Int(at)) = sequence(a, c, s, |q| Ok(q.position() as i32))? else { return Ok(None) };
    let Some(img) = list::items(c.machine(), this, "images").get(at as usize).copied() else {
        return Ok(None);
    };
    let Some(r) = image::drawable(c, s, img)? else { return Ok(None) };
    let params = fget_ref(c.machine(), this, "params")?;
    let scale = fget_i32(c.machine(), params, "scaleFactor")?;
    let args = [
        Value::Ref(img),
        Value::Int(0),
        Value::Int(0),
        Value::Int(r.width.saturating_mul(scale)),
        Value::Int(r.height.saturating_mul(scale)),
        Value::Ref(this),
    ];
    queue::call_void(c.machine(), g, "drawImage", "(Ljava/awt/Image;IIIILjava/awt/image/ImageObserver;)Z", &args)?;
    Ok(None)
}
