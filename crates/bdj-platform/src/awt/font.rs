//! `java.awt.Font`, `FontMetrics` and `org.dvb.ui.FontFactory`.

use std::sync::Arc;

use bdj_graphics::font::{FaceModel, LinePx};
use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::gui::{singleton, GuiState};
use crate::natutil::{self, fget_i32, fget_ref, fset, int_arg, natutil_string, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, int, m, pkg, pkg_stat, prot_field, stat, string, ClassDef, Ret};

use super::component::{int_field, ref_field};
use super::{fontindex, geom, list, members};

pub const FONT: &str = "java/awt/Font";
pub const FONT_METRICS: &str = "java/awt/FontMetrics";
const BD_FONT_METRICS: &str = "java/awt/BDFontMetrics";
const FONT_FACTORY: &str = "org/dvb/ui/FontFactory";
const STRING: &str = "Ljava/lang/String;";

pub static CLASSES: [ClassDef; 7] = [
    ClassDef::class(FONT, "java/lang/Object")
        .implements(&["java/io/Serializable"])
        .fields(&[
            int("PLAIN", 0),
            int("BOLD", 1),
            int("ITALIC", 2),
            string("DIALOG", "Dialog"),
            string("DIALOG_INPUT", "DialogInput"),
            string("SANS_SERIF", "SansSerif"),
            string("SERIF", "Serif"),
            string("MONOSPACED", "Monospaced"),
            int("ROMAN_BASELINE", 0),
            int("CENTER_BASELINE", 1),
            int("HANGING_BASELINE", 2),
            int("TRUETYPE_FONT", 0),
            int("TYPE1_FONT", 1),
            int("LAYOUT_LEFT_TO_RIGHT", 0),
            int("LAYOUT_RIGHT_TO_LEFT", 1),
            int("LAYOUT_NO_START_CONTEXT", 2),
            int("LAYOUT_NO_LIMIT_CONTEXT", 4),
            prot_field("name", STRING),
            prot_field("style", "I"),
            prot_field("size", "I"),
            prot_field("pointSize", "F"),
            field("face", "I"),
        ])
        .delegates(&[&members::font::FONT])
        .methods(&[
            pkg_stat("read", "([B)Ljava/awt/Font;", read_file),
            pkg("glyph", "(I)I", |a, c, s| {
                let face = own_face(a, c, s)?;
                let ch = u32::try_from(int_arg(a, 1)).ok().and_then(char::from_u32);
                Ok(Some(Value::Int(ch.and_then(|ch| face.glyph_for(ch)).unwrap_or(0) as i32)))
            }),
            pkg("faceFamily", "()Ljava/lang/String;", |a, c, s| {
                let face = own_face(a, c, s)?;
                Ok(Some(Value::Ref(c.new_string(face.family())?)))
            }),
            pkg("faceStyle", "()Ljava/lang/String;", |a, c, s| {
                let face = own_face(a, c, s)?;
                Ok(Some(Value::Ref(c.new_string(face.style())?)))
            }),
            pkg("siblingFace", "(I)I", sibling_face),
            m("getNumGlyphs", "()I", |a, c, s| Ok(Some(Value::Int(own_face(a, c, s)?.num_glyphs as i32)))),
            m("<init>", "(Ljava/lang/String;II)V", init),
            m("getName", "()Ljava/lang/String;", |a, c, _| ref_field(a, c, "name")),
            m("getFamily", "()Ljava/lang/String;", |a, c, _| ref_field(a, c, "name")),
            m("getStyle", "()I", |a, c, _| int_field(a, c, "style")),
            m("getSize", "()I", |a, c, _| int_field(a, c, "size")),
            m("isPlain", "()Z", |a, c, _| style_is(a, c, |s| s == 0)),
            m("isBold", "()Z", |a, c, _| style_is(a, c, |s| s & 1 != 0)),
            m("isItalic", "()Z", |a, c, _| style_is(a, c, |s| s & 2 != 0)),
            stat("decode", "(Ljava/lang/String;)Ljava/awt/Font;", |a, c, _| {
                let text = natutil::string_arg(c.machine(), a.first())?.unwrap_or_default();
                let (name, style, size) = decode(&text);
                Ok(Some(Value::Ref(new_font(c, &name, style, size, 0)?)))
            }),
            stat("getFont", "(Ljava/lang/String;)Ljava/awt/Font;", property_font),
            stat("getFont", "(Ljava/lang/String;Ljava/awt/Font;)Ljava/awt/Font;", property_font),
        ]),
    ClassDef::abstract_class(FONT_METRICS, "java/lang/Object")
        .implements(&["java/io/Serializable"])
        .fields(&[prot_field("font", "Ljava/awt/Font;")])
        .delegates(&[&members::font::METRICS])
        .methods(&[
            m("<init>", "(Ljava/awt/Font;)V", |a, c, _| {
                let this = recv(a, "FontMetrics.<init>")?;
                fset(c.machine(), this, "font", "Ljava/awt/Font;", Value::Ref(ref_arg(a, 1)))?;
                Ok(None)
            }),
            m("getFont", "()Ljava/awt/Font;", |a, c, _| ref_field(a, c, "font")),
            m("getAscent", "()I", |a, c, s| vertical(a, c, s, |v| v.ascent)),
            m("getMaxAscent", "()I", |a, c, s| vertical(a, c, s, |v| v.ascent)),
            m("getDescent", "()I", |a, c, s| vertical(a, c, s, |v| v.descent)),
            m("getMaxDescent", "()I", |a, c, s| vertical(a, c, s, |v| v.descent)),
            m("getMaxDecent", "()I", |a, c, s| vertical(a, c, s, |v| v.descent)),
            m("getLeading", "()I", |a, c, s| vertical(a, c, s, |v| v.leading)),
            m("getHeight", "()I", |a, c, s| vertical(a, c, s, |v| v.height())),
            m("getMaxAdvance", "()I", |a, c, s| {
                let w = widths(a, c, s)?;
                Ok(Some(Value::Int(w.into_iter().max().unwrap_or(0))))
            }),
            m("getWidths", "()[I", |a, c, s| {
                let w = widths(a, c, s)?;
                Ok(Some(Value::Ref(list::new_int_array(c.machine(), &w)?)))
            }),
            m("charWidth", "(C)I", char_width),
            m("charWidth", "(I)I", char_width),
            m("stringWidth", "(Ljava/lang/String;)I", |a, c, s| {
                let text = natutil::string_arg(c.machine(), a.get(1))?
                    .ok_or(JavaFault::NullPointerException)?;
                width(a, c, s, &text)
            }),
            m("charsWidth", "([CII)I", |a, c, s| {
                let units = list::read_ints(c.machine(), ref_arg(a, 1), int_arg(a, 2), int_arg(a, 3))?;
                width(a, c, s, &utf16(&units))
            }),
            m("bytesWidth", "([BII)I", |a, c, s| {
                let units = list::read_ints(c.machine(), ref_arg(a, 1), int_arg(a, 2), int_arg(a, 3))?;
                let units: Vec<i32> = units.into_iter().map(|b| b & 0xFF).collect();
                width(a, c, s, &utf16(&units))
            }),
        ]),
    ClassDef::class(BD_FONT_METRICS, FONT_METRICS),
    ClassDef::class(FONT_FACTORY, "java/lang/Object")
        .fields(&[field("font", "Ljava/awt/Font;")])
        .methods(&[
            m("<init>", "()V", |_, _, _| Ok(None)),
            m("<init>", "(Ljava/net/URL;)V", factory_from_url),
            m("createFont", "(Ljava/lang/String;II)Ljava/awt/Font;", factory_create),
        ]),
    ClassDef::class(FORMAT_EXCEPTION, "java/lang/Exception").methods(&[
        m("<init>", "()V", |a, c, _| natutil::exception_ctor_empty(a, c)),
        m("<init>", "(Ljava/lang/String;)V", |a, c, _| natutil::exception_ctor_msg(a, c)),
    ]),
    ClassDef::class(NOT_AVAILABLE, "java/lang/Exception").methods(&[
        m("<init>", "()V", |a, c, _| natutil::exception_ctor_empty(a, c)),
        m("<init>", "(Ljava/lang/String;)V", |a, c, _| natutil::exception_ctor_msg(a, c)),
    ]),
    ClassDef::class("java/awt/FontFormatException", "java/lang/Exception").methods(&[
        m("<init>", "(Ljava/lang/String;)V", |a, c, _| natutil::exception_ctor_msg(a, c)),
    ]),
];

