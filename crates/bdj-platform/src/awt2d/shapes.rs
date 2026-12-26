//! Filled and outlined shapes. No pixel is composited twice within one call.
#![allow(clippy::too_many_arguments)]

use super::composite::{Composite, Rule};
use super::geom::Rect;
use super::paint::{clip_span, Painter};
use super::raster::Raster;

pub use super::polygon::fill_polygon;
pub use super::round::{
    draw_arc, draw_oval, draw_round_rect, fill_arc, fill_oval, fill_round_rect,
};

pub fn fill_rect(dst: &mut Raster, clip: Rect, r: Rect, color: i32, comp: Composite) -> Rect {
    let mut p = Painter::new(dst, clip.intersect(r), color, comp);
    let area = p.clip;
    for y in area.y0..area.y1 {
        p.span(y.into(), area.x0.into(), area.x1.into());
    }
    p.finish()
}

/// Stores `color` over a rectangle without compositing.
pub fn clear_rect(dst: &mut Raster, clip: Rect, r: Rect, color: i32) -> Rect {
    fill_rect(
        dst,
        clip,
        r,
        color,
        Composite {
            rule: Rule::Src,
            alpha: 1.0,
        },
    )
}

/// Draws a one-pixel line including both end points.
pub fn draw_line(
    dst: &mut Raster,
    clip: Rect,
    x1: i32,
    y1: i32,
    x2: i32,
    y2: i32,
    color: i32,
    comp: Composite,
) -> Rect {
    let mut p = Painter::new(dst, clip, color, comp);
    line_spans(p.clip, (x1, y1), (x2, y2), |y, x0, x1| p.span(y, x0, x1));
    p.finish()
}

/// Outlines a rectangle, covering `w + 1` by `h + 1` pixels.
pub fn draw_rect(
    dst: &mut Raster,
    clip: Rect,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    color: i32,
    comp: Composite,
) -> Rect {
    if w < 0 || h < 0 {
        return Rect::default();
    }
    let (x, y, w, h) = (i64::from(x), i64::from(y), i64::from(w), i64::from(h));
    let mut p = Painter::new(dst, clip, color, comp);
    for row in p.rows(y, h + 1) {
        if row == 0 || row == h || w == 0 {
            p.span(y + row, x, x + w + 1);
        } else {
            p.span(y + row, x, x + 1);
            p.span(y + row, x + w, x + w + 1);
        }
    }
    p.finish()
}

/// Outlines a polygon, joining the last point to the first.
pub fn draw_polygon(
    dst: &mut Raster,
    clip: Rect,
    points: &[(i32, i32)],
    color: i32,
    comp: Composite,
) -> Rect {
    let closing = points.last().copied().zip(points.first().copied());
    draw_segments(dst, clip, points, closing, color, comp)
}

pub fn draw_polyline(
    dst: &mut Raster,
    clip: Rect,
    points: &[(i32, i32)],
    color: i32,
    comp: Composite,
) -> Rect {
    let dot = (points.len() == 1).then(|| (points[0], points[0]));
    draw_segments(dst, clip, points, dot, color, comp)
}

type Segment = ((i32, i32), (i32, i32));

fn draw_segments(
    dst: &mut Raster,
    clip: Rect,
    points: &[(i32, i32)],
    extra: Option<Segment>,
    color: i32,
    comp: Composite,
) -> Rect {
    let mut p = Painter::new(dst, clip, color, comp);
    let clip = p.clip;
    let mut spans = Vec::new();
    for (a, b) in points.windows(2).map(|s| (s[0], s[1])).chain(extra) {
        line_spans(clip, a, b, |y, x0, x1| {
            spans.extend(clip_span(clip, y, x0, x1))
        });
    }
    // Segments share joints and may cross, so merge before compositing.
    spans.sort_unstable();
    let mut spans = spans.into_iter();
    let Some(mut run) = spans.next() else {
        return p.finish();
    };
    for next in spans {
        if next.0 == run.0 && next.1 <= run.2 {
            run.2 = run.2.max(next.2);
        } else {
            p.span(run.0.into(), run.1.into(), run.2.into());
            run = next;
        }
    }
    p.span(run.0.into(), run.1.into(), run.2.into());
    p.finish()
}

/// Bresenham from `from` to `to`, emitting `(y, x0, x1)` spans. Steps outside the
/// clip along the major axis are skipped arithmetically, so far-off end points
/// cost nothing and do not bend the visible part.
fn line_spans(clip: Rect, from: (i32, i32), to: (i32, i32), mut emit: impl FnMut(i64, i64, i64)) {
    if clip.is_empty() {
        return;
    }
    let (x1, y1) = (i64::from(from.0), i64::from(from.1));
    let (dx, dy) = (i64::from(to.0) - x1, i64::from(to.1) - y1);
    let steep = dy.abs() > dx.abs();
    let (major, minor, d_major, d_minor, lo, hi) = if steep {
        (y1, x1, dy, dx, clip.y0, clip.y1)
    } else {
        (x1, y1, dx, dy, clip.x0, clip.x1)
    };
    let (lo, hi) = (i64::from(lo), i64::from(hi) - 1);
    let (steps, rise) = (d_major.abs(), d_minor.abs());
    let (first, last) = if d_major >= 0 {
        (lo - major, hi - major)
    } else {
        (major - hi, major - lo)
    };
    let (first, last) = (first.max(0), last.min(steps));
    if first > last {
        return;
    }

    let den = (2 * steps).max(1);
    let num = (2 * i128::from(first) * i128::from(rise) + i128::from(steps) - 1).max(0);
    let mut offset = (num / i128::from(den)) as i64;
    let mut rem = (num % i128::from(den)) as i64;
    let mut run_start = first;
    for k in first..=last {
        let across = minor + d_minor.signum() * offset;
        rem += 2 * rise;
        let turns = rem >= den;
        if turns {
            rem -= den;
            offset += 1;
        }
        if steep {
            emit(major + d_major.signum() * k, across, across + 1);
        } else if turns || k == last {
            let (a, b) = (
                major + d_major.signum() * run_start,
                major + d_major.signum() * k,
            );
            emit(across, a.min(b), a.max(b) + 1);
            run_start = k + 1;
        }
    }
}

#[cfg(test)]
#[path = "shapes_tests.rs"]
mod tests;
