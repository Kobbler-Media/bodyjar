//! Drawing calls on a Java `Graphics`, and placement of content in an area.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::{font, image};
use crate::gui::queue;
use crate::session::Session;

pub fn set_color(c: &mut NativeCtx<'_>, g: JRef, color: JRef) -> Result<(), JavaFault> {
    queue::call_void(c.machine(), g, "setColor", "(Ljava/awt/Color;)V", &[Value::Ref(color)])
}

pub fn set_font(c: &mut NativeCtx<'_>, g: JRef, font: JRef) -> Result<(), JavaFault> {
    queue::call_void(c.machine(), g, "setFont", "(Ljava/awt/Font;)V", &[Value::Ref(font)])
}

/// Empty areas are skipped.
pub fn fill(c: &mut NativeCtx<'_>, g: JRef, area: [i32; 4]) -> Result<(), JavaFault> {
    if area[2] <= 0 || area[3] <= 0 {
        return Ok(());
    }
    queue::call_void(c.machine(), g, "fillRect", "(IIII)V", &area.map(Value::Int))
}

/// The outline of an area, `width` pixels wide.
pub fn frame(
    c: &mut NativeCtx<'_>,
    g: JRef,
    [x, y, w, h]: [i32; 4],
    width: i32,
) -> Result<(), JavaFault> {
    fill(c, g, [x, y, w, width])?;
    fill(c, g, [x, y + h - width, w, width])?;
    fill(c, g, [x, y, width, h])?;
    fill(c, g, [x + w - width, y, width, h])
}

/// `drawString` with the baseline at `(x, y)`.
pub fn text(c: &mut NativeCtx<'_>, g: JRef, s: &str, x: i32, y: i32) -> Result<(), JavaFault> {
    let s = c.new_string(s)?;
    let args = [Value::Ref(s), Value::Int(x), Value::Int(y)];
    queue::call_void(c.machine(), g, "drawString", "(Ljava/lang/String;II)V", &args)
}

pub fn image(
    c: &mut NativeCtx<'_>,
    g: JRef,
    img: JRef,
    [x, y, w, h]: [i32; 4],
    observer: JRef,
) -> Result<bool, JavaFault> {
    let args = [
        Value::Ref(img),
        Value::Int(x),
        Value::Int(y),
        Value::Int(w),
        Value::Int(h),
        Value::Ref(observer),
    ];
    let desc = "(Ljava/awt/Image;IIIILjava/awt/image/ImageObserver;)Z";
    Ok(c.call_method(g, "drawImage", desc, &args)? == Value::Int(1))
}

/// An image's size once decoded; `None` for a broken one.
pub fn image_size(
    c: &mut NativeCtx<'_>,
    s: &Session,
    img: JRef,
) -> Result<Option<(i32, i32)>, JavaFault> {
    Ok(image::drawable(c, s, img)?.map(|r| (r.width, r.height)))
}

/// Text measurement in a widget's font.
pub struct Metrics {
    face: std::sync::Arc<bdj_graphics::font::FaceModel>,
    size: i32,
    /// Pixels above the baseline.
    pub ascent: i32,
    pub line: i32,
}

impl Metrics {
    pub fn new(c: &mut NativeCtx<'_>, s: &Session, f: JRef) -> Result<Metrics, JavaFault> {
        let (face, size) = font::resolve(c.machine(), s, f)?;
        let line = font::line(s, &face, size);
        Ok(Metrics { face, size, ascent: line.ascent, line: line.height() })
    }

    pub fn width(&self, s: &Session, text: &str) -> i32 {
        font::text_width(s, &self.face, self.size, text)
    }
}

/// The offset of something `size` long in a `space`, for one alignment axis:
/// 0 is the start, 2 the end; centre and justify are the middle.
pub fn align(space: i32, size: i32, alignment: i32) -> i32 {
    match alignment {
        0 => 0,
        2 => space - size,
        _ => (space - size) / 2,
    }
}

/// Where an image of a size goes in an area under `HVisible` alignment and resize modes.
pub fn place(
    [x, y, w, h]: [i32; 4],
    (iw, ih): (i32, i32),
    (halign, valign): (i32, i32),
    resize: i32,
) -> [i32; 4] {
    let (iw, ih) = match resize {
        1 if iw > 0 && ih > 0 => {
            let fit = |n: i32, to: i32, of: i32| (i64::from(n) * i64::from(to) / i64::from(of)) as i32;
            if i64::from(w) * i64::from(ih) <= i64::from(h) * i64::from(iw) {
                (w, fit(ih, w, iw).max(1))
            } else {
                (fit(iw, h, ih).max(1), h)
            }
        }
        2 => (w, h),
        _ => (iw, ih),
    };
    [x + align(w, iw, halign), y + align(h, ih, valign / 4), iw, ih]
}

#[cfg(test)]
mod tests {
    use super::place;

    #[test]
    fn images_are_aligned_and_scaled() {
        const AREA: [i32; 4] = [2, 3, 40, 20];
        for (size, align, resize, want) in [
            ((10, 10), (0, 0), 0, [2, 3, 10, 10]),
            ((10, 10), (1, 4), 0, [17, 8, 10, 10]),
            ((10, 10), (2, 8), 0, [32, 13, 10, 10]),
            ((10, 10), (3, 12), 0, [17, 8, 10, 10]),
            ((60, 10), (1, 0), 0, [-8, 3, 60, 10]),
            ((10, 10), (2, 0), 1, [22, 3, 20, 20]),
            ((80, 10), (0, 8), 1, [2, 18, 40, 5]),
            ((10, 10), (2, 8), 2, [2, 3, 40, 20]),
        ] {
            assert_eq!(place(AREA, size, align, resize), want, "{size:?} {align:?} {resize}");
        }
    }
}
