//! `Graphics`, `Graphics2D` and `DVBGraphics`: immediate-mode drawing.
//!
//! The drawing state sits in the session, keyed by the object's `id` field; `dispose()` or
//! the finalizer drops it.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt2d::composite::{Composite, Rule};
use crate::awt2d::format::Format;
use crate::awt2d::geom::Rect;
use crate::awt2d::raster::Raster;
use crate::awt2d::{blit, shapes, text};
use crate::gui::gstate::GState;
use crate::gui::pixels::Content;
use crate::gui::GuiState;
use crate::natutil::{self, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, m, nop, ClassDef, Ret};

use super::color::{argb_of, new_color};
use super::component::{self, ref_field};
use super::{composite, font, geom, image, list, producer};

const GRAPHICS: &str = "java/awt/Graphics";
const GRAPHICS_2D: &str = "java/awt/Graphics2D";
const DVB_GRAPHICS: &str = "org/dvb/ui/DVBGraphics";
/// The class of every graphics object.
pub const BD_GRAPHICS: &str = "java/awt/BDGraphics";

pub static CLASSES: [ClassDef; 6] = [
    ClassDef::abstract_class(GRAPHICS, "java/lang/Object")
        .fields(&[
            field("id", "I"),
            field("color", "Ljava/awt/Color;"),
            field("font", "Ljava/awt/Font;"),
            field("composite", "Ljava/awt/Composite;"),
        ])
        .methods(&[
            m("<init>", "()V", nop),
            m("create", "()Ljava/awt/Graphics;", |a, c, s| {
                let this = recv(a, "Graphics.create")?;
                Ok(Some(Value::Ref(derive(c.machine(), s, this, |_| {})?)))
            }),
            m("create", "(IIII)Ljava/awt/Graphics;", |a, c, s| {
                let this = recv(a, "Graphics.create")?;
                let (x, y, w, h) = quad(a, 1);
                Ok(Some(Value::Ref(derive(c.machine(), s, this, |g| {
                    g.clip_rect(x, y, w, h);
                    g.origin = g.point(x, y);
                })?)))
            }),
            m("dispose", "()V", |a, c, s| {
                dispose_object(c.machine(), s, recv(a, "Graphics.dispose")?)?;
                Ok(None)
            }),
            m("finalize", "()V", |a, c, s| {
                dispose_object(c.machine(), s, recv(a, "Graphics.finalize")?)?;
                Ok(None)
            }),
            m("translate", "(II)V", |a, c, s| {
                change(a, c, s, |g| g.origin = g.point(int_arg(a, 1), int_arg(a, 2)))
            }),
            m("setColor", "(Ljava/awt/Color;)V", set_color),
            m("getColor", "()Ljava/awt/Color;", |a, c, _| ref_field(a, c, "color")),
            m("setFont", "(Ljava/awt/Font;)V", set_font),
            m("getFont", "()Ljava/awt/Font;", |a, c, _| ref_field(a, c, "font")),
            m("getFontMetrics", "()Ljava/awt/FontMetrics;", |a, c, _| {
                let f = fget_ref(c.machine(), recv(a, "Graphics.getFontMetrics")?, "font")?;
                Ok(Some(Value::Ref(font::metrics_for(c, f)?)))
            }),
            m("getFontMetrics", "(Ljava/awt/Font;)Ljava/awt/FontMetrics;", |a, c, _| {
                Ok(Some(Value::Ref(font::metrics_for(c, ref_arg(a, 1))?)))
            }),
            m("setPaintMode", "()V", |a, c, s| {
                let o = composite::src_over(c)?;
                set_composite(&[a[0].clone(), o.unwrap_or(Value::Ref(JRef::NULL))], c, s)
            }),
            m("setXORMode", "(Ljava/awt/Color;)V", |a, c, s| {
                let xor = argb_of(c.machine(), ref_arg(a, 1))?;
                change(a, c, s, |g| g.xor = Some(xor))
            }),
            m("getClipBounds", "()Ljava/awt/Rectangle;", |a, c, s| clip_bounds(a, c, s, JRef::NULL)),
            m("getClipRect", "()Ljava/awt/Rectangle;", |a, c, s| clip_bounds(a, c, s, JRef::NULL)),
            m("getClip", "()Ljava/awt/Shape;", clip_shape),
            m("getClipBounds", "(Ljava/awt/Rectangle;)Ljava/awt/Rectangle;", |a, c, s| {
                clip_bounds(a, c, s, ref_arg(a, 1))
            }),
            m("hitClip", "(IIII)Z", |a, c, s| {
                let g = state(a, c, s)?;
                let (x, y, w, h) = quad(a, 1);
                Ok(Some(Value::Int(g.is_some_and(|g| g.hits(x, y, w, h)) as i32)))
            }),
            m("clipRect", "(IIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                change(a, c, s, |g| g.clip_rect(x, y, w, h))
            }),
            m("setClip", "(IIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                change(a, c, s, |g| g.set_clip(Some(g.to_device(x, y, w, h))))
            }),
            m("setClip", "(Ljava/awt/Shape;)V", set_clip_shape),
            m("copyArea", "(IIIIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                let (dx, dy) = (int_arg(a, 5), int_arg(a, 6));
                draw(a, c, s, |r, g, clip| blit::copy_area(r, clip, g.to_device(x, y, w, h), dx, dy))
            }),
            m("drawLine", "(IIII)V", |a, c, s| {
                let (x1, y1, x2, y2) = quad(a, 1);
                ink(a, c, s, |r, g, clip, col, comp| {
                    let (p, q) = (g.point(x1, y1), g.point(x2, y2));
                    shapes::draw_line(r, clip, p.0, p.1, q.0, q.1, col, comp)
                })
            }),
            m("fillRect", "(IIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                ink(a, c, s, |r, g, clip, col, comp| shapes::fill_rect(r, clip, g.to_device(x, y, w, h), col, comp))
            }),
            m("clearRect", "(IIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                draw(a, c, s, |r, g, clip| shapes::clear_rect(r, clip, g.to_device(x, y, w, h), g.background))
            }),
            m("drawRect", "(IIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                ink(a, c, s, |r, g, clip, col, comp| {
                    let p = g.point(x, y);
                    shapes::draw_rect(r, clip, p.0, p.1, w, h, col, comp)
                })
            }),
            m("draw3DRect", "(IIIIZ)V", |a, c, s| rect_3d(a, c, s, false)),
            m("fill3DRect", "(IIIIZ)V", |a, c, s| rect_3d(a, c, s, true)),
            m("drawRoundRect", "(IIIIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                let (aw, ah) = (int_arg(a, 5), int_arg(a, 6));
                ink(a, c, s, |r, g, clip, col, comp| {
                    let p = g.point(x, y);
                    shapes::draw_round_rect(r, clip, p.0, p.1, w, h, aw, ah, col, comp)
                })
            }),
            m("fillRoundRect", "(IIIIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                let (aw, ah) = (int_arg(a, 5), int_arg(a, 6));
                ink(a, c, s, |r, g, clip, col, comp| {
                    let p = g.point(x, y);
                    shapes::fill_round_rect(r, clip, p.0, p.1, w, h, aw, ah, col, comp)
                })
            }),
            m("drawOval", "(IIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                ink(a, c, s, |r, g, clip, col, comp| {
                    let p = g.point(x, y);
                    shapes::draw_oval(r, clip, p.0, p.1, w, h, col, comp)
                })
            }),
            m("fillOval", "(IIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                ink(a, c, s, |r, g, clip, col, comp| {
                    let p = g.point(x, y);
                    shapes::fill_oval(r, clip, p.0, p.1, w, h, col, comp)
                })
            }),
            m("drawArc", "(IIIIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                let (start, extent) = (int_arg(a, 5), int_arg(a, 6));
                ink(a, c, s, |r, g, clip, col, comp| {
                    let p = g.point(x, y);
                    shapes::draw_arc(r, clip, p.0, p.1, w, h, start, extent, col, comp)
                })
            }),
            m("fillArc", "(IIIIII)V", |a, c, s| {
                let (x, y, w, h) = quad(a, 1);
                let (start, extent) = (int_arg(a, 5), int_arg(a, 6));
                ink(a, c, s, |r, g, clip, col, comp| {
                    let p = g.point(x, y);
                    shapes::fill_arc(r, clip, p.0, p.1, w, h, start, extent, col, comp)
                })
            }),
            m("drawPolyline", "([I[II)V", |a, c, s| {
                let pts = geom::read_points(c.machine(), ref_arg(a, 1), ref_arg(a, 2), int_arg(a, 3))?;
                poly(a, c, s, pts, shapes::draw_polyline)
            }),
            m("drawPolygon", "([I[II)V", |a, c, s| {
                let pts = geom::read_points(c.machine(), ref_arg(a, 1), ref_arg(a, 2), int_arg(a, 3))?;
                poly(a, c, s, pts, shapes::draw_polygon)
            }),
            m("fillPolygon", "([I[II)V", |a, c, s| {
                let pts = geom::read_points(c.machine(), ref_arg(a, 1), ref_arg(a, 2), int_arg(a, 3))?;
                poly(a, c, s, pts, shapes::fill_polygon)
            }),
            m("drawPolygon", "(Ljava/awt/Polygon;)V", |a, c, s| {
                let pts = geom::polygon_points(c.machine(), ref_arg(a, 1))?;
                poly(a, c, s, pts, shapes::draw_polygon)
            }),
            m("fillPolygon", "(Ljava/awt/Polygon;)V", |a, c, s| {
                let pts = geom::polygon_points(c.machine(), ref_arg(a, 1))?;
                poly(a, c, s, pts, shapes::fill_polygon)
            }),
            m("drawString", "(Ljava/lang/String;II)V", |a, c, s| {
                let text = natutil::string_arg(c.machine(), a.get(1))?
                    .ok_or(JavaFault::NullPointerException)?;
                draw_text(a, c, s, &text, int_arg(a, 2), int_arg(a, 3))
            }),
            m("drawChars", "([CIIII)V", |a, c, s| {
                let units = list::read_ints(c.machine(), ref_arg(a, 1), int_arg(a, 2), int_arg(a, 3))?;
                draw_text(a, c, s, &font::utf16(&units), int_arg(a, 4), int_arg(a, 5))
            }),
            m("drawBytes", "([BIIII)V", |a, c, s| {
                let units = list::read_ints(c.machine(), ref_arg(a, 1), int_arg(a, 2), int_arg(a, 3))?;
                let units: Vec<i32> = units.into_iter().map(|b| b & 0xFF).collect();
                draw_text(a, c, s, &font::utf16(&units), int_arg(a, 4), int_arg(a, 5))
            }),
            m("drawImage", "(Ljava/awt/Image;IILjava/awt/image/ImageObserver;)Z", |a, c, s| {
                place(a, c, s, None, JRef::NULL)
            }),
            m("drawImage", "(Ljava/awt/Image;IIIILjava/awt/image/ImageObserver;)Z", |a, c, s| {
                place(a, c, s, Some((int_arg(a, 4), int_arg(a, 5))), JRef::NULL)
            }),
            m("drawImage", "(Ljava/awt/Image;IILjava/awt/Color;Ljava/awt/image/ImageObserver;)Z", |a, c, s| {
                place(a, c, s, None, ref_arg(a, 4))
            }),
            m("drawImage", "(Ljava/awt/Image;IIIILjava/awt/Color;Ljava/awt/image/ImageObserver;)Z", |a, c, s| {
                place(a, c, s, Some((int_arg(a, 4), int_arg(a, 5))), ref_arg(a, 6))
            }),
            m("drawImage", "(Ljava/awt/Image;IIIIIIIILjava/awt/image/ImageObserver;)Z", |a, c, s| {
                corners(a, c, s, JRef::NULL)
            }),
            m("drawImage", "(Ljava/awt/Image;IIIIIIIILjava/awt/Color;Ljava/awt/image/ImageObserver;)Z", |a, c, s| {
                corners(a, c, s, ref_arg(a, 10))
            }),
            m("toString", "()Ljava/lang/String;", |a, c, _| {
                let name = c.dotted_type_name(recv(a, "Graphics.toString")?);
                Ok(Some(Value::Ref(c.new_string(&name)?)))
            }),
        ]),
    ClassDef::abstract_class(GRAPHICS_2D, GRAPHICS).methods(&[
        m("<init>", "()V", nop),
        m("drawString", "(Ljava/lang/String;FF)V", |a, c, s| {
            let text = natutil::string_arg(c.machine(), a.get(1))?.ok_or(JavaFault::NullPointerException)?;
            draw_text(a, c, s, &text, nearest(&a[2]), nearest(&a[3]))
        }),
        m("translate", "(DD)V", |a, c, s| change(a, c, s, |g| g.origin = g.point(nearest(&a[1]), nearest(&a[2])))),
        m("setComposite", "(Ljava/awt/Composite;)V", set_composite),
        m("getComposite", "()Ljava/awt/Composite;", |a, c, _| ref_field(a, c, "composite")),
        m("getDeviceConfiguration", "()Ljava/awt/GraphicsConfiguration;", |_, c, s| {
            Ok(Some(Value::Ref(super::device::configuration(c.machine(), s)?)))
        }),
        m("setBackground", "(Ljava/awt/Color;)V", |a, c, s| {
            let col = ref_arg(a, 1);
            let argb = if col.is_null() { 0 } else { argb_of(c.machine(), col)? };
            change(a, c, s, |g| g.background = argb)
        }),
        m("getBackground", "()Ljava/awt/Color;", |a, c, s| {
            let argb = state(a, c, s)?.map_or(0, |g| g.background);
            Ok(Some(Value::Ref(new_color(c.machine(), argb)?)))
        }),
    ]),
    ClassDef::abstract_class(DVB_GRAPHICS, GRAPHICS_2D).methods(&[
        m("<init>", "()V", nop),
        m("getAvailableCompositeRules", "()[I", |_, c, _| {
            Ok(Some(Value::Ref(list::new_int_array(c.machine(), &[1, 2, 3, 4, 5, 6, 7, 8])?)))
        }),
        m("getBestColorMatch", "(Ljava/awt/Color;)Lorg/dvb/ui/DVBColor;", |a, c, _| {
            let argb = argb_of(c.machine(), ref_arg(a, 1))?;
            let o = natutil::alloc(c.machine(), super::color::DVB_COLOR)?;
            fset(c.machine(), o, "argb", "I", Value::Int(argb))?;
            Ok(Some(Value::Ref(o)))
        }),
        m("getColor", "()Ljava/awt/Color;", |a, c, _| ref_field(a, c, "color")),
        m("setColor", "(Ljava/awt/Color;)V", set_color),
        m("getDVBComposite", "()Lorg/dvb/ui/DVBAlphaComposite;", |a, c, _| {
            let o = fget_ref(c.machine(), recv(a, "DVBGraphics.getDVBComposite")?, "composite")?;
            composite::convert(c, o, true)
        }),
        m("setDVBComposite", "(Lorg/dvb/ui/DVBAlphaComposite;)V", |a, c, s| {
            let o = composite::convert(c, ref_arg(a, 1), false)?;
            set_composite(&[a[0].clone(), o.unwrap_or(Value::Ref(JRef::NULL))], c, s)
        }),
        m("getType", "()I", |_, _, _| Ok(Some(Value::Int(20)))),
        m("toString", "()Ljava/lang/String;", |a, c, _| {
            let name = c.dotted_type_name(recv(a, "DVBGraphics.toString")?);
            Ok(Some(Value::Ref(c.new_string(&name)?)))
        }),
    ]),
    ClassDef::class(BD_GRAPHICS, DVB_GRAPHICS).methods(&[m("<init>", "()V", nop)]),
    ClassDef::class("org/dvb/ui/UnsupportedDrawingOperationException", "java/lang/Exception").methods(&[
        m("<init>", "()V", |a, c, _| natutil::exception_ctor_empty(a, c)),
        m("<init>", "(Ljava/lang/String;)V", |a, c, _| natutil::exception_ctor_msg(a, c)),
    ]),
    ClassDef::class("org/dvb/ui/DVBRasterFormatException", "java/lang/RuntimeException").methods(&[
        m("<init>", "(Ljava/lang/String;)V", |a, c, _| natutil::exception_ctor_msg(a, c)),
    ]),
];