pub const FORMAT_EXCEPTION: &str = "org/dvb/ui/FontFormatException";
const NOT_AVAILABLE: &str = "org/dvb/ui/FontNotAvailableException";

fn init(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "Font.<init>")?;
    let mut name = ref_arg(a, 1);
    if name.is_null() {
        name = c.new_string("Default")?;
    }
    store(c.machine(), this, name, int_arg(a, 2), int_arg(a, 3), 0)?;
    Ok(None)
}

fn store(
    machine: &mut Machine,
    this: JRef,
    name: JRef,
    style: i32,
    size: i32,
    face: i32,
) -> Result<(), JavaFault> {
    let style = if style & !3 == 0 { style } else { 0 };
    fset(machine, this, "name", STRING, Value::Ref(name))?;
    fset(machine, this, "style", "I", Value::Int(style))?;
    fset(machine, this, "size", "I", Value::Int(size))?;
    fset(machine, this, "pointSize", "F", Value::Float(size as f32))?;
    fset(machine, this, "face", "I", Value::Int(face))
}

/// A new `Font`; `face` is a registered disc face, or 0 to resolve by name.
pub fn new_font(
    c: &mut NativeCtx<'_>,
    name: &str,
    style: i32,
    size: i32,
    face: i32,
) -> Result<JRef, JavaFault> {
    let name = c.new_string(name)?;
    let font = natutil::alloc(c.machine(), FONT)?;
    store(c.machine(), font, name, style, size, face)?;
    Ok(font)
}

