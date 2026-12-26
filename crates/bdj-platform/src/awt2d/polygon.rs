//! Even-odd polygon fill.

use super::composite::Composite;
use super::geom::Rect;
use super::paint::Painter;
use super::raster::Raster;

/// Fills a polygon by the even-odd rule, painting pixels whose centre is inside.
pub fn fill_polygon(
    dst: &mut Raster,
    clip: Rect,
    points: &[(i32, i32)],
    color: i32,
    comp: Composite,
) -> Rect {
    let mut p = Painter::new(dst, clip, color, comp);
    scan(points, p.clip, |y, x0, x1| p.span(y.into(), x0, x1));
    p.finish()
}

/// Emits the rows of a polygon inside `clip` as `(y, x0, x1)`, top to bottom and left to
/// right; the spans may reach past the clip's sides.
pub(super) fn scan(points: &[(i32, i32)], clip: Rect, mut emit: impl FnMut(i32, i64, i64)) {
    let (Some(top), Some(bottom)) = (
        points.iter().map(|q| q.1).min(),
        points.iter().map(|q| q.1).max(),
    ) else {
        return;
    };
    let mut crossings: Vec<i64> = Vec::new();
    for y in top.max(clip.y0)..bottom.min(clip.y1) {
        crossings.clear();
        let next = points.iter().cycle().skip(1);
        crossings.extend(
            points
                .iter()
                .zip(next)
                .filter_map(|(&a, &b)| crossing(a, b, y)),
        );
        crossings.sort_unstable();
        for &[x0, x1] in crossings.as_chunks().0 {
            emit(y, x0, x1);
        }
    }
}

/// The first pixel whose centre is on or right of the edge at the centre of row `y`.
fn crossing(a: (i32, i32), b: (i32, i32), y: i32) -> Option<i64> {
    let (a, b) = if a.1 <= b.1 { (a, b) } else { (b, a) };
    if y < a.1 || y >= b.1 {
        return None;
    }
    let wide = |v: i32| i128::from(v);
    let dy = wide(b.1) - wide(a.1);
    let num = (2 * (wide(y) - wide(a.1)) + 1) * (wide(b.0) - wide(a.0)) - dy;
    let steps = -(-num).div_euclid(2 * dy);
    Some(i64::from(a.0) + steps as i64)
}

#[cfg(test)]
mod tests {
    use super::super::testart::{draw, INK};
    use super::*;

    type Case = (&'static str, &'static [(i32, i32)], [&'static str; 5]);

    #[test]
    fn fills() {
        let cases: [Case; 7] = [
            (
                "square matches fill_rect",
                &[(1, 1), (4, 1), (4, 4), (1, 4)],
                [".....", ".###.", ".###.", ".###.", "....."],
            ),
            (
                "right triangle",
                &[(0, 0), (5, 5), (0, 5)],
                [".....", "#....", "##...", "###..", "####."],
            ),
            (
                "opposite triangle takes only the rest",
                &[(0, 0), (5, 0), (5, 5)],
                ["#####", ".####", "..###", "...##", "....#"],
            ),
            (
                "overlap is a hole",
                &[
                    (0, 0),
                    (5, 0),
                    (5, 5),
                    (0, 5),
                    (0, 0),
                    (1, 1),
                    (4, 1),
                    (4, 4),
                    (1, 4),
                    (1, 1),
                ],
                ["#####", "#...#", "#...#", "#...#", "#####"],
            ),
            ("empty", &[], ["....."; 5]),
            ("degenerate", &[(0, 0), (4, 4)], ["....."; 5]),
            (
                "extreme",
                &[
                    (i32::MIN, i32::MIN),
                    (i32::MAX, i32::MIN),
                    (i32::MAX, i32::MAX),
                    (i32::MIN, i32::MAX),
                ],
                ["#####"; 5],
            ),
        ];
        for (name, points, want) in cases {
            let got = draw(5, 5, |r, clip| {
                fill_polygon(r, clip, points, INK, Composite::default())
            });
            assert_eq!(got, want, "{name}");
        }
    }
}