fn quad(a: &[Value], i: usize) -> (i32, i32, i32, i32) {
    (int_arg(a, i), int_arg(a, i + 1), int_arg(a, i + 2), int_arg(a, i + 3))
}

/// A graphics object over a fresh state, with a component's colours and font.
pub fn new_for_component(
    machine: &mut Machine,
    s: &Session,
    mut state: GState,
    c: JRef,
) -> Result<JRef, JavaFault> {
    let mut fg = component::inherited_attr(machine, c, "foreground")?;
    if fg.is_null() {
        fg = new_color(machine, state.color)?;
    }
    state.color = argb_of(machine, fg)?;
    let bg = component::inherited_attr(machine, c, "background")?;
    if !bg.is_null() {
        state.background = argb_of(machine, bg)?;
    }
    let f = component::font_of(machine, s, c)?;
    new_object(machine, s, state, fg, f)
}

pub fn new_for_image(machine: &mut Machine, s: &Session, state: GState) -> Result<JRef, JavaFault> {
    let fg = new_color(machine, state.color)?;
    let f = font::default_font(machine, s)?;
    new_object(machine, s, state, fg, f)
}

fn new_object(
    machine: &mut Machine,
    s: &Session,
    mut state: GState,
    color: JRef,
    f: JRef,
) -> Result<JRef, JavaFault> {
    let (face, size) = font::resolve(machine, s, f)?;
    state.face = Some(face);
    state.size = size;
    let comp = machine
        .invoke_static(
            composite::ALPHA_COMPOSITE,
            "getInstance",
            "(I)Ljava/awt/AlphaComposite;",
            &[Value::Int(3)],
        )
        .map_err(natutil::jf)?;
    let o = natutil::alloc(machine, BD_GRAPHICS)?;
    let id = GuiState::lock(s).add_graphics(state);
    fset(machine, o, "id", "I", Value::Int(id))?;
    fset(machine, o, "color", "Ljava/awt/Color;", Value::Ref(color))?;
    fset(machine, o, "font", "Ljava/awt/Font;", Value::Ref(f))?;
    if let Some(v) = comp {
        fset(machine, o, "composite", "Ljava/awt/Composite;", v)?;
    }
    Ok(o)
}

