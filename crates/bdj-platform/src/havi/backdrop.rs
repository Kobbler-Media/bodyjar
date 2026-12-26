//! `HBackgroundConfiguration` and `HStillImageBackgroundConfiguration`: what is shown behind
//! the video.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component::ref_field;
use crate::awt::{color, image};
use crate::gui;
use crate::gui::backdrop::Still;
use crate::natutil::{fget_ref, fset, raise, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, m, nop, prot, ClassDef, Ret};

use super::background::{is_unreadable, IMAGE, IMAGE_REF};
use super::configuration::CONFIGURATION;
use super::fields::is_a;
use super::modes::{self, configs, current, set_mode};
use super::reserve::{is_held, DENIED};
use super::shapes::{new_screen_rect, read_screen_rect};
use super::template::{template_for, wanted_mode};

pub const BACKGROUND: &str = "org/havi/ui/HBackgroundConfiguration";
pub const STILL: &str = "org/havi/ui/HStillImageBackgroundConfiguration";
const DEVICE: &str = "org/havi/ui/HBackgroundDevice";
const UNSUITABLE: &str = "org/havi/ui/HConfigurationException";
const RECTANGLE: &str = "Lorg/havi/ui/HScreenRectangle;";
const FROM_TEMPLATE_AND_COLOUR: &str = "(Lorg/havi/ui/HBackgroundConfigTemplate;Ljava/awt/Color;)V";

pub static CLASSES: [ClassDef; 2] = [
    ClassDef::class(BACKGROUND, CONFIGURATION)
        .fields(&[field("color", "Ljava/awt/Color;")])
        .methods(&[
            prot("<init>", "()V", nop),
            prot("<init>", FROM_TEMPLATE_AND_COLOUR, init),
            m("getDevice", "()Lorg/havi/ui/HBackgroundDevice;", |_, c, s| {
                Ok(Some(Value::Ref(gui::singleton(c.machine(), s, DEVICE)?)))
            }),
            m("getConfigTemplate", "()Lorg/havi/ui/HBackgroundConfigTemplate;", |a, c, _| {
                template_for(a, c, "org/havi/ui/HBackgroundConfigTemplate")
            }),
            m("getColor", "()Ljava/awt/Color;", |a, c, _| ref_field(a, c, "color")),
            m("setColor", "(Ljava/awt/Color;)V", set_color),
        ]),
    ClassDef::class(STILL, BACKGROUND)
        .fields(&[field("image", IMAGE_REF), field("rectangle", RECTANGLE)])
        .methods(&[
            prot("<init>", "()V", nop),
            prot("<init>", FROM_TEMPLATE_AND_COLOUR, init),
            m("displayImage", "(Lorg/havi/ui/HBackgroundImage;)V", |a, c, s| {
                let whole = new_screen_rect(c.machine(), [0.0, 0.0, 1.0, 1.0])?;
                display(c, s, recv(a, "displayImage")?, ref_arg(a, 1), whole)
            }),
            m("displayImage", "(Lorg/havi/ui/HBackgroundImage;Lorg/havi/ui/HScreenRectangle;)V", |a, c, s| {
                display(c, s, recv(a, "displayImage")?, ref_arg(a, 1), ref_arg(a, 2))
            }),
            prot("getImage", "()Lorg/havi/ui/HBackgroundImage;", |a, c, _| ref_field(a, c, "image")),
            prot("getRectangle", "()Lorg/havi/ui/HScreenRectangle;", |a, c, _| ref_field(a, c, "rectangle")),
        ]),
];

/// Take the resolution a template asks for, or the default one, and a colour.
fn init(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, t) = (recv(a, "HBackgroundConfiguration.<init>")?, ref_arg(a, 1));
    let machine = c.machine();
    let mut mode = modes::MODES[0];
    if !t.is_null() {
        for (at, wanted) in wanted_mode(machine, t)?.into_iter().enumerate() {
            if let Some((x, y)) = wanted {
                mode[at * 2..][..2].copy_from_slice(&[x, y]);
            }
        }
    }
    set_mode(machine, this, mode)?;
    fset(machine, this, "color", "Ljava/awt/Color;", Value::Ref(ref_arg(a, 2)))?;
    Ok(None)
}

/// Whether the caller reserved the device, and whether the configuration is in use.
fn standing(c: &mut NativeCtx<'_>, s: &Session, config: JRef) -> Result<(bool, bool), JavaFault> {
    let device = gui::singleton(c.machine(), s, DEVICE)?;
    Ok((is_held(c, s, device)?, current(c.machine(), device)? == config))
}

fn set_color(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, color) = (recv(a, "HBackgroundConfiguration.setColor")?, ref_arg(a, 1));
    if color.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    if standing(c, s, this)? != (true, true) {
        raise(c, DENIED, "()V", &[])?;
        return Ok(None);
    }
    fset(c.machine(), this, "color", "Ljava/awt/Color;", Value::Ref(color))?;
    if is_a(c, this, STILL)? {
        fset(c.machine(), this, "image", IMAGE_REF, Value::Ref(JRef::NULL))?;
    }
    show(c, s, this)?;
    Ok(None)
}

fn display(c: &mut NativeCtx<'_>, s: &Session, this: JRef, picture: JRef, area: JRef) -> Ret {
    if picture.is_null() || area.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let refusal = match standing(c, s, this)? {
        (false, _) => Some(DENIED),
        (_, false) => Some(UNSUITABLE),
        _ => {
            let image = fget_ref(c.machine(), picture, IMAGE)?;
            match image::drawable(c, s, image)? {
                Some(_) => None,
                None if is_unreadable(c.machine(), s, image)? => Some("java/io/IOException"),
                None => Some(UNSUITABLE),
            }
        }
    };
    if let Some(class) = refusal {
        raise(c, class, "()V", &[])?;
        return Ok(None);
    }
    fset(c.machine(), this, "image", IMAGE_REF, Value::Ref(picture))?;
    fset(c.machine(), this, "rectangle", RECTANGLE, Value::Ref(area))?;
    show(c, s, this)?;
    Ok(None)
}

/// Put a configuration's colour and image on the background plane.
pub fn show(c: &mut NativeCtx<'_>, s: &Session, config: JRef) -> Result<(), JavaFault> {
    let color = fget_ref(c.machine(), config, "color")?;
    let color = if color.is_null() { 0 } else { color::argb_of(c.machine(), color)? };
    let mut still = None;
    if is_a(c, config, STILL)? {
        let picture = fget_ref(c.machine(), config, "image")?;
        if !picture.is_null() {
            let image = fget_ref(c.machine(), picture, IMAGE)?;
            let area = fget_ref(c.machine(), config, "rectangle")?;
            let area = read_screen_rect(c.machine(), area)?;
            still = image::drawable(c, s, image)?.map(|picture| Still { picture, area });
        }
    }
    gui::backdrop::show(s, color, still.as_ref());
    Ok(())
}

/// Forget the colours and images of the background device's configurations.
pub fn reset(machine: &mut Machine, s: &Session, device: JRef) -> Result<(), JavaFault> {
    if gui::existing_singleton(s, DEVICE) != Some(device) {
        return Ok(());
    }
    let clear = color::new_color(machine, 0)?;
    for config in configs(machine, device)? {
        fset(machine, config, "color", "Ljava/awt/Color;", Value::Ref(clear))?;
        fset(machine, config, "image", IMAGE_REF, Value::Ref(JRef::NULL))?;
    }
    gui::GuiState::lock(s).background().close();
    Ok(())
}
