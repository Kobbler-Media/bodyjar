//! Ovals, arcs and rounded rectangles, solved row by row in integers.
#![allow(clippy::too_many_arguments)]

use super::composite::Composite;
use super::geom::Rect;
use super::paint::Painter;
use super::raster::Raster;

type Span = (i64, i64);

/// Fills a rectangle whose corners are quarter ellipses of `aw` by `ah`.
pub fn fill_round_rect(
    dst: &mut Raster,
    clip: Rect,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    aw: i32,
    ah: i32,
    color: i32,
    comp: Composite,
) -> Rect {
    let shape = RoundBox::filled(w, h, aw, ah);
    paint(dst, clip, (x, y), shape, false, None, color, comp)
}

/// Outlines a rounded rectangle, covering `w + 1` by `h + 1` pixels.
pub fn draw_round_rect(
    dst: &mut Raster,
    clip: Rect,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    aw: i32,
    ah: i32,
    color: i32,
    comp: Composite,
) -> Rect {
    let shape = RoundBox::outlined(w, h, aw, ah);
    paint(dst, clip, (x, y), shape, true, None, color, comp)
}

pub fn fill_oval(
    dst: &mut Raster,
    clip: Rect,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: i32,
    comp: Composite,
) -> Rect {
    fill_round_rect(dst, clip, x, y, w, h, w, h, color, comp)
}

/// Outlines an ellipse, covering `w + 1` by `h + 1` pixels.
pub fn draw_oval(
    dst: &mut Raster,
    clip: Rect,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: i32,
    comp: Composite,
) -> Rect {
    paint(
        dst,
        clip,
        (x, y),
        RoundBox::outlined(w, h, w, h),
        true,
        None,
        color,
        comp,
    )
}

/// Fills a pie slice; degrees run counter-clockwise from three o'clock and are
/// stretched with the rectangle, so 45 always points at its corner.
pub fn fill_arc(
    dst: &mut Raster,
    clip: Rect,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    start: i32,
    extent: i32,
    color: i32,
    comp: Composite,
) -> Rect {
    let wedge = Wedge::new(start, extent);
    paint(
        dst,
        clip,
        (x, y),
        RoundBox::filled(w, h, w, h),
        false,
        Some(wedge),
        color,
        comp,
    )
}

/// Outlines the curved part of an arc; angles are as for [`fill_arc`].
pub fn draw_arc(
    dst: &mut Raster,
    clip: Rect,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    start: i32,
    extent: i32,
    color: i32,
    comp: Composite,
) -> Rect {
    let wedge = Wedge::new(start, extent);
    paint(
        dst,
        clip,
        (x, y),
        RoundBox::outlined(w, h, w, h),
        true,
        Some(wedge),
        color,
        comp,
    )
}

fn paint(
    dst: &mut Raster,
    clip: Rect,
    (x, y): (i32, i32),
    shape: Option<RoundBox>,
    outline: bool,
    wedge: Option<Wedge>,
    color: i32,
    comp: Composite,
) -> Rect {
    let Some(shape) = shape else {
        return Rect::default();
    };
    let (x, y) = (i64::from(x), i64::from(y));
    let mut p = Painter::new(dst, clip, color, comp);
    for row in p.rows(y, shape.h) {
        let spans = if outline {
            shape.outline(row)
        } else {
            [shape.row(row), (0, 0)]
        };
        let parts = match &wedge {
            Some(wedge) => wedge.row(shape.w, shape.h, row),
            None => [(0, shape.w), (0, 0)],
        };
        for s in spans {
            for part in parts {
                p.span(y + row, x + s.0.max(part.0), x + s.1.min(part.1));
            }
        }
    }
    p.finish()
}

/// A box with elliptical corners; an ellipse is the case where they fill it.
struct RoundBox {
    w: i64,
    h: i64,
    aw: i64,
    ah: i64,
}

impl RoundBox {
    fn filled(w: i32, h: i32, aw: i32, ah: i32) -> Option<RoundBox> {
        let (w, h) = (i64::from(w), i64::from(h));
        let (aw, ah) = (
            i64::from(aw).clamp(0, w.max(0)),
            i64::from(ah).clamp(0, h.max(0)),
        );
        (w > 0 && h > 0).then_some(RoundBox { w, h, aw, ah })
    }