/// A copy of a graphics object with a changed state.
pub fn derive(
    machine: &mut Machine,
    s: &Session,
    this: JRef,
    f: impl FnOnce(&mut GState),
) -> Result<JRef, JavaFault> {
    let id = fget_i32(machine, this, "id")?;
    let copy = {
        let mut g = GuiState::lock(s);
        let state = g.graphics(id).cloned();
        state.map(|mut st| {
            f(&mut st);
            g.add_graphics(st)
        })
    };
    let o = natutil::alloc(machine, BD_GRAPHICS)?;
    fset(machine, o, "id", "I", Value::Int(copy.unwrap_or(0)))?;
    for (name, desc) in [
        ("color", "Ljava/awt/Color;"),
        ("font", "Ljava/awt/Font;"),
        ("composite", "Ljava/awt/Composite;"),
    ] {
        let v = fget_ref(machine, this, name)?;
        fset(machine, o, name, desc, Value::Ref(v))?;
    }
    Ok(o)
}

/// Drop a graphics object's state; drawing with it does nothing afterwards.
pub fn dispose_object(machine: &mut Machine, s: &Session, g: JRef) -> Result<(), JavaFault> {
    let id = fget_i32(machine, g, "id")?;
    fset(machine, g, "id", "I", Value::Int(0))?;
    GuiState::lock(s).remove_graphics(id);
    Ok(())
}

