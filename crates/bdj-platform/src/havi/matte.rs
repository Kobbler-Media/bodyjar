//! Mattes and the components they fade.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component::{self, ref_field};
use crate::awt::{geom, image, list};
use crate::awt2d::mask::Mask;
use crate::natutil::{self, fget_bool, fget_f32, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, m, ClassDef, Mixin, Ret};

use super::component::CONTAINER;
use super::effect::{self, Settings, EFFECT};
use super::fields::{bad_argument, is_a, set_ref};

const MATTE: &[&str] = &["org/havi/ui/HMatte"];
const ANIMATED: &[&str] = &["org/havi/ui/HMatte", "org/havi/ui/HAnimateEffect"];
const FLAT: &str = "org/havi/ui/HFlatMatte";
const IMAGE: &str = "org/havi/ui/HImageMatte";
const FLAT_EFFECT: &str = "org/havi/ui/HFlatEffectMatte";
const IMAGE_EFFECT: &str = "org/havi/ui/HImageEffectMatte";
const PICTURE: &str = "Ljava/awt/Image;";
const POINT: &str = "Ljava/awt/Point;";
const MATTE_DESC: &str = "Lorg/havi/ui/HMatte;";
/// The components a matte is set on.
const WEARERS: &str = "wearers";

pub static CLASSES: [ClassDef; 4] = [
    ClassDef::class(FLAT, "java/lang/Object")
        .implements(MATTE)
        .fields(&[field("alpha", "F")])
        .with(&[&WORN])
        .methods(&[
            m("<init>", "()V", set_alpha),
            m("<init>", "(F)V", set_alpha),
            m("setMatteData", "(F)V", set_alpha),
            m("getMatteData", "()F", |a, c, _| {
                Ok(Some(Value::Float(fget_f32(c.machine(), recv(a, "HFlatMatte")?, "alpha")?)))
            }),
        ]),
    ClassDef::class(IMAGE, "java/lang/Object")
        .implements(MATTE)
        .fields(&[field("data", PICTURE), field("offset", POINT)])
        .with(&[&WORN])
        .methods(&[
            m("<init>", "()V", init_image),
            m("<init>", "(Ljava/awt/Image;)V", init_image),
            m("setMatteData", "(Ljava/awt/Image;)V", |a, c, s| {
                set_ref(a, c, "data", PICTURE)?;
                refresh(c.machine(), s, recv(a, "setMatteData")?)?;
                Ok(None)
            }),
            m("getMatteData", "()Ljava/awt/Image;", |a, c, _| ref_field(a, c, "data")),
            m("setOffset", "(Ljava/awt/Point;)V", |a, c, s| {
                if ref_arg(a, 1).is_null() {
                    return Err(JavaFault::NullPointerException);
                }
                set_ref(a, c, "offset", POINT)?;
                refresh(c.machine(), s, recv(a, "setOffset")?)?;
                Ok(None)
            }),
            m("getOffset", "()Ljava/awt/Point;", |a, c, _| ref_field(a, c, "offset")),
        ]),
    ClassDef::class(FLAT_EFFECT, "java/lang/Object")
        .implements(ANIMATED)
        .fields(&[field("frames", "[F")])
        .with(&[&EFFECT, &WORN])
        .methods(&[
            m("<init>", "()V", init_effect),
            m("<init>", "([F)V", |a, c, s| {
                init_effect(a, c, s)?;
                set_frames(a, c, s, "[F")
            }),
            m("setMatteData", "([F)V", |a, c, s| set_frames(a, c, s, "[F")),
            m("getMatteData", "()[F", |a, c, _| ref_field(a, c, "frames")),
        ]),
    ClassDef::class(IMAGE_EFFECT, "java/lang/Object")
        .implements(ANIMATED)
        .fields(&[field("frames", PICTURES), field("offsets", "[Ljava/lang/Object;")])
        .with(&[&EFFECT, &WORN])
        .methods(&[
            m("<init>", "()V", init_effect),
            m("<init>", "([Ljava/awt/Image;)V", |a, c, s| {
                init_effect(a, c, s)?;
                set_images(a, c, s)
            }),
            m("setMatteData", "([Ljava/awt/Image;)V", set_images),
            m("getMatteData", "()[Ljava/awt/Image;", |a, c, _| ref_field(a, c, "frames")),
            m("setOffset", "(Ljava/awt/Point;I)V", |a, c, s| {
                if ref_arg(a, 1).is_null() {
                    return Err(JavaFault::NullPointerException);
                }
                let this = recv(a, "setOffset")?;
                let (offsets, i) = offset_slot(c.machine(), this, int_arg(a, 2))?;
                c.machine().set_ref_slot(offsets, i, ref_arg(a, 1))?;
                refresh(c.machine(), s, this)?;
                Ok(None)
            }),
            m("getOffset", "(I)Ljava/awt/Point;", |a, c, _| {
                let (offsets, i) = offset_slot(c.machine(), recv(a, "getOffset")?, int_arg(a, 1))?;
                Ok(Some(Value::Ref(c.machine().ref_slot(offsets, i)?)))
            }),
        ]),
];