/// Use the disc font in file `id` where none is set, or 12 point Dialog if there is no such font.
pub fn set_default(machine: &mut Machine, s: &Session, id: &str) -> Result<(), JavaFault> {
    let font = singleton(machine, s, FONT)?;
    let (name, face) = fontindex::by_file(machine, s, id).unwrap_or_else(|| ("Dialog".into(), 0));
    let name = machine.new_string_obj(&name)?;
    store(machine, font, name, 0, 12, face)
}

pub fn default_font(machine: &mut Machine, s: &Session) -> Result<JRef, JavaFault> {
    let font = singleton(machine, s, FONT)?;
    if fget_ref(machine, font, "name")?.is_null() {
        let name = machine.new_string_obj("Dialog")?;
        store(machine, font, name, 0, 12, 0)?;
    }
    Ok(font)
}

fn read(machine: &mut Machine, font: JRef) -> Result<(String, i32, i32, i32), JavaFault> {
    let name = fget_ref(machine, font, "name")?;
    Ok((
        natutil_string(machine, name)?.unwrap_or_default(),
        fget_i32(machine, font, "style")?,
        fget_i32(machine, font, "size")?,
        fget_i32(machine, font, "face")?,
    ))
}

/// The face and size a `Font` stands for.
pub fn resolve(
    machine: &mut Machine,
    s: &Session,
    font: JRef,
) -> Result<(Arc<FaceModel>, i32), JavaFault> {
    let font = if font.is_null() { default_font(machine, s)? } else { font };
    let (name, style, size, face) = read(machine, font)?;
    let (registered, fonts) = {
        let g = GuiState::lock(s);
        (g.face(face), g.fonts())
    };
    let face = registered.unwrap_or_else(|| {
        fonts.lock().unwrap_or_else(|e| e.into_inner()).face(family_for(&name), style)
    });
    Ok((face, size))
}