pub fn state(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
) -> Result<Option<GState>, JavaFault> {
    let id = fget_i32(c.machine(), recv(a, "Graphics")?, "id")?;
    Ok(GuiState::lock(s).graphics(id).cloned())
}

fn change(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, f: impl FnOnce(&mut GState)) -> Ret {
    let id = fget_i32(c.machine(), recv(a, "Graphics")?, "id")?;
    if let Some(g) = GuiState::lock(s).graphics_mut(id) {
        f(g);
    }
    Ok(None)
}

/// Run a drawing operation on the target; `f` returns the pixels it touched.
fn draw(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    f: impl FnOnce(&mut Raster, &GState, Rect) -> Rect,
) -> Ret {
    if let Some(g) = state(a, c, s)? {
        apply(s, &g, f);
    }
    Ok(None)
}

/// Run a drawing operation on a state's target and have the change shown.
pub fn apply(s: &Session, g: &GState, f: impl FnOnce(&mut Raster, &GState, Rect) -> Rect) {
    let touched = match &mut *g.target.lock() {
        Content::Ready(r) => {
            let clip = g.device_clip().intersect(r.bounds());
            let touched = match g.device_shape() {
                _ if clip.is_empty() => Rect::default(),
                None => f(r, g, clip),
                Some(shape) => shape.confine(r, clip, |r, clip| f(r, g, clip)),
            };
            g.target.format().settle(r, touched, Format::draw);
            touched
        }
        _ => Rect::default(),
    };
    if g.screen {
        GuiState::lock(s).plane().touch(touched);
    }
}

