use crate::font::outline::{Contour, MAX_COORD};
use crate::font::sfnt::FontError;

/// A FontMatrix: `x' = m0·x + m2·y + m4`, `y' = m1·x + m3·y + m5`.
pub type Matrix = [f64; 6];

pub type Point = (f64, f64);

const MAX_CURVE_LINES: f64 = 64.0;

pub enum Segment {
    Line(Point),
    Cubic(Point, Point, Point),
}

pub struct Subpath {
    pub start: Point,
    pub segments: Vec<Segment>,
}

impl Subpath {
    /// Flatten into 26.6 pixels, y down. `matrix` maps font units to ems.
    /// `None` means the subpath encloses nothing.
    pub fn flatten(&self, matrix: &Matrix, size: i32) -> Result<Option<Contour>, FontError> {
        let scale = f64::from(size) * 64.0;
        let to_pixels = |(x, y): Point| {
            let [a, b, c, d, e, f] = matrix;
            ((a * x + c * y + e) * scale, -(b * x + d * y + f) * scale)
        };
        let mut current = to_pixels(self.start);
        let mut points = vec![current];
        for segment in &self.segments {
            match *segment {
                Segment::Line(end) => {
                    current = to_pixels(end);
                    points.push(current);
                }
                Segment::Cubic(c1, c2, end) => {
                    let curve = [current, to_pixels(c1), to_pixels(c2), to_pixels(end)];
                    flatten_cubic(curve, &mut points);
                    current = curve[3];
                }
            }
        }
        let mut pts = Vec::with_capacity(points.len());
        for (x, y) in points {
            if x.abs().max(y.abs()) > MAX_COORD as f64 {
                return Err(FontError("CFF outline coordinate out of range".into()));
            }
            let point = (x.round() as i32, y.round() as i32);
            if pts.last() != Some(&point) {
                pts.push(point);
            }
        }
        if pts.len() > 1 && pts.first() == pts.last() {
            pts.pop();
        }
        Ok((pts.len() > 1).then_some(Contour { pts }))
    }
}

/// Splits the curve evenly so each chord stays within one 26.6 unit of it:
/// `n` chords deviate by at most `0.75 · bend / n²`.
fn flatten_cubic([p0, c1, c2, p3]: [Point; 4], points: &mut Vec<Point>) {
    let bend = [
        p0.0 - 2.0 * c1.0 + c2.0,
        p0.1 - 2.0 * c1.1 + c2.1,
        c1.0 - 2.0 * c2.0 + p3.0,
        c1.1 - 2.0 * c2.1 + p3.1,
    ]
    .iter()
    .fold(0.0, |max: f64, v| max.max(v.abs()));
    // The per-axis maximum understates a diagonal bend by up to sqrt(2).
    let lines = (0.75 * std::f64::consts::SQRT_2 * bend)
        .sqrt()
        .ceil()
        .clamp(1.0, MAX_CURVE_LINES) as u32;
    for i in 1..lines {
        let t = f64::from(i) / f64::from(lines);
        let s = 1.0 - t;
        let weights = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
        let mix = |axis: [f64; 4]| -> f64 { axis.iter().zip(weights).map(|(v, w)| v * w).sum() };
        points.push((mix([p0.0, c1.0, c2.0, p3.0]), mix([p0.1, c1.1, c2.1, p3.1])));
    }
    points.push(p3);
}
