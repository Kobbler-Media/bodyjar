//! `Image`, `BufferedImage` and `DVBBufferedImage`.
//!
//! Pixels live outside the Java heap, keyed by the object's `handle`; the finalizer frees them.

use std::sync::Arc;

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::awt2d::format::Format;
use crate::awt2d::geom::Rect;
use crate::awt2d::raster::Raster;
use crate::awt2d::scale;
use crate::gui::gstate::GState;
use crate::gui::pixels::{Content, Pixels, Source};
use crate::gui::{pressure, queue, GuiState};
use crate::natutil::{self, fget_f32, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{abst, constant, field, int, m, null, pkg, prot_field, ClassDef, Ret};

use super::component::int_field;
use super::{graphics, list, members, producer};

pub const IMAGE: &str = "java/awt/Image";
const SCALE_SMOOTH: i32 = 4;
const SCALE_AREA_AVERAGING: i32 = 16;
const DEFAULT_PRIORITY: f32 = 0.5;
const COLOR_MODEL: &str = "Ljava/awt/image/ColorModel;";
pub const TYPE_INT_ARGB: i32 = 2;
pub const BUFFERED_IMAGE: &str = "java/awt/image/BufferedImage";
const DVB_BUFFERED_IMAGE: &str = "org/dvb/ui/DVBBufferedImage";

/// `ImageObserver.WIDTH | HEIGHT`.
const SIZE_KNOWN: i32 = 3;
pub const FRAMEBITS: i32 = 16;
pub const ALLBITS: i32 = 32;
pub const ERROR: i32 = 64;
pub const ABORT: i32 = 128;

const OBSERVER: &str = "(Ljava/awt/image/ImageObserver;)I";

pub static CLASSES: [ClassDef; 4] = [
    ClassDef::interface("java/awt/image/ImageObserver")
        .fields(&[
            int("WIDTH", 1),
            int("HEIGHT", 2),
            int("PROPERTIES", 4),
            int("SOMEBITS", 8),
            int("FRAMEBITS", FRAMEBITS),
            int("ALLBITS", ALLBITS),
            int("ERROR", ERROR),
            int("ABORT", ABORT),
        ])
        .methods(&[abst("imageUpdate", "(Ljava/awt/Image;IIIII)Z")]),
    ClassDef::class(IMAGE, "java/lang/Object")
        .fields(&[
            int("SCALE_DEFAULT", 1),
            int("SCALE_FAST", 2),
            int("SCALE_SMOOTH", SCALE_SMOOTH),
            int("SCALE_REPLICATE", 8),
            int("SCALE_AREA_AVERAGING", SCALE_AREA_AVERAGING),
            constant("UndefinedProperty", "Ljava/lang/Object;"),
            prot_field("accelerationPriority", "F"),
            field("handle", "I"),
            field("watchers", "[Ljava/lang/Object;"),
        ])
        .clinit(|c| {
            let undefined = natutil::alloc(c.machine(), "java/lang/Object")?;
            c.set_static(IMAGE, "UndefinedProperty", "Ljava/lang/Object;", Value::Ref(undefined))
        })
        .methods(&[
            m("<init>", "()V", |a, c, _| prioritise(c.machine(), recv(a, "Image.<init>")?, DEFAULT_PRIORITY)),
            m("getAccelerationPriority", "()F", |a, c, _| {
                let priority = fget_f32(c.machine(), recv(a, "Image")?, "accelerationPriority")?;
                Ok(Some(Value::Float(priority)))
            }),
            m("setAccelerationPriority", "(F)V", |a, c, _| match a.get(1) {
                Some(Value::Float(v)) if (0.0..=1.0).contains(v) => prioritise(c.machine(), recv(a, "Image")?, *v),
                _ => Err(JavaFault::IllegalArgumentException { what: "a priority must be between 0 and 1".into() }),
            }),
            m("getWidth", OBSERVER, |a, c, s| extent(a, c, s, |r| r.0)),
            m("getHeight", OBSERVER, |a, c, s| extent(a, c, s, |r| r.1)),
            m("getGraphics", "()Ljava/awt/Graphics;", get_graphics),
            m("getScaledInstance", "(III)Ljava/awt/Image;", scaled_instance),
            m("getProperty", "(Ljava/lang/String;Ljava/awt/image/ImageObserver;)Ljava/lang/Object;", null),
            m("getSource", "()Ljava/awt/image/ImageProducer;", |a, c, _| {
                Ok(Some(Value::Ref(producer::source_of(c.machine(), recv(a, "Image.getSource")?)?)))
            }),
            m("flush", "()V", |a, c, s| {
                if let Some(p) = pixels(c.machine(), s, recv(a, "Image.flush")?)? {
                    p.flush();
                }
                Ok(None)
            }),
            m("finalize", "()V", |a, c, s| {
                forget(c.machine(), s, recv(a, "Image.finalize")?)?;
                Ok(None)
            }),
        ]),
    ClassDef::class(BUFFERED_IMAGE, IMAGE)
        .implements(&["java/awt/Transparency"])
        .delegates(&[&members::image::BUFFERED_IMAGE])
        .fields(&[
            int("TYPE_CUSTOM", 0),
            int("TYPE_INT_RGB", 1),
            int("TYPE_INT_ARGB", TYPE_INT_ARGB),
            int("TYPE_INT_ARGB_PRE", 3),
            int("TYPE_INT_BGR", 4),
            int("TYPE_3BYTE_BGR", 5),
            int("TYPE_4BYTE_ABGR", 6),
            int("TYPE_4BYTE_ABGR_PRE", 7),
            int("TYPE_USHORT_565_RGB", 8),
            int("TYPE_USHORT_555_RGB", 9),
            int("TYPE_BYTE_GRAY", 10),
            int("TYPE_USHORT_GRAY", 11),
            int("TYPE_BYTE_BINARY", 12),
            int("TYPE_BYTE_INDEXED", 13),
            field("type", "I"),
            field("colorModel", COLOR_MODEL),
        ])
        .methods(&[
            pkg("allocate", "(III[I)V", allocate),
            m("getType", "()I", |a, c, _| int_field(a, c, "type")),
            m("getWidth", "()I", |a, c, s| extent(a, c, s, |r| r.0)),
            m("getHeight", "()I", |a, c, s| extent(a, c, s, |r| r.1)),
            m("createGraphics", "()Ljava/awt/Graphics2D;", get_graphics),
            m("getRGB", "(II)I", get_pixel),
            m("getRGB", "(IIII[III)[I", get_pixels),
            m("setRGB", "(III)V", set_pixel),
            m("setRGB", "(IIII[III)V", set_pixels),
            m("getSubimage", "(IIII)Ljava/awt/image/BufferedImage;", |a, c, s| subimage(a, c, s, BUFFERED_IMAGE)),
        ]),
    ClassDef::class(DVB_BUFFERED_IMAGE, IMAGE)
        .fields(&[int("TYPE_ADVANCED", 20), int("TYPE_BASE", 21), prot_field("type", "I")])
        .methods(&[
            m("<init>", "(II)V", |a, c, s| init_dvb(a, c, s, 20)),
            m("<init>", "(III)V", |a, c, s| init_dvb(a, c, s, int_arg(a, 3))),
            m("createGraphics", "()Lorg/dvb/ui/DVBGraphics;", get_graphics),
            m("getImage", "()Ljava/awt/Image;", |a, _, _| Ok(Some(Value::Ref(recv(a, "getImage")?)))),
            m("getWidth", "()I", |a, c, s| extent(a, c, s, |r| r.0)),
            m("getHeight", "()I", |a, c, s| extent(a, c, s, |r| r.1)),
            m("getRGB", "(II)I", get_pixel),
            m("getRGB", "(IIII[III)[I", get_pixels),
            m("setRGB", "(III)V", set_pixel),
            m("setRGB", "(IIII[III)V", set_pixels),
            m("getSubimage", "(IIII)Lorg/dvb/ui/DVBBufferedImage;", |a, c, s| subimage(a, c, s, DVB_BUFFERED_IMAGE)),
            m("dispose", "()V", |a, c, s| {
                if let Some(p) = pixels(c.machine(), s, recv(a, "DVBBufferedImage.dispose")?)? {
                    p.dispose();
                }
                Ok(None)
            }),
            m("toString", "()Ljava/lang/String;", |a, c, _| {
                let name = c.dotted_type_name(recv(a, "DVBBufferedImage.toString")?);
                Ok(Some(Value::Ref(c.new_string(&name)?)))
            }),
        ]),
];

pub fn pixels(
    machine: &mut Machine,
    s: &Session,
    image: JRef,
) -> Result<Option<Arc<Pixels>>, JavaFault> {
    if image.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let id = fget_i32(machine, image, "handle")?;
    Ok(GuiState::lock(s).image(id))
}

pub fn attach(
    machine: &mut Machine,
    s: &Session,
    image: JRef,
    p: Arc<Pixels>,
) -> Result<(), JavaFault> {
    let id = GuiState::lock(s).add_image(p);
    prioritise(machine, image, DEFAULT_PRIORITY)?;
    fset(machine, image, "handle", "I", Value::Int(id))
}

fn forget(machine: &mut Machine, s: &Session, image: JRef) -> Result<(), JavaFault> {
    let id = fget_i32(machine, image, "handle")?;
    fset(machine, image, "handle", "I", Value::Int(0))?;
    GuiState::lock(s).remove_image(id);
    Ok(())
}

/// Decoding starts at once.
pub fn new_encoded(machine: &mut Machine, s: &Session, source: Source) -> Result<JRef, JavaFault> {
    let p = Pixels::encoded(source);
    let decoder = GuiState::lock(s).decoder();
    decoder.request(&p);
    let o = natutil::alloc(machine, IMAGE)?;
    attach(machine, s, o, p)?;
    pressure::note(machine, s, 1 << 20);
    Ok(o)
}

pub fn checked_size(w: i32, h: i32) -> Result<(), JavaFault> {
    // 256 MiB of pixels: beyond any disc's needs, small enough to fail cleanly on a phone.
    let ok = w > 0 && h > 0 && i64::from(w) * i64::from(h) <= 1 << 26;
    if ok {
        Ok(())
    } else {
        Err(JavaFault::IllegalArgumentException { what: format!("image size {w}x{h}") })
    }
}

/// A new transparent in-memory image object.
pub fn new_buffer(
    machine: &mut Machine,
    s: &Session,
    w: i32,
    h: i32,
) -> Result<JRef, JavaFault> {
    checked_size(w, h)?;
    new_from_raster(machine, s, Raster::new(w, h))
}

pub fn new_from_raster(machine: &mut Machine, s: &Session, r: Raster) -> Result<JRef, JavaFault> {
    new_from_pixels(machine, s, r.pixels().len() * 4, Pixels::ready(r))
}

fn new_from_pixels(machine: &mut Machine, s: &Session, bytes: usize, p: Arc<Pixels>) -> Result<JRef, JavaFault> {
    let o = natutil::alloc(machine, BUFFERED_IMAGE)?;
    fset(machine, o, "type", "I", Value::Int(TYPE_INT_ARGB))?;
    attach(machine, s, o, p)?;
    pressure::note(machine, s, bytes);
    Ok(o)
}

fn init_dvb(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, kind: i32) -> Ret {
    start(c.machine(), s, recv(a, "DVBBufferedImage.<init>")?, (int_arg(a, 1), int_arg(a, 2)), kind, Format::Argb)
}

fn allocate(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let palette = ref_arg(a, 4);
    let format = match int_arg(a, 3) {
        1 | 4 | 5 => Format::Opaque,
        8 => Format::Packed([5, 6, 5]),
        9 => Format::Packed([5, 5, 5]),
        10 => Format::Grey(255.0),
        11 => Format::Grey(65535.0),
        12 | 13 => {
            let len = c.machine().arr_len_of(palette)? as i32;
            Format::Indexed(list::read_ints(c.machine(), palette, 0, len)?.into())
        }
        _ => Format::Argb,
    };
    let this = recv(a, "BufferedImage.allocate")?;
    start(c.machine(), s, this, (int_arg(a, 1), int_arg(a, 2)), int_arg(a, 3), format)
}

fn start(
    machine: &mut Machine,
    s: &Session,
    image: JRef,
    (w, h): (i32, i32),
    kind: i32,
    format: Format,
) -> Ret {
    checked_size(w, h)?;
    fset(machine, image, "type", "I", Value::Int(kind))?;
    let mut r = Raster::new(w, h);
    // All pixels are 0, which is the first colour of a palette.
    match &format {
        Format::Argb => {}
        Format::Indexed(palette) => r.pixels_mut().fill(palette[0]),
        _ => r.pixels_mut().fill(format.store(0)),
    }
    attach(machine, s, image, Pixels::formatted(r, format))?;
    pressure::note(machine, s, w as usize * h as usize * 4);
    Ok(None)
}

fn prioritise(machine: &mut Machine, image: JRef, priority: f32) -> Ret {
    fset(machine, image, "accelerationPriority", "F", Value::Float(priority))?;
    Ok(None)
}

/// The decoded image, waiting for the decoder if needed; `None` when there is nothing to draw.
pub fn drawable(
    c: &mut NativeCtx<'_>,
    s: &Session,
    image: JRef,
) -> Result<Option<Raster>, JavaFault> {
    if image.is_null() {
        return Ok(None);
    }
    let Some(p) = pixels(c.machine(), s, image)? else { return Ok(None) };
    let decoder = GuiState::lock(s).decoder();
    p.wait(c.machine(), &decoder, None);
    Ok(p.snapshot())
}

fn extent(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, pick: fn((i32, i32)) -> i32) -> Ret {
    let size = drawable(c, s, recv(a, "Image")?)?.map(|r| (r.width, r.height));
    Ok(Some(Value::Int(size.map_or(-1, pick))))
}

fn get_graphics(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let this = recv(a, "Image.getGraphics")?;
    let Some(r) = drawable(c, s, this)? else {
        return Ok(Some(Value::Ref(JRef::NULL)));
    };
    let bounds = r.bounds();
    let Some(mut p) = pixels(c.machine(), s, this)? else {
        return Ok(Some(Value::Ref(JRef::NULL)));
    };
    if p.is_encoded() {
        // Drawing turns a decoded image into a plain one, so a flush cannot lose the result.
        p = Pixels::ready(r);
        let id = fget_i32(c.machine(), this, "handle")?;
        GuiState::lock(s).set_image(id, Arc::clone(&p));
    }
    let state = GState::new(p, false, (0, 0), bounds);
    Ok(Some(Value::Ref(graphics::new_for_image(c.machine(), s, state)?)))
}

fn scaled_instance(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let Some(src) = drawable(c, s, recv(a, "Image.getScaledInstance")?)? else {
        return Ok(Some(a[0].clone()));
    };
    let (mut w, mut h) = (int_arg(a, 1), int_arg(a, 2));
    let ratio = |n: i32, to: i32, of: i32| (i64::from(n) * i64::from(to) / i64::from(of.max(1))) as i32;
    if w < 0 && h < 0 {
        (w, h) = (src.width, src.height);
    } else if w < 0 {
        w = ratio(src.width, h, src.height).max(1);
    } else if h < 0 {
        h = ratio(src.height, w, src.width).max(1);
    }
    checked_size(w, h)?;
    let is_smooth = int_arg(a, 3) & (SCALE_SMOOTH | SCALE_AREA_AVERAGING) != 0;
    let out = if is_smooth { scale::average(&src, w, h) } else { scale::replicate(&src, w, h) };
    let bytes = out.pixels().len() * 4;
    Ok(Some(Value::Ref(new_from_pixels(c.machine(), s, bytes, Pixels::produced(out))?)))
}

fn with_raster<T>(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    f: impl FnOnce(&mut Raster, &Format) -> Result<T, JavaFault>,
) -> Result<T, JavaFault> {
    let p = pixels(c.machine(), s, recv(a, "BufferedImage")?)?;
    if let Some(p) = p {
        if let Content::Ready(r) = &mut *p.lock() {
            return f(r, p.format());
        }
    }
    Err(JavaFault::IllegalStateException { what: "the image was disposed".into() })
}

fn in_bounds(r: &Raster, area: Rect) -> Result<(), JavaFault> {
    if !area.is_empty() && r.bounds().contains(area) {
        return Ok(());
    }
    let index = if area.x0 < 0 || area.x1 > r.width { area.x0 } else { area.y0 };
    Err(JavaFault::ArrayIndexOutOfBounds { index, length: r.width })
}

fn get_pixel(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (x, y) = (int_arg(a, 1), int_arg(a, 2));
    let v = with_raster(a, c, s, |r, _| {
        in_bounds(r, Rect::xywh(x, y, 1, 1))?;
        Ok(r.get(x, y))
    })?;
    Ok(Some(Value::Int(v)))
}

fn set_pixel(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (x, y, v) = (int_arg(a, 1), int_arg(a, 2), int_arg(a, 3));
    with_raster(a, c, s, |r, format| {
        in_bounds(r, Rect::xywh(x, y, 1, 1))?;
        let at = y as usize * r.width as usize + x as usize;
        r.pixels_mut()[at] = format.store(v);
        Ok(())
    })?;
    Ok(None)
}

/// The `(startX, startY, w, h, array, offset, scansize)` arguments.
struct Block {
    area: Rect,
    array: JRef,
    offset: i32,
    scan: i32,
}

impl Block {
    fn read(a: &[Value]) -> Block {
        Block {
            area: Rect::xywh(int_arg(a, 1), int_arg(a, 2), int_arg(a, 3), int_arg(a, 4)),
            array: ref_arg(a, 5),
            offset: int_arg(a, 6),
            scan: int_arg(a, 7),
        }
    }

    fn row(&self, i: usize) -> Result<i32, JavaFault> {
        i32::try_from(i64::from(self.offset) + i as i64 * i64::from(self.scan))
            .map_err(|_| JavaFault::ArrayIndexOutOfBounds { index: i32::MAX, length: 0 })
    }
}

fn get_pixels(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let mut b = Block::read(a);
    if b.area.is_empty() {
        return Ok(Some(Value::Ref(b.array)));
    }
    let snapshot = with_raster(a, c, s, |r, _| {
        in_bounds(r, b.area)?;
        Ok(Raster::from_pixels(r.width, r.height, r.share()))
    })?;
    if b.array.is_null() {
        let len = b.row(b.area.height() as usize)?;
        b.array = list::new_int_array(c.machine(), &vec![0; len.max(0) as usize])?;
    }
    let w = snapshot.width as usize;
    for (i, y) in (b.area.y0..b.area.y1).enumerate() {
        let row = &snapshot.pixels()[y as usize * w..][b.area.x0 as usize..b.area.x1 as usize];
        list::write_ints(c.machine(), b.array, b.row(i)?, row)?;
    }
    Ok(Some(Value::Ref(b.array)))
}

fn set_pixels(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let b = Block::read(a);
    if b.area.is_empty() {
        return Ok(None);
    }
    let mut rows = Vec::new();
    for i in 0..b.area.height() as usize {
        rows.push(list::read_ints(c.machine(), b.array, b.row(i)?, b.area.width())?);
    }
    with_raster(a, c, s, |r, format| {
        in_bounds(r, b.area)?;
        let w = r.width as usize;
        let px = r.pixels_mut();
        for (y, row) in (b.area.y0 as usize..).zip(&rows) {
            px[y * w..][b.area.x0 as usize..b.area.x1 as usize].copy_from_slice(row);
        }
        format.settle(r, b.area, Format::store);
        Ok(())
    })?;
    Ok(None)
}

fn subimage(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, class: &str) -> Ret {
    let area = Rect::xywh(int_arg(a, 1), int_arg(a, 2), int_arg(a, 3), int_arg(a, 4));
    let part = with_raster(a, c, s, |r, format| {
        in_bounds(r, area)?;
        let mut out = Vec::with_capacity(area.width() as usize * area.height() as usize);
        for row in r.pixels().chunks_exact(r.width as usize).skip(area.y0 as usize).take(area.height() as usize) {
            out.extend_from_slice(&row[area.x0 as usize..area.x1 as usize]);
        }
        let part = Raster::from_pixels(area.width(), area.height(), Arc::new(out));
        Ok(Pixels::formatted(part, format.clone()))
    })?;
    let this = recv(a, "getSubimage")?;
    let kind = fget_i32(c.machine(), this, "type")?;
    let o = natutil::alloc(c.machine(), class)?;
    fset(c.machine(), o, "type", "I", Value::Int(kind))?;
    if class == BUFFERED_IMAGE {
        let model = fget_ref(c.machine(), this, "colorModel")?;
        fset(c.machine(), o, "colorModel", COLOR_MODEL, Value::Ref(model))?;
    }
    attach(c.machine(), s, o, part)?;
    Ok(Some(Value::Ref(o)))
}

/// `prepareImage`: start loading. The observer hears of the end of it, unless the image was
/// loaded for an earlier one.
pub fn prepare(c: &mut NativeCtx<'_>, s: &Session, image: JRef, observer: JRef) -> Ret {
    let Some(p) = pixels(c.machine(), s, image)? else {
        return Ok(Some(Value::Int(1)));
    };
    let decoder = GuiState::lock(s).decoder();
    decoder.request(&p);
    let is_first = !observer.is_null() && p.is_first_observer();
    let is_loaded = p.settled() && !p.failed();
    if !observer.is_null() && (is_first || !is_loaded) {
        let context = crate::app::context::current(c.machine(), s);
        queue::post_observe(c.machine(), s, context, image, observer)?;
    }
    Ok(Some(Value::Int((is_loaded && !(is_first && p.is_encoded())) as i32)))
}

/// `checkImage`: the `ImageObserver` flags reached so far.
pub fn check(c: &mut NativeCtx<'_>, s: &Session, image: JRef) -> Ret {
    let p = pixels(c.machine(), s, image)?;
    let flags = match p.as_ref().map(|p| p.lock()).as_deref() {
        None | Some(Content::Ready(_)) => ALLBITS | SIZE_KNOWN,
        Some(Content::Failed) => ERROR | ABORT,
        Some(Content::Unloaded | Content::Loading) => 0,
    };
    Ok(Some(Value::Int(flags)))
}

/// Wait for an image and call `imageUpdate` on its observer.
pub fn notify_observer(
    machine: &mut Machine,
    s: &Session,
    image: JRef,
    observer: JRef,
) -> Result<(), JavaFault> {
    let Some(p) = pixels(machine, s, image)? else { return Ok(()) };
    let decoder = GuiState::lock(s).decoder();
    p.wait(machine, &decoder, None);
    let (flags, w, h) = match p.snapshot() {
        Some(r) => (ALLBITS | SIZE_KNOWN, r.width, r.height),
        None => (ERROR | ABORT, -1, -1),
    };
    let args = [
        Value::Ref(image),
        Value::Int(flags),
        Value::Int(0),
        Value::Int(0),
        Value::Int(w),
        Value::Int(h),
    ];
    machine
        .call_method(observer, "imageUpdate", "(Ljava/awt/Image;IIIII)Z", &args)
        .map(|_| ())
        .map_err(natutil::jf)
}