/// Like [`draw`] for operations in the current colour.
fn ink(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    f: impl FnOnce(&mut Raster, &GState, Rect, i32, Composite) -> Rect,
) -> Ret {
    draw(a, c, s, |r, g, clip| match g.xor {
        None => f(r, g, clip, g.color, g.composite),
        Some(xor) => xor_draw(r, g, clip, xor, f),
    })
}

/// XOR mode: find the covered pixels on a scratch raster, then flip them on the target.
fn xor_draw(
    r: &mut Raster,
    g: &GState,
    clip: Rect,
    xor: i32,
    f: impl FnOnce(&mut Raster, &GState, Rect, i32, Composite) -> Rect,
) -> Rect {
    let mut mask = Raster::new(r.width, r.height);
    let src = Composite { rule: Rule::Src, alpha: 1.0 };
    let touched = f(&mut mask, g, clip, -1, src);
    let flip = (xor ^ g.color) & 0x00FF_FFFF;
    let w = r.width as usize;
    let cols = touched.x0 as usize..touched.x1 as usize;
    for y in touched.y0 as usize..touched.y1 as usize {
        let m = &mask.pixels()[y * w..][cols.clone()];
        let d = &mut r.pixels_mut()[y * w..][cols.clone()];
        for (d, m) in d.iter_mut().zip(m) {
            if *m != 0 {
                *d ^= flip;
            }
        }
    }
    touched
}