    /// The outer edge of a one-pixel pen centred on the shape.
    fn outlined(w: i32, h: i32, aw: i32, ah: i32) -> Option<RoundBox> {
        let (w, h) = (i64::from(w), i64::from(h));
        let grow = |arc: i32, side: i64| {
            if arc > 0 {
                i64::from(arc).min(side) + 1
            } else {
                0
            }
        };
        (w >= 0 && h >= 0).then(|| RoundBox {
            w: w + 1,
            h: h + 1,
            aw: grow(aw, w),
            ah: grow(ah, h),
        })
    }

    /// The covered columns of a row; empty outside the box.
    fn row(&self, row: i64) -> Span {
        if row < 0 || row >= self.h {
            return (0, 0);
        }
        // Distances are doubled so that pixel centres are integers.
        let from_edge = 2 * row.min(self.h - 1 - row) + 1;
        if self.aw == 0 || from_edge >= self.ah {
            return (0, self.w);
        }
        let (aw, ah) = (self.aw as u128, self.ah as u128);
        let v = ah - from_edge as u128;
        let reach = (aw * aw * (ah * ah - v * v) / (ah * ah)).isqrt() as i64;
        // Thin ellipses keep their middle pixels so that no row is lost.
        let reach = reach.max(1 - self.aw % 2);
        let inset = (self.aw - reach) / 2;
        (inset, self.w - inset)
    }

    /// The columns of a row with an uncovered neighbour left, right, above or below.
    fn outline(&self, row: i64) -> [Span; 2] {
        let (l, r) = self.row(row);
        let (above, below) = (self.row(row - 1), self.row(row + 1));
        let inner_l = (l + 1).max(above.0).max(below.0);
        let inner_r = (r - 1).min(above.1).min(below.1);
        if inner_l < inner_r {
            [(l, inner_l), (inner_r, r)]
        } else {
            [(l, r), (0, 0)]
        }
    }
}

enum Wedge {
    Nothing,
    Everything,
    /// Counter-clockwise from the first ray to the second; `reflex` past 180 degrees.
    Between {
        from: Ray,
        to: Ray,
        reflex: bool,
    },
}

/// A direction in fixed point, y up.
type Ray = (i128, i128);

fn ray(degrees: i64) -> Ray {
    const ONE: f64 = (1u32 << 30) as f64;
    let (sin, cos) = (degrees.rem_euclid(360) as f64).to_radians().sin_cos();
    ((cos * ONE).round() as i128, (sin * ONE).round() as i128)
}

impl Wedge {
    fn new(start: i32, extent: i32) -> Wedge {
        let (start, extent) = (i64::from(start), i64::from(extent));
        match extent.abs() {
            0 => Wedge::Nothing,
            360.. => Wedge::Everything,
            sweep => {
                let from = start + extent.min(0);
                Wedge::Between {
                    from: ray(from),
                    to: ray(from + sweep),
                    reflex: sweep > 180,
                }
            }
        }
    }

    /// The columns of a `w` by `h` box row inside the wedge, as disjoint spans.
    fn row(&self, w: i64, h: i64, row: i64) -> [Span; 2] {
        let (from, to, reflex) = match self {
            Wedge::Nothing => return [(0, 0); 2],
            Wedge::Everything => return [(0, w), (0, 0)],
            Wedge::Between { from, to, reflex } => (*from, *to, *reflex),
        };
        let a = left_of(from, w, h, row);
        let b = left_of((-to.0, -to.1), w, h, row);
        let overlap = (a.0.max(b.0), a.1.min(b.1));
        if !reflex {
            [overlap, (0, 0)]
        } else if overlap.0 <= overlap.1 && a.0 < a.1 && b.0 < b.1 {
            [(a.0.min(b.0), a.1.max(b.1)), (0, 0)]
        } else {
            [a, b]
        }
    }
}

/// The columns whose centre is on or counter-clockwise of a ray's line, with the
/// box stretched to a square. The cross product is linear in the column.
fn left_of(ray: Ray, w: i64, h: i64, row: i64) -> Span {
    let (wide_w, wide_h) = (i128::from(w), i128::from(h));
    let up = (wide_h - 2 * i128::from(row) - 1) * wide_w;
    let slope = -2 * ray.1 * wide_h;
    let at_zero = ray.0 * up - ray.1 * (1 - wide_w) * wide_h;
    let clamp = |v: i128| v.clamp(0, wide_w) as i64;
    match slope.signum() {
        1 => (clamp(-at_zero.div_euclid(slope)), w),
        -1 => (0, clamp(at_zero.div_euclid(-slope) + 1)),
        _ if at_zero >= 0 => (0, w),
        _ => (0, 0),
    }
}

#[cfg(test)]
#[path = "round_tests.rs"]
mod tests;