const PICTURES: &str = "[Ljava/awt/Image;";

static WORN: Mixin = Mixin { fields: &[field(WEARERS, "[Ljava/lang/Object;")], methods: &[] };

pub static MATTE_LAYER: Mixin = Mixin {
    fields: &[field("matte", MATTE_DESC)],
    methods: &[
        m("setMatte", "(Lorg/havi/ui/HMatte;)V", set_matte),
        m("getMatte", "()Lorg/havi/ui/HMatte;", |a, c, _| ref_field(a, c, "matte")),
    ],
};

fn set_matte(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, new) = (recv(a, "setMatte")?, ref_arg(a, 1));
    let old = fget_ref(c.machine(), this, "matte")?;
    let mut refusal = None;
    if is_effect(c, old)? && fget_bool(c.machine(), old, "running")? != 0 {
        refusal = Some("the current matte is still running");
    } else if !new.is_null() && !is_effect(c, new)? && !is_a(c, new, FLAT)? && !is_a(c, new, IMAGE)? {
        refusal = Some("unsupported matte");
    }
    if let Some(why) = refusal {
        let why = c.new_string(why)?;
        natutil::raise(c, "org/havi/ui/HMatteException", "(Ljava/lang/String;)V", &[Value::Ref(why)])?;
        return Ok(None);
    }
    let machine = c.machine();
    if !old.is_null() {
        list::remove(machine, old, WEARERS, this)?;
    }
    if !new.is_null() {
        list::add(machine, new, WEARERS, this)?;
    }
    fset(machine, this, "matte", MATTE_DESC, Value::Ref(new))?;
    component::repaint_all(machine, s, this)?;
    Ok(None)
}

fn is_effect(c: &mut NativeCtx<'_>, matte: JRef) -> Result<bool, JavaFault> {
    Ok(is_a(c, matte, FLAT_EFFECT)? || is_a(c, matte, IMAGE_EFFECT)?)
}

/// Repaint what a matte is set on.
pub fn refresh(machine: &mut Machine, s: &Session, matte: JRef) -> Result<(), JavaFault> {
    for c in list::items(machine, matte, WEARERS) {
        component::repaint_all(machine, s, c)?;
    }
    Ok(())
}

/// What a component's matte does to it now, if anything.
pub fn mask_of(c: &mut NativeCtx<'_>, s: &Session, wearer: JRef) -> Result<Option<Mask>, JavaFault> {
    let Ok(matte) = fget_ref(c.machine(), wearer, "matte") else { return Ok(None) };
    if matte.is_null() {
        return Ok(None);
    }
    let mask = if is_a(c, matte, FLAT)? {
        Some(flat(fget_f32(c.machine(), matte, "alpha")?))
    } else if is_a(c, matte, IMAGE)? {
        let (data, offset) = (fget_ref(c.machine(), matte, "data")?, fget_ref(c.machine(), matte, "offset")?);
        picture(c, s, data, offset)?
    } else {
        effect_mask(c, s, matte)?
    };
    Ok(mask.filter(|m| !m.is_opaque()))
}