type Poly = fn(&mut Raster, Rect, &[(i32, i32)], i32, Composite) -> Rect;

fn poly(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    mut pts: Vec<(i32, i32)>,
    f: Poly,
) -> Ret {
    ink(a, c, s, |r, g, clip, col, comp| {
        for p in &mut pts {
            *p = g.point(p.0, p.1);
        }
        f(r, clip, &pts, col, comp)
    })
}

fn rect_3d(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, fill: bool) -> Ret {
    let (x, y, w, h) = quad(a, 1);
    let raised = int_arg(a, 5) != 0;
    draw(a, c, s, |r, g, clip| {
        let shade = |num: i32, den: i32| {
            let ch = |sh: u32| ((g.color >> sh & 0xFF) * num / den).min(255) << sh;
            (g.color & 0xFF00_0000u32 as i32) | ch(16) | ch(8) | ch(0)
        };
        let (light, dark) = (shade(10, 7), shade(7, 10));
        let (top, bottom) = if raised { (light, dark) } else { (dark, light) };
        let (x, y) = g.point(x, y);
        let (w, h) = if fill { (w - 1, h - 1) } else { (w, h) };
        let mut touched = Rect::default();
        if fill {
            let inner = Rect::xywh(x + 1, y + 1, w - 1, h - 1);
            let col = if raised { g.color } else { dark };
            touched = touched.union(shapes::fill_rect(r, clip, inner, col, g.composite));
        }
        for (area, col) in [
            (Rect::xywh(x, y, 1, h + 1), top),
            (Rect::xywh(x + 1, y, w - 1, 1), top),
            (Rect::xywh(x + 1, y + h, w, 1), bottom),
            (Rect::xywh(x + w, y, 1, h), bottom),
        ] {
            touched = touched.union(shapes::fill_rect(r, clip, area, col, g.composite));
        }
        touched
    })
}

