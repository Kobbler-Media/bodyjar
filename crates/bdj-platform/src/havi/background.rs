//! `HBackgroundImage`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt::component::ref_field;
use crate::awt::image::{self, ABORT, ALLBITS, ERROR};
use crate::awt::{list, toolkit};
use crate::gui::queue;
use crate::natutil::{alloc, fget_i32, fget_ref, fset, int_arg, recv, ref_arg, set_source};
use crate::session::Session;
use crate::table::{field, m, prot, ClassDef, Ret};
use crate::app::context;

/// The field holding the `java.awt.Image`.
pub const IMAGE: &str = "image";
pub const IMAGE_REF: &str = "Lorg/havi/ui/HBackgroundImage;";
const AWT_IMAGE: &str = "Ljava/awt/Image;";
const EVENT: &str = "org/havi/ui/event/HBackgroundImageEvent";
const FROM_EVENT: &str = "(Lorg/havi/ui/event/HBackgroundImageEvent;)V";
const LOADED: i32 = 1;
const NOT_FOUND: i32 = 2;
const INVALID: i32 = 4;

pub static CLASSES: [ClassDef; 1] = [
    ClassDef::class("org/havi/ui/HBackgroundImage", "java/lang/Object")
        .implements(&["java/awt/image/ImageObserver"])
        .fields(&[field(IMAGE, AWT_IMAGE), field("listeners", "[Ljava/lang/Object;")])
        .methods(&[
            m("<init>", "(Ljava/lang/String;)V", |a, c, s| init(a, c, s, "(Ljava/lang/String;)Ljava/awt/Image;")),
            m("<init>", "([B)V", |a, c, s| init(a, c, s, "([B)Ljava/awt/Image;")),
            m("<init>", "(Ljava/net/URL;)V", |a, c, s| init(a, c, s, "(Ljava/net/URL;)Ljava/awt/Image;")),
            m("load", "(Lorg/havi/ui/event/HBackgroundImageListener;)V", |a, c, s| {
                let this = recv(a, "HBackgroundImage.load")?;
                list::add(c.machine(), this, "listeners", ref_arg(a, 1))?;
                let image = fget_ref(c.machine(), this, IMAGE)?;
                if image.is_null() {
                    report(c, this, NOT_FOUND)?;
                    return Ok(None);
                }
                let app = context::current(c.machine(), s);
                queue::post_observe(c.machine(), s, app, image, this)?;
                Ok(None)
            }),
            m("getHeight", "()I", |a, c, _| extent(a, c, "getHeight")),
            m("getWidth", "()I", |a, c, _| extent(a, c, "getWidth")),
            m("flush", "()V", |a, c, _| {
                let image = fget_ref(c.machine(), recv(a, "HBackgroundImage.flush")?, IMAGE)?;
                if !image.is_null() {
                    queue::call_void(c.machine(), image, "flush", "()V", &[])?;
                }
                Ok(None)
            }),
            m("imageUpdate", "(Ljava/awt/Image;IIIII)Z", |a, c, s| {
                let id = match int_arg(a, 2) {
                    f if f & ALLBITS != 0 => LOADED,
                    f if f & (ERROR | ABORT) == 0 => return Ok(Some(Value::Int(1))),
                    _ if is_unreadable(c.machine(), s, ref_arg(a, 1))? => NOT_FOUND,
                    _ => INVALID,
                };
                report(c, recv(a, "HBackgroundImage.imageUpdate")?, id)?;
                Ok(Some(Value::Int(0)))
            }),
            prot("getImage", "()Ljava/awt/Image;", |a, c, _| ref_field(a, c, IMAGE)),
            prot("notifyListeners", FROM_EVENT, |a, c, _| {
                tell(c, recv(a, "HBackgroundImage.notifyListeners")?, ref_arg(a, 1))?;
                Ok(None)
            }),
        ]),
];

fn init(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, create: &str) -> Ret {
    let this = recv(a, "HBackgroundImage.<init>")?;
    if ref_arg(a, 1).is_null() {
        return Ok(None);
    }
    let tk = toolkit::default_toolkit(c.machine(), s)?;
    let image = c.call_method(tk, "createImage", create, &a[1..])?;
    fset(c.machine(), this, IMAGE, AWT_IMAGE, image)?;
    Ok(None)
}

fn extent(a: &[Value], c: &mut NativeCtx<'_>, method: &str) -> Ret {
    let image = fget_ref(c.machine(), recv(a, method)?, IMAGE)?;
    if image.is_null() {
        return Ok(Some(Value::Int(-1)));
    }
    let desc = "(Ljava/awt/image/ImageObserver;)I";
    c.call_method(image, method, desc, &[Value::Ref(JRef::NULL)]).map(Some)
}

fn report(c: &mut NativeCtx<'_>, this: JRef, id: i32) -> Result<(), JavaFault> {
    let e = alloc(c.machine(), EVENT)?;
    set_source(c.machine(), e, this)?;
    fset(c.machine(), e, "id", "I", Value::Int(id))?;
    queue::call_void(c.machine(), this, "notifyListeners", FROM_EVENT, &[Value::Ref(e)])
}

/// Each `load` is answered once.
fn tell(c: &mut NativeCtx<'_>, this: JRef, e: JRef) -> Result<(), JavaFault> {
    let loaded = fget_i32(c.machine(), e, "id")? == LOADED;
    let waiting = list::items(c.machine(), this, "listeners");
    list::set(c.machine(), this, "listeners", &[])?;
    let method = if loaded { "imageLoaded" } else { "imageLoadFailed" };
    for l in waiting {
        queue::call_void(c.machine(), l, method, FROM_EVENT, &[Value::Ref(e)])?;
    }
    Ok(())
}

/// Whether an image failed to load because its data is not there; null stands for a source
/// that was never given.
pub fn is_unreadable(machine: &mut Machine, s: &Session, image: JRef) -> Result<bool, JavaFault> {
    Ok(image.is_null() || image::pixels(machine, s, image)?.is_none_or(|p| !p.is_readable()))
}