fn effect_mask(c: &mut NativeCtx<'_>, s: &Session, matte: JRef) -> Result<Option<Mask>, JavaFault> {
    let last = length(c.machine(), matte)? - 1;
    if last < 0 {
        return Ok(None);
    }
    let at = fget_i32(c.machine(), matte, "position")?.clamp(0, last);
    let frames = fget_ref(c.machine(), matte, "frames")?;
    if is_a(c, matte, FLAT_EFFECT)? {
        let bits = c.machine().prim_words(frames, at, 1)?[0];
        return Ok(Some(flat(f32::from_bits(bits as u32))));
    }
    let data = c.machine().ref_slot(frames, at as u32)?;
    let (offsets, i) = offset_slot(c.machine(), matte, at)?;
    let offset = c.machine().ref_slot(offsets, i)?;
    picture(c, s, data, offset)
}

fn flat(alpha: f32) -> Mask {
    Mask::Flat((alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn picture(
    c: &mut NativeCtx<'_>,
    s: &Session,
    data: JRef,
    offset: JRef,
) -> Result<Option<Mask>, JavaFault> {
    let Some(raster) = image::drawable(c, s, data)? else { return Ok(None) };
    let at = (fget_i32(c.machine(), offset, "x")?, fget_i32(c.machine(), offset, "y")?);
    Ok(Some(Mask::Image(raster, at)))
}

/// Whether a component's matte leaves its children alone: those of a container that is not
/// grouped with them.
pub fn spares_children(c: &mut NativeCtx<'_>, wearer: JRef) -> Result<bool, JavaFault> {
    Ok(is_a(c, wearer, CONTAINER)? && fget_bool(c.machine(), wearer, "grouped")? == 0)
}

pub fn length(machine: &mut Machine, matte: JRef) -> Result<i32, JavaFault> {
    let frames = fget_ref(machine, matte, "frames")?;
    if frames.is_null() { Ok(0) } else { Ok(machine.arr_len_of(frames)? as i32) }
}

/// Whether an effect is an image matte without an image at a position.
pub fn is_gap(c: &mut NativeCtx<'_>, effect: JRef, at: i32) -> Result<bool, JavaFault> {
    if !is_a(c, effect, IMAGE_EFFECT)? {
        return Ok(false);
    }
    let frames = list::items(c.machine(), effect, "frames");
    Ok(frames.get(at.max(0) as usize).is_some_and(|f| f.is_null()))
}

fn set_alpha(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "HFlatMatte")?;
    let v = a.get(1).cloned().unwrap_or(Value::Float(1.0));
    fset(c.machine(), this, "alpha", "F", v)?;
    refresh(c.machine(), s, this)?;
    Ok(None)
}

fn init_image(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "HImageMatte.<init>")?;
    let origin = geom::new_point(c.machine(), 0, 0)?;
    fset(c.machine(), this, "offset", POINT, Value::Ref(origin))?;
    set_ref(a, c, "data", PICTURE)
}

fn init_effect(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    Settings::default().store(c.machine(), recv(a, "HEffectMatte.<init>")?)?;
    Ok(None)
}

fn check_frames(a: &[Value], c: &mut NativeCtx<'_>) -> Result<(), JavaFault> {
    let frames = ref_arg(a, 1);
    if !frames.is_null() && c.machine().arr_len_of(frames)? == 0 {
        return Err(bad_argument("empty matte data"));
    }
    Ok(())
}

fn set_frames(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, desc: &str) -> Ret {
    check_frames(a, c)?;
    set_ref(a, c, "frames", desc)?;
    let this = recv(a, "setMatteData")?;
    effect::rewind(c, s, this)?;
    refresh(c.machine(), s, this)?;
    Ok(None)
}

fn set_images(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    check_frames(a, c)?;
    let count = list::array_items(c.machine(), ref_arg(a, 1)).len();
    let mut offsets = Vec::with_capacity(count);
    for _ in 0..count {
        offsets.push(geom::new_point(c.machine(), 0, 0)?);
    }
    list::set(c.machine(), recv(a, "setMatteData")?, "offsets", &offsets)?;
    set_frames(a, c, s, PICTURES)
}

fn offset_slot(machine: &mut Machine, this: JRef, i: i32) -> Result<(JRef, u32), JavaFault> {
    let offsets = fget_ref(machine, this, "offsets")?;
    let length = if offsets.is_null() { 0 } else { machine.arr_len_of(offsets)? as i32 };
    if (0..length).contains(&i) {
        Ok((offsets, i as u32))
    } else {
        Err(JavaFault::ArrayIndexOutOfBounds { index: i, length })
    }
}