/// The pixel nearest to a `float` or `double` coordinate.
fn nearest(v: &Value) -> i32 {
    match v {
        Value::Float(v) => (v + 0.5).floor() as i32,
        Value::Double(v) => (v + 0.5).floor() as i32,
        _ => 0,
    }
}

fn draw_text(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, txt: &str, x: i32, y: i32) -> Ret {
    let fonts = GuiState::lock(s).fonts();
    ink(a, c, s, |r, g, clip, col, comp| {
        let Some(face) = &g.face else { return Rect::default() };
        let (x, y) = g.point(x, y);
        let mut db = fonts.lock().unwrap_or_else(|e| e.into_inner());
        text::draw_text(r, clip, &mut db, face, g.size, txt, x, y, col, comp)
    })
}

fn set_color(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let col = ref_arg(a, 1);
    if col.is_null() {
        return Ok(None);
    }
    let argb = argb_of(c.machine(), col)?;
    fset(c.machine(), recv(a, "Graphics.setColor")?, "color", "Ljava/awt/Color;", Value::Ref(col))?;
    change(a, c, s, |g| g.color = argb)
}

fn set_font(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let f = ref_arg(a, 1);
    if f.is_null() {
        return Ok(None);
    }
    let (face, size) = font::resolve(c.machine(), s, f)?;
    fset(c.machine(), recv(a, "Graphics.setFont")?, "font", "Ljava/awt/Font;", Value::Ref(f))?;
    change(a, c, s, |g| {
        g.face = Some(face);
        g.size = size;
    })
}

fn set_composite(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let o = ref_arg(a, 1);
    if o.is_null() {
        return Ok(None);
    }
    let name = c.machine().runtime_type_name(o)?.replace('.', "/");
    if name != composite::ALPHA_COMPOSITE {
        return Err(JavaFault::IllegalArgumentException {
            what: "Only AlphaComposite is supported".into(),
        });
    }
    let value = composite::read(c.machine(), o)?;
    let this = recv(a, "Graphics2D.setComposite")?;
    fset(c.machine(), this, "composite", "Ljava/awt/Composite;", Value::Ref(o))?;
    change(a, c, s, |g| {
        g.composite = value;
        g.xor = None;
    })
}

fn clip_bounds(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, out: JRef) -> Ret {
    let clip = state(a, c, s)?.and_then(|g| {
        g.clip.map(|r| {
            (r.x0.wrapping_sub(g.origin.0), r.y0.wrapping_sub(g.origin.1), r.width(), r.height())
        })
    });
    let Some((x, y, w, h)) = clip else {
        return Ok(Some(Value::Ref(out)));
    };
    if out.is_null() {
        return Ok(Some(Value::Ref(geom::new_rectangle(c.machine(), x, y, w, h)?)));
    }
    geom::write_rect(c.machine(), out, x, y, w, h)?;
    Ok(Some(Value::Ref(out)))
}