fn own_face(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Result<Arc<FaceModel>, JavaFault> {
    Ok(resolve(c.machine(), s, recv(a, "Font")?)?.0)
}

/// The font in a file's bytes at size 1, or null when it cannot be read.
fn read_file(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let len = c.machine().arr_len_of(ref_arg(a, 0))? as i32;
    let bytes = list::read_ints(c.machine(), ref_arg(a, 0), 0, len)?;
    let bytes = bytes.into_iter().map(|b| b as u8).collect();
    let font = match fontindex::register(s, bytes) {
        Ok((id, face)) => new_font(c, face.family(), 0, 1, id)?,
        Err(e) => {
            s.log("error", "Font.createFont", &e);
            JRef::NULL
        }
    };
    Ok(Some(Value::Ref(font)))
}

/// The registered face with another style from this font's file, or its own when there is none.
fn sibling_face(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let id = fget_i32(c.machine(), recv(a, "Font")?, "face")?;
    let family = own_face(a, c, s)?.family().to_string();
    Ok(Some(Value::Int(fontindex::sibling(s, id, &family, int_arg(a, 1)).unwrap_or(id))))
}

/// Map the logical Java families and the usual platform names to the bundled ones.
fn family_for(name: &str) -> &str {
    let is = |set: &[&str]| set.iter().any(|n| name.eq_ignore_ascii_case(n));
    if is(&["Serif", "Times", "Times New Roman", "TimesRoman"]) {
        "Liberation Serif"
    } else if is(&["Monospaced", "DialogInput", "Courier", "Courier New"]) {
        "Liberation Mono"
    } else if is(&["SansSerif", "Dialog", "Default", "Arial", "Helvetica"]) {
        "Liberation Sans"
    } else {
        name
    }
}

/// Parse `family-style-size` (`Font.decode`).
fn decode(text: &str) -> (String, i32, i32) {
    let sep = if text.contains('-') { '-' } else { ' ' };
    let mut parts: Vec<&str> = text.split(sep).collect();
    let mut size = 12;
    let mut style = 0;
    if parts.len() > 1 {
        if let Some(n) = parts.last().and_then(|p| p.parse::<i32>().ok()).filter(|n| *n > 0) {
            size = n;
            parts.pop();
        }
    }
    if parts.len() > 1 {
        let known = match parts[parts.len() - 1].to_ascii_lowercase().as_str() {
            "plain" => Some(0),
            "bold" => Some(1),
            "italic" => Some(2),
            "bolditalic" => Some(3),
            _ => None,
        };
        if let Some(s) = known {
            style = s;
            parts.pop();
        }
    }
    let name = parts.join(&sep.to_string());
    (if name.is_empty() { "Dialog".into() } else { name }, style, size)
}

fn property_font(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let key = natutil::string_arg(c.machine(), a.first())?.unwrap_or_default();
    let Some(text) = c.get_property(&key) else {
        return Ok(Some(Value::Ref(ref_arg(a, 1))));
    };
    let (name, style, size) = decode(&text);
    Ok(Some(Value::Ref(new_font(c, &name, style, size, 0)?)))
}

fn style_is(a: &[Value], c: &mut NativeCtx<'_>, test: fn(i32) -> bool) -> Ret {
    let style = fget_i32(c.machine(), recv(a, "Font")?, "style")?;
    Ok(Some(Value::Int(test(style) as i32)))
}

pub fn metrics_for(c: &mut NativeCtx<'_>, font: JRef) -> Result<JRef, JavaFault> {
    if font.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let fm = natutil::alloc(c.machine(), BD_FONT_METRICS)?;
    fset(c.machine(), fm, "font", "Ljava/awt/Font;", Value::Ref(font))?;
    Ok(fm)
}

fn metric_face(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<(Arc<FaceModel>, i32), JavaFault> {
    let font = fget_ref(c.machine(), recv(a, "FontMetrics")?, "font")?;
    resolve(c.machine(), s, font)
}

/// How lines of a face are spaced at a size.
pub fn line(s: &Session, face: &FaceModel, size: i32) -> LinePx {
    let fonts = GuiState::lock(s).fonts();
    let db = fonts.lock().unwrap_or_else(|e| e.into_inner());
    db.line_px(face, size)
}

pub fn text_width(s: &Session, face: &FaceModel, size: i32, text: &str) -> i32 {
    let fonts = GuiState::lock(s).fonts();
    let db = fonts.lock().unwrap_or_else(|e| e.into_inner());
    db.string_advance(face, size, text)
}

fn vertical(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    pick: fn(LinePx) -> i32,
) -> Ret {
    let (face, size) = metric_face(a, c, s)?;
    Ok(Some(Value::Int(pick(line(s, &face, size)))))
}

fn width(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, text: &str) -> Ret {
    let (face, size) = metric_face(a, c, s)?;
    Ok(Some(Value::Int(text_width(s, &face, size, text))))
}

fn char_width(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    width(a, c, s, &utf16(&[int_arg(a, 1)]))
}

fn widths(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Result<Vec<i32>, JavaFault> {
    let (face, size) = metric_face(a, c, s)?;
    let fonts = GuiState::lock(s).fonts();
    let db = fonts.lock().unwrap_or_else(|e| e.into_inner());
    Ok((0..=255u8).map(|b| db.advance(&face, size, char::from(b)).unwrap_or(0)).collect())
}

/// Decode UTF-16 units read from a `char[]`.
pub fn utf16(units: &[i32]) -> String {
    let units: Vec<u16> = units.iter().map(|u| *u as u16).collect();
    String::from_utf16_lossy(&units)
}

fn factory_from_url(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "FontFactory.<init>")?;
    let path = super::toolkit::url_path(c, ref_arg(a, 1))?;
    let bytes = super::toolkit::read_path(c, &path)?;
    let (id, face) = match fontindex::register(s, bytes) {
        Ok(f) => f,
        Err(e) => {
            s.log("error", "FontFactory", &format!("{path}: {e}"));
            natutil::raise(c, FORMAT_EXCEPTION, "()V", &[])?;
            return Ok(None);
        }
    };
    let font = new_font(c, face.family(), face.style_bits(), 1, id)?;
    fset(c.machine(), this, "font", "Ljava/awt/Font;", Value::Ref(font))?;
    Ok(None)
}

fn factory_create(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "FontFactory.createFont")?;
    let name =
        natutil::string_arg(c.machine(), a.get(1))?.ok_or(JavaFault::NullPointerException)?;
    let (style, size) = (int_arg(a, 2), int_arg(a, 3));
    if style & !3 != 0 || size <= 0 {
        return Err(JavaFault::IllegalArgumentException { what: "font style or size".into() });
    }
    let single = fget_ref(c.machine(), this, "font")?;
    let face = if single.is_null() {
        fontindex::lookup(c, s, &name, style, size)?
    } else {
        let (.., face) = read(c.machine(), single)?;
        fontindex::sibling(s, face, &name, style)
    };
    match face {
        Some(face) => Ok(Some(Value::Ref(new_font(c, &name, style, size, face)?))),
        None => {
            natutil::raise(c, NOT_AVAILABLE, "()V", &[])?;
            Ok(None)
        }
    }
}

pub fn text_size(
    machine: &mut Machine,
    s: &Session,
    font: JRef,
    text: &str,
) -> Result<JRef, JavaFault> {
    let (face, size) = resolve(machine, s, font)?;
    let height = line(s, &face, size).height();
    geom::new_dimension(machine, text_width(s, &face, size, text), height)
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn decode_reads_name_style_and_size() {
        for (text, want) in [
            ("Arial-bold-24", ("Arial", 1, 24)),
            ("Arial-18", ("Arial", 0, 18)),
            ("Arial", ("Arial", 0, 12)),
            ("Times New Roman-italic-9", ("Times New Roman", 2, 9)),
            ("", ("Dialog", 0, 12)),
        ] {
            let got = decode(text);
            assert_eq!((got.0.as_str(), got.1, got.2), want, "{text:?}");
        }
    }
}
