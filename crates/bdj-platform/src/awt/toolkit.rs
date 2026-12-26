use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::gui::pixels::Source;
use crate::gui::{self, singleton};
use crate::natutil::{self, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, nop, prot_field, stat, ClassDef, Ret};
use crate::app::context;

use super::{font, geom, image, list, members, producer};

const TOOLKIT: &str = "java/awt/Toolkit";

pub static CLASSES: [ClassDef; 1] = [
    ClassDef::class(TOOLKIT, "java/lang/Object")
        .fields(&[prot_field("desktopProperties", "Ljava/util/Map;")])
        .delegates(&[&members::toolkit::TOOLKIT])
        .methods(&[
        m("<init>", "()V", nop),
        stat("getDefaultToolkit", "()Ljava/awt/Toolkit;", |_, c, s| {
            Ok(Some(Value::Ref(default_toolkit(c.machine(), s)?)))
        }),
        m("getScreenSize", "()Ljava/awt/Dimension;", |_, c, s| {
            let (w, h) = gui::screen_size(s);
            let d = geom::new_dimension(c.machine(), w, h)?;
            Ok(Some(Value::Ref(d)))
        }),
        m("getScreenResolution", "()I", |_, _, _| Ok(Some(Value::Int(72)))),
        m("getColorModel", "()Ljava/awt/image/ColorModel;", |_, c, _| {
            Ok(Some(Value::Ref(producer::rgb_model(c.machine())?)))
        }),
        m("getFontList", "()[Ljava/lang/String;", |_, c, _| {
            let mut names = Vec::new();
            for n in ["Dialog", "SansSerif", "Serif", "Monospaced", "DialogInput"] {
                names.push(c.intern_string(n)?);
            }
            Ok(Some(Value::Ref(list::new_array(c.machine(), "java/lang/String", &names)?)))
        }),
        m("getFontMetrics", "(Ljava/awt/Font;)Ljava/awt/FontMetrics;", |a, c, _| {
            Ok(Some(Value::Ref(font::metrics_for(c, ref_arg(a, 1))?)))
        }),
        m("sync", "()V", |_, _, s| {
            gui::sync(s);
            Ok(None)
        }),
        m("beep", "()V", nop),
        m("getImage", "(Ljava/lang/String;)Ljava/awt/Image;", |a, c, s| {
            let path = image_path(a, c)?;
            shared_image(c, s, path)
        }),
        m("getImage", "(Ljava/net/URL;)Ljava/awt/Image;", |a, c, s| {
            let path = url_path(c, ref_arg(a, 1))?;
            shared_image(c, s, path)
        }),
        m("createImage", "(Ljava/lang/String;)Ljava/awt/Image;", |a, c, s| {
            let path = image_path(a, c)?;
            Ok(Some(Value::Ref(file_image(c, s, &path)?)))
        }),
        m("createImage", "(Ljava/net/URL;)Ljava/awt/Image;", |a, c, s| {
            let path = url_path(c, ref_arg(a, 1))?;
            Ok(Some(Value::Ref(file_image(c, s, &path)?)))
        }),
        m("createImage", "([B)Ljava/awt/Image;", |a, c, s| {
            let len = c.machine().arr_len_of(ref_arg(a, 1))? as i32;
            bytes_image(a, c, s, 0, len)
        }),
        m("createImage", "([BII)Ljava/awt/Image;", |a, c, s| bytes_image(a, c, s, int_arg(a, 2), int_arg(a, 3))),
        m("createImage", "(Ljava/awt/image/ImageProducer;)Ljava/awt/Image;", |a, c, _| {
            Ok(Some(Value::Ref(producer::image_from(c.machine(), ref_arg(a, 1))?)))
        }),
        m("prepareImage", "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)Z", |a, c, s| {
            image::prepare(c, s, ref_arg(a, 1), ref_arg(a, 4))
        }),
        m("checkImage", "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)I", |a, c, s| {
            image::check(c, s, ref_arg(a, 1))
        }),
        m("getMaximumCursorColors", "()I", crate::table::zero),
        stat(
            "getProperty",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            |a, _, _| Ok(Some(Value::Ref(ref_arg(a, 1)))),
        ),
    ]),
];

pub fn default_toolkit(machine: &mut Machine, s: &Session) -> Result<JRef, JavaFault> {
    singleton(machine, s, TOOLKIT)
}

fn image_path(a: &[Value], c: &mut NativeCtx<'_>) -> Result<String, JavaFault> {
    let _ = recv(a, "Toolkit")?;
    let path = natutil::string_arg(c.machine(), a.get(1))?.ok_or(JavaFault::NullPointerException)?;
    Ok(c.resolve_xlet_path(&path))
}

pub fn url_path(c: &mut NativeCtx<'_>, url: JRef) -> Result<String, JavaFault> {
    if url.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let file = natutil::call_string(c, url, "getFile", "()Ljava/lang/String;")?.unwrap_or_default();
    Ok(c.resolve_xlet_path(&file))
}

/// Read a whole file, reporting a missing one the Java way.
pub fn read_path(c: &NativeCtx<'_>, path: &str) -> Result<Vec<u8>, JavaFault> {
    let vfs = c.get_vfs().ok_or_else(|| JavaFault::IOException { what: path.to_string() })?;
    vfs.read_file(path).map_err(|e| JavaFault::IOException { what: format!("{path}: {e}") })
}

fn file_image(c: &mut NativeCtx<'_>, s: &Session, path: &str) -> Result<JRef, JavaFault> {
    let vfs = c.get_vfs().ok_or_else(|| JavaFault::IOException { what: path.to_string() })?;
    image::new_encoded(c.machine(), s, Source::File(vfs, path.to_string()))
}

fn shared_image(c: &mut NativeCtx<'_>, s: &Session, path: String) -> Ret {
    let key = (context::current(c.machine(), s), path);
    if let Some(known) = gui::toolkit_image(s, &key) {
        return Ok(Some(Value::Ref(known)));
    }
    let o = file_image(c, s, &key.1)?;
    gui::set_toolkit_image(c.machine(), s, key, o)?;
    Ok(Some(Value::Ref(o)))
}

fn bytes_image(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, at: i32, len: i32) -> Ret {
    let words = c.machine().prim_words(ref_arg(a, 1), at, len)?;
    let bytes = words.into_iter().map(|w| w as u8).collect();
    Ok(Some(Value::Ref(image::new_encoded(c.machine(), s, Source::Bytes(bytes))?)))
}