fn set_clip_shape(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let shape = ref_arg(a, 1);
    if shape.is_null() {
        return change(a, c, s, |g| g.set_clip(None));
    }
    if c.value_assignable(&Value::Ref(shape), geom::POLYGON)? {
        let points = geom::polygon_points(c.machine(), shape)?;
        return change(a, c, s, |g| g.set_clip_polygon(&points));
    }
    if !c.value_assignable(&Value::Ref(shape), geom::RECTANGLE)? {
        return Err(JavaFault::IllegalArgumentException {
            what: "setClip(Shape) only supports Rectangle and Polygon objects".into(),
        });
    }
    let (x, y, w, h) = geom::read_rect(c.machine(), shape)?;
    change(a, c, s, |g| g.set_clip(Some(g.to_device(x, y, w, h))))
}

fn clip_shape(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let state = state(a, c, s)?;
    let Some((g, shape)) = state.as_ref().and_then(|g| Some((g, g.shape.as_ref()?))) else {
        return clip_bounds(a, c, s, JRef::NULL);
    };
    let (dx, dy) = g.origin;
    let user: Vec<_> =
        shape.outline().iter().map(|p| (p.0.saturating_sub(dx), p.1.saturating_sub(dy))).collect();
    Ok(Some(Value::Ref(geom::new_polygon(c.machine(), &user)?)))
}

fn background(c: &mut NativeCtx<'_>, bg: JRef) -> Result<Option<i32>, JavaFault> {
    if bg.is_null() { Ok(None) } else { Ok(Some(argb_of(c.machine(), bg)?)) }
}

/// `drawImage` at a position, optionally scaled to a size.
fn place(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    size: Option<(i32, i32)>,
    bg: JRef,
) -> Ret {
    let Some(src) = image::drawable(c, s, ref_arg(a, 1))? else {
        return Ok(Some(Value::Int(0)));
    };
    // The observer comes last in every form.
    producer::note_observer(c.machine(), ref_arg(a, 1), ref_arg(a, a.len() - 1))?;
    let bg = background(c, bg)?;
    let (x, y) = (int_arg(a, 2), int_arg(a, 3));
    // A negative size means "keep the aspect ratio" to AWT.
    let (w, h) = match size {
        Some((w, h)) if w >= 0 && h >= 0 => (w, h),
        _ => (src.width, src.height),
    };
    draw(a, c, s, |r, g, clip| {
        let op = blit::ImageDraw {
            dst: g.to_device(x, y, w, h),
            src: src.bounds(),
            flip_x: false,
            flip_y: false,
            background: bg,
            composite: g.composite,
            smooth: true,
        };
        blit::draw_image(r, clip, &src, &op)
    })?;
    Ok(Some(Value::Int(1)))
}

/// `drawImage` between two pairs of corners, which may be flipped.
fn corners(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, bg: JRef) -> Ret {
    let Some(src) = image::drawable(c, s, ref_arg(a, 1))? else {
        return Ok(Some(Value::Int(0)));
    };
    // The observer comes last in every form.
    producer::note_observer(c.machine(), ref_arg(a, 1), ref_arg(a, a.len() - 1))?;
    let bg = background(c, bg)?;
    let (d, q) = (quad(a, 2), quad(a, 6));
    draw(a, c, s, |r, g, clip| {
        let (p1, p2) = (g.point(d.0, d.1), g.point(d.2, d.3));
        let mut op =
            blit::ImageDraw::from_corners(p1.0, p1.1, p2.0, p2.1, q.0, q.1, q.2, q.3);
        op.background = bg;
        op.composite = g.composite;
        op.smooth = true;
        blit::draw_image(r, clip, &src, &op)
    })?;
    Ok(Some(Value::Int(1)))
}
