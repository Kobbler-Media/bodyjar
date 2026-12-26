//! `org.dvb.ui.DVBTextLayoutManager` and the small `org.dvb.ui` text and opacity interfaces.

mod flow;
mod markup;

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::color::new_color;
use crate::awt::component::{self, bool_field, int_field, ref_field};
use crate::awt::{font, geom, list};
use crate::bean::{non_null, store};
use crate::gui::queue;
use crate::natutil::{self, alloc, fget_bool, fget_i32, fget_ref, fset, recv, ref_arg};
use crate::session::Session;
use crate::table::{abst, field, int, m, ClassDef, Ret};

use flow::{Align, Options};

const LISTENERS: &str = "[Ljava/lang/Object;";
const INSETS: &str = "Ljava/awt/Insets;";
const EDGES: [&str; 4] = ["top", "left", "bottom", "right"];
const SETTINGS: [(&str, &str); 8] = [
    ("horizontalAlign", "I"),
    ("verticalAlign", "I"),
    ("lineOrientation", "I"),
    ("startCorner", "I"),
    ("wrap", "Z"),
    ("linespace", "I"),
    ("letterspace", "I"),
    ("horizontalTabSpace", "I"),
];

pub static CLASSES: [ClassDef; 3] = [
    ClassDef::interface("org/dvb/ui/TestOpacity").methods(&[abst("isOpaque", "()Z")]),
    ClassDef::interface("org/dvb/ui/TextOverflowListener")
        .implements(&["java/util/EventListener"])
        .methods(&[abst("notifyTextOverflow", OVERFLOW)]),
    ClassDef::class("org/dvb/ui/DVBTextLayoutManager", "java/lang/Object")
        .implements(&["org/havi/ui/HTextLayoutManager"])
        .fields(&[
            int("HORIZONTAL_START_ALIGN", 1),
            int("HORIZONTAL_END_ALIGN", 2),
            int("HORIZONTAL_CENTER", 3),
            int("VERTICAL_START_ALIGN", 4),
            int("VERTICAL_END_ALIGN", 5),
            int("VERTICAL_CENTER", 6),
            int("LINE_ORIENTATION_HORIZONTAL", 10),
            int("LINE_ORIENTATION_VERTICAL", 11),
            int("START_CORNER_UPPER_LEFT", 20),
            int("START_CORNER_UPPER_RIGHT", 21),
            int("START_CORNER_LOWER_LEFT", 22),
            int("START_CORNER_LOWER_RIGHT", 23),
            field("horizontalAlign", "I"),
            field("verticalAlign", "I"),
            field("lineOrientation", "I"),
            field("startCorner", "I"),
            field("wrap", "Z"),
            field("linespace", "I"),
            field("letterspace", "I"),
            field("horizontalTabSpace", "I"),
            field("insets", INSETS),
            field("overflowListeners", LISTENERS),
        ])
        .methods(&[
            m("<init>", "()V", |a, c, _| {
                let defaults = [1, 4, 10, 20, 1, DEFAULT_LINE_SPACE, 0, 56].map(Value::Int);
                init(&[&a[..1], &defaults].concat(), c)
            }),
            m("<init>", "(IIIIZIII)V", |a, c, _| init(a, c)),
            m("setHorizontalAlign", "(I)V", |a, c, _| store(a, c, &SETTINGS[0..1])),
            m("setVerticalAlign", "(I)V", |a, c, _| store(a, c, &SETTINGS[1..2])),
            m("setLineOrientation", "(I)V", |a, c, _| store(a, c, &SETTINGS[2..3])),
            m("setStartCorner", "(I)V", |a, c, _| store(a, c, &SETTINGS[3..4])),
            m("setTextWrapping", "(Z)V", |a, c, _| store(a, c, &SETTINGS[4..5])),
            m("setLineSpace", "(I)V", |a, c, _| store(a, c, &SETTINGS[5..6])),
            m("setLetterSpace", "(I)V", |a, c, _| store(a, c, &SETTINGS[6..7])),
            m("setHorizontalTabSpacing", "(I)V", |a, c, _| store(a, c, &SETTINGS[7..8])),
            m("getHorizontalAlign", "()I", |a, c, _| int_field(a, c, "horizontalAlign")),
            m("getVerticalAlign", "()I", |a, c, _| int_field(a, c, "verticalAlign")),
            m("getLineOrientation", "()I", |a, c, _| int_field(a, c, "lineOrientation")),
            m("getStartCorner", "()I", |a, c, _| int_field(a, c, "startCorner")),
            m("getTextWrapping", "()Z", |a, c, _| bool_field(a, c, "wrap")),
            m("getLineSpace", "()I", |a, c, _| int_field(a, c, "linespace")),
            m("getLetterSpace", "()I", |a, c, _| int_field(a, c, "letterspace")),
            m("getHorizontalTabSpacing", "()I", |a, c, _| int_field(a, c, "horizontalTabSpace")),
            m("setInsets", "(Ljava/awt/Insets;)V", |a, c, _| {
                non_null(a, 1)?;
                store(a, c, &[("insets", INSETS)])
            }),
            m("getInsets", "()Ljava/awt/Insets;", |a, c, _| ref_field(a, c, "insets")),
            m("addTextOverflowListener", "(Lorg/dvb/ui/TextOverflowListener;)V", |a, c, _| {
                list::add(c.machine(), recv(a, "addTextOverflowListener")?, "overflowListeners", ref_arg(a, 1))?;
                Ok(None)
            }),
            m("removeTextOverflowListener", "(Lorg/dvb/ui/TextOverflowListener;)V", |a, c, _| {
                list::remove(c.machine(), recv(a, "removeTextOverflowListener")?, "overflowListeners", ref_arg(a, 1))?;
                Ok(None)
            }),
            m(
                "render",
                "(Ljava/lang/String;Ljava/awt/Graphics;Lorg/havi/ui/HVisible;Ljava/awt/Insets;)V",
                render,
            ),
        ]),
];

