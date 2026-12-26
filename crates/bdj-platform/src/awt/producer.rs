//! `java.awt.image` producers and consumers. Their classes are written in Java; these are the
//! interfaces and what those classes need from the platform.

use std::sync::Arc;

use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt2d::format::nearest;
use crate::awt2d::raster::Raster;
use crate::awt2d::scale;
use crate::gui::pixels::Pixels;
use crate::natutil::{alloc, fget_ref, fset, int_arg, jf, ref_arg};
use crate::table::{abst, int, pkg_stat, ClassDef};

use super::{image, list};

const COLOR_MODEL: &str = "java/awt/image/ColorModel";
const TAKE: &str = "(Ljava/awt/image/ImageConsumer;)V";
const WATCHERS: &str = "watchers";

pub static CLASSES: [ClassDef; 3] = [
    ClassDef::interface("java/awt/image/ImageProducer").methods(&[
        abst("addConsumer", TAKE),
        abst("isConsumer", "(Ljava/awt/image/ImageConsumer;)Z"),
        abst("removeConsumer", TAKE),
        abst("startProduction", TAKE),
        abst("requestTopDownLeftRightResend", TAKE),
    ]),
    ClassDef::interface("java/awt/image/ImageConsumer")
        .fields(&[
            int("RANDOMPIXELORDER", 1),
            int("TOPDOWNLEFTRIGHT", 2),
            int("COMPLETESCANLINES", 4),
            int("SINGLEPASS", 8),
            int("SINGLEFRAME", 16),
            int("IMAGEERROR", 1),
            int("SINGLEFRAMEDONE", 2),
            int("STATICIMAGEDONE", 3),
            int("IMAGEABORTED", 4),
        ])
        .methods(&[
            abst("setDimensions", "(II)V"),
            abst("setProperties", "(Ljava/util/Hashtable;)V"),
            abst("setColorModel", "(Ljava/awt/image/ColorModel;)V"),
            abst("setHints", "(I)V"),
            abst("setPixels", "(IIIILjava/awt/image/ColorModel;[BII)V"),
            abst("setPixels", "(IIIILjava/awt/image/ColorModel;[III)V"),
            abst("imageComplete", "(I)V"),
        ]),
    ClassDef::class("java/awt/image/ImageHost", "java/lang/Object").methods(&[
        pkg_stat("empty", "()Ljava/awt/image/BufferedImage;", |_, c, _| {
            let o = alloc(c.machine(), image::BUFFERED_IMAGE)?;
            fset(c.machine(), o, "type", "I", Value::Int(image::TYPE_INT_ARGB))?;
            Ok(Some(Value::Ref(o)))
        }),
        pkg_stat("allocate", "(Ljava/awt/image/BufferedImage;II)V", |a, c, s| {
            let (w, h) = (int_arg(a, 1), int_arg(a, 2));
            image::checked_size(w, h)?;
            image::attach(c.machine(), s, ref_arg(a, 0), Pixels::produced(Raster::new(w, h)))?;
            Ok(None)
        }),
        pkg_stat("read", "(Ljava/awt/Image;)[I", |a, c, s| {
            let pixels = match image::drawable(c, s, ref_arg(a, 0))? {
                Some(r) => list::new_int_array(c.machine(), r.pixels())?,
                None => JRef::NULL,
            };
            Ok(Some(Value::Ref(pixels)))
        }),
        pkg_stat("average", "([IIIII)[I", |a, c, _| {
            let (w, h) = (int_arg(a, 1), int_arg(a, 2));
            let pixels = list::read_ints(c.machine(), ref_arg(a, 0), 0, w.saturating_mul(h))?;
            let src = Raster::from_pixels(w, h, Arc::new(pixels));
            let out = scale::average(&src, int_arg(a, 3), int_arg(a, 4));
            Ok(Some(Value::Ref(list::new_int_array(c.machine(), out.pixels())?)))
        }),
        pkg_stat("nearest", "([III)I", |a, c, _| {
            let colors = list::read_ints(c.machine(), ref_arg(a, 0), 0, int_arg(a, 1))?;
            Ok(Some(Value::Int(nearest(&colors, int_arg(a, 2)) as i32)))
        }),
        // An image with this list changes over time; the list holds who drew it.
        pkg_stat("watch", "(Ljava/awt/Image;)V", |a, c, _| {
            let none = list::new_array(c.machine(), "java/lang/Object", &[])?;
            fset(c.machine(), ref_arg(a, 0), WATCHERS, "[Ljava/lang/Object;", Value::Ref(none))?;
            Ok(None)
        }),
        pkg_stat("watchers", "(Ljava/awt/Image;)[Ljava/lang/Object;", |a, c, _| {
            Ok(Some(Value::Ref(fget_ref(c.machine(), ref_arg(a, 0), WATCHERS)?)))
        }),
        pkg_stat("unwatch", "(Ljava/awt/Image;Ljava/lang/Object;)V", |a, c, _| {
            list::remove(c.machine(), ref_arg(a, 0), WATCHERS, ref_arg(a, 1))?;
            Ok(None)
        }),
    ]),
];

/// Remember who wants to hear when an animated image changes.
pub fn note_observer(machine: &mut Machine, image: JRef, observer: JRef) -> Result<(), JavaFault> {
    if observer.is_null()
        || fget_ref(machine, image, WATCHERS)?.is_null()
        || list::items(machine, image, WATCHERS).contains(&observer)
    {
        return Ok(());
    }
    list::add(machine, image, WATCHERS, observer)
}

pub fn rgb_model(machine: &mut Machine) -> Result<JRef, JavaFault> {
    call(machine, COLOR_MODEL, "getRGBdefault", "()Ljava/awt/image/ColorModel;", &[])
}

pub fn source_of(machine: &mut Machine, img: JRef) -> Result<JRef, JavaFault> {
    let desc = "(Ljava/awt/Image;)Ljava/awt/image/ImageProducer;";
    call(machine, "java/awt/image/ImageSource", "of", desc, &[Value::Ref(img)])
}

pub fn image_from(machine: &mut Machine, producer: JRef) -> Result<JRef, JavaFault> {
    if producer.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let desc = "(Ljava/awt/image/ImageProducer;)Ljava/awt/Image;";
    call(machine, "java/awt/image/ImageCollector", "collect", desc, &[Value::Ref(producer)])
}

fn call(machine: &mut Machine, class: &str, name: &str, desc: &str, args: &[Value]) -> Result<JRef, JavaFault> {
    match machine.invoke_static(class, name, desc, args).map_err(jf)? {
        Some(Value::Ref(o)) => Ok(o),
        _ => Ok(JRef::NULL),
    }
}