const OVERFLOW: &str = "(Ljava/lang/String;Lorg/havi/ui/HVisible;ZZ)V";
const DEFAULT_LINE_SPACE: i32 = 19;

fn init(a: &[Value], c: &mut NativeCtx<'_>) -> Ret {
    let insets = alloc(c.machine(), geom::INSETS)?;
    fset(c.machine(), recv(a, "DVBTextLayoutManager.<init>")?, "insets", INSETS, Value::Ref(insets))?;
    store(a, c, &SETTINGS)
}

fn align(v: i32) -> Align {
    // Horizontal constants are 1 to 3 and vertical ones 4 to 6, in the same order.
    match (v - 1).rem_euclid(3) {
        0 => Align::Start,
        1 => Align::End,
        _ => Align::Center,
    }
}

fn options(c: &mut NativeCtx<'_>, this: JRef) -> Result<Options, JavaFault> {
    let mut get = |name: &str| fget_i32(c.machine(), this, name);
    let corner = get("startCorner")?;
    Ok(Options {
        horizontal: align(get("horizontalAlign")?),
        vertical: align(get("verticalAlign")?),
        columns: get("lineOrientation")? == 11,
        from_right: matches!(corner, 21 | 23),
        from_bottom: matches!(corner, 22 | 23),
        line_space: get("linespace")?,
        letter_space: get("letterspace")?,
        tab: get("horizontalTabSpace")?,
        wrap: fget_bool(c.machine(), this, "wrap")? != 0,
    })
}

fn edges(c: &mut NativeCtx<'_>, insets: JRef) -> Result<[i32; 4], JavaFault> {
    let mut out = [0; 4];
    if !insets.is_null() {
        for (v, name) in out.iter_mut().zip(EDGES) {
            *v = fget_i32(c.machine(), insets, name)?;
        }
    }
    Ok(out)
}

fn render(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "DVBTextLayoutManager.render")?;
    let Some(text) = natutil::string_arg(c.machine(), a.get(1))? else { return Ok(None) };
    let (g, v) = (non_null(a, 2)?, non_null(a, 3)?);
    let o = options(c, this)?;
    let own = fget_ref(c.machine(), this, "insets")?;
    let (own, passed) = (edges(c, own)?, edges(c, ref_arg(a, 4))?);
    let [top, left, bottom, right] = std::array::from_fn(|i| own[i].saturating_add(passed[i]));

    let f = component::font_of(c.machine(), s, v)?;
    queue::call_void(c.machine(), g, "setFont", "(Ljava/awt/Font;)V", &[Value::Ref(f)])?;
    let mut plain = component::inherited_attr(c.machine(), v, "foreground")?;
    if plain.is_null() {
        plain = fget_ref(c.machine(), g, "color")?;
    }
    let (face, size) = font::resolve(c.machine(), s, f)?;
    let line = font::line(s, &face, size);
    let advance = |ch: char| font::text_width(s, &face, size, ch.encode_utf8(&mut [0; 4]));
    let area = component::geometry(c.machine(), v)?;
    let area = (
        area.w.saturating_sub(left).saturating_sub(right).max(0),
        area.h.saturating_sub(top).saturating_sub(bottom).max(0),
    );
    let measured = flow::Font { ascent: line.ascent, height: line.height(), advance: &advance };
    let layout = flow::lay_out(&markup::parse(&text), area, &o, &measured);

    for run in &layout.runs {
        let color = match run.color {
            None => plain,
            Some(rgb) => new_color(c.machine(), 0xFF00_0000u32 as i32 | rgb)?,
        };
        queue::call_void(c.machine(), g, "setColor", "(Ljava/awt/Color;)V", &[Value::Ref(color)])?;
        let text = c.new_string(&run.text)?;
        let args = [
            Value::Ref(text),
            Value::Int(run.x.saturating_add(left)),
            Value::Int(run.y.saturating_add(top)),
        ];
        queue::call_void(c.machine(), g, "drawString", "(Ljava/lang/String;II)V", &args)?;
    }
    if layout.over_width || layout.over_height {
        let args = [
            a[1].clone(),
            Value::Ref(v),
            Value::Int(layout.over_width as i32),
            Value::Int(layout.over_height as i32),
        ];
        for l in list::items(c.machine(), this, "overflowListeners") {
            queue::call_void(c.machine(), l, "notifyTextOverflow", OVERFLOW, &args)?;
        }
    }
    Ok(None)
}
