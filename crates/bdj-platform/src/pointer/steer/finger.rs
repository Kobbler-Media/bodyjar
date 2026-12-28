//! What a finger meant that landed beside something small.

use std::collections::BTreeSet;

use crate::awt2d::geom::Rect;

use super::aim::{distance, EDGE, REACH};
use super::boxes::centre;
use super::eye::{luma, Eye, CONTRAST, TILE};

/// The least and the most that the head of an arrow measures from its back to its tip and across.
const LEAST: i32 = 5;
const MOST: i32 = 48;
/// How far the outline of a head may be off, in pixels.
const ROUGH: i32 = 2;

/// The middle of the arrow head nearest to a point, if the point is on nothing and nothing is drawn in
/// between. Otherwise the point itself.
pub fn meant(eye: &Eye, at: (i32, i32)) -> (i32, i32) {
    let mut seen = BTreeSet::new();
    let mut nearest: Option<(i32, Rect)> = None;
    for y in steps(at.1 - REACH, at.1 + REACH) {
        for x in steps(at.0 - REACH, at.0 + REACH) {
            if !is_edge(eye, (x, y)) || seen.contains(&(x, y)) {
                continue;
            }
            let Some(rect) = outline(eye, (x, y), &mut seen) else { continue };
            let d = distance(at, rect);
            if d <= REACH && nearest.is_none_or(|n| d < n.0) && is_head(eye, rect) && is_open(eye, at, rect) {
                nearest = Some((d, rect));
            }
        }
    }
    nearest.map_or(at, |(_, rect)| centre(rect))
}

/// The corners of the tiles between two coordinates.
fn steps(from: i32, to: i32) -> impl Iterator<Item = i32> {
    (from.div_euclid(TILE)..=to.div_euclid(TILE)).map(|t| t * TILE)
}

fn is_edge(eye: &Eye, (x, y): (i32, i32)) -> bool {
    eye.bounds().contains(Rect::xywh(x, y, 1, 1)) && eye.edge_at(x, y)
}

/// The box around the edges connected to a tile, unless that is larger than any head.
fn outline(eye: &Eye, tile: (i32, i32), seen: &mut BTreeSet<(i32, i32)>) -> Option<Rect> {
    let mut rect = Rect::xywh(tile.0, tile.1, TILE, TILE);
    let mut own = BTreeSet::from([tile]);
    let mut next = vec![tile];
    while let Some((x, y)) = next.pop() {
        rect = rect.union(Rect::xywh(x, y, TILE, TILE));
        if rect.width() > MOST + 2 * TILE || rect.height() > MOST + 2 * TILE {
            seen.extend(own);
            return None;
        }
        let around = [-TILE, 0, TILE].into_iter().flat_map(|dy| [-TILE, 0, TILE].map(|dx| (x + dx, y + dy)));
        for tile in around.filter(|t| is_edge(eye, *t)) {
            if own.insert(tile) {
                next.push(tile);
            }
        }
    }
    seen.extend(own);
    Some(rect)
}

/// Whether there is nothing but what is behind a box from a point to it, and right around the point.
fn is_open(eye: &Eye, at: (i32, i32), rect: Rect) -> bool {
    let behind = behind(eye, rect);
    let is_free = |(x, y): (i32, i32)| {
        let point = Rect::xywh(x, y, 1, 1);
        rect.contains(point) || eye.bounds().contains(point) && (light(eye, x, y) - behind).abs() < CONTRAST
    };
    let to = centre(rect);
    let far = (to.0 - at.0).abs().max((to.1 - at.1).abs()).max(1);
    let mut around = (-EDGE..=EDGE).flat_map(|dy| (-EDGE..=EDGE).map(move |dx| (at.0 + dx, at.1 + dy)));
    around.all(is_free) && (0..=far).all(|i| is_free((at.0 + (to.0 - at.0) * i / far, at.1 + (to.1 - at.1) * i / far)))
}

fn light(eye: &Eye, x: i32, y: i32) -> i32 {
    luma(eye.pixels()[(y * eye.bounds().width() + x) as usize])
}

/// How light it is right above and below a box.
fn behind(eye: &Eye, r: Rect) -> i32 {
    (r.x0..r.x1).map(|x| light(eye, x, r.y0 - 1) + light(eye, x, r.y1)).sum::<i32>() / (2 * r.width())
}

/// Whether what is in a box gets evenly narrower from one side to a tip in the middle of the other.
fn is_head(eye: &Eye, rect: Rect) -> bool {
    let grown = Rect::new(rect.x0 - 1, rect.y0 - 1, rect.x1 + 1, rect.y1 + 1);
    if !eye.bounds().contains(grown) {
        return false;
    }
    let behind = behind(eye, rect);
    let is_drawn = |x: i32, y: i32| (light(eye, x, y) - behind).abs() >= CONTRAST;
    let across = |x: i32| extent((rect.y0..rect.y1).filter(|y| is_drawn(x, *y)));
    let down = |y: i32| extent((rect.x0..rect.x1).filter(|x| is_drawn(*x, y)));
    let columns: Vec<_> = (rect.x0..rect.x1).filter_map(across).collect();
    let rows: Vec<_> = (rect.y0..rect.y1).filter_map(down).collect();
    [columns, rows].into_iter().any(|lines| narrows(&lines) || narrows(&lines.iter().rev().copied().collect::<Vec<_>>()))
}

fn extent(mut drawn: impl Iterator<Item = i32>) -> Option<(i32, i32)> {
    let first = drawn.next()?;
    Some((first, drawn.last().unwrap_or(first) + 1))
}

/// The same for lines from the back to the tip, each with its first and last pixel.
fn narrows(lines: &[(i32, i32)]) -> bool {
    let long = lines.len() as i32;
    let Some(back) = lines.iter().map(|l| l.1 - l.0).max() else { return false };
    if !(LEAST..=MOST).contains(&long) || !(2 * LEAST..=MOST).contains(&back) || long > 2 * back {
        return false;
    }
    let wide = |i: i32| lines[i as usize].1 - lines[i as usize].0;
    let middle = lines[0].0 + lines[0].1;
    // A blunt tip, or the thickness of the strokes of an open head.
    let tip = wide(long - 1);
    tip * 5 <= back * 2
        && wide(0) + 2 * ROUGH >= back
        && lines.iter().all(|l| (l.0 + l.1 - middle).abs() <= 2 * ROUGH)
        && (1..long).all(|i| wide(i) <= wide(i - 1) + ROUGH)
        && (wide(long / 2) - (back + tip) / 2).abs() <= ROUGH + back / 12
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: i32 = 160;
    const MIDDLE: i32 = 80;

    type Shape = fn(i32, i32) -> bool;

    /// A plane with a shape drawn around its middle.
    fn plane(is_drawn: impl Fn(i32, i32) -> bool) -> Eye {
        let mut eye = Eye::new(SIZE, SIZE);
        let light = |x, y| if is_drawn(x - MIDDLE, y - MIDDLE) { -1 } else { 0xFF80_2010u32 as i32 };
        let pixels: Vec<i32> = (0..SIZE).flat_map(|y| (0..SIZE).map(move |x| (x, y))).map(|(x, y)| light(x, y)).collect();
        eye.look(&pixels, &[eye.bounds()], 0);
        eye
    }

    fn is_near_middle((x, y): (i32, i32)) -> bool {
        (x - MIDDLE).abs() <= 8 && (y - MIDDLE).abs() <= 8
    }

    fn full(x: i32, y: i32) -> bool {
        (0..12).contains(&(x + 6)) && y.abs() <= 6 - x
    }

    fn open(x: i32, y: i32) -> bool {
        (0..14).contains(&(x + 7)) && (0..5).contains(&(7 - x - y.abs()))
    }

    #[test]
    fn a_point_beside_a_head_means_the_head() {
        let shapes: [(&str, Shape); 5] = [
            ("right", full),
            ("left", |x, y| full(-x, y)),
            ("down", |x, y| full(y, x)),
            ("up", |x, y| full(-y, x)),
            ("open", open),
        ];
        for (name, shape) in shapes {
            let eye = plane(shape);
            for (dx, dy) in [(-20, 0), (20, 4), (-14, 26), (12, -24), (0, 0)] {
                assert!(is_near_middle(meant(&eye, (MIDDLE + dx, MIDDLE + dy))), "{name} from {dx},{dy}");
            }
            let far = (MIDDLE - 70, MIDDLE);
            assert_eq!(meant(&eye, far), far, "{name}");
        }
    }

    #[test]
    fn other_shapes_are_left_alone() {
        let shapes: [(&str, Shape); 6] = [
            ("box", |x, y| x.abs() < 8 && y.abs() < 8),
            ("disc", |x, y| x * x + y * y < 80),
            ("half disc", |x, y| x >= -5 && (x + 5) * (x + 5) + y * y < 144),
            ("bar", |x, y| x.abs() < 3 && y.abs() < 10),
            ("corner", |x, y| x.abs() < 8 && y.abs() < 8 && (x < -4 || y < -4)),
            ("large", |x, y| x >= -30 && y.abs() <= 30 - x),
        ];
        for (name, shape) in shapes {
            let at = (MIDDLE - 38, MIDDLE);
            assert_eq!(meant(&plane(shape), at), at, "{name}");
            let at = (MIDDLE - 20, MIDDLE);
            assert_eq!(meant(&plane(shape), at), at, "{name}");
        }
    }

    #[test]
    fn a_point_on_something_else_or_behind_it_stays() {
        let eye = plane(|x, y| full(x, y) || (-20..-16).contains(&x));
        for dx in [-17, -22, -30] {
            let at = (MIDDLE + dx, MIDDLE);
            assert_eq!(meant(&eye, at), at, "{dx}");
        }
        assert!(is_near_middle(meant(&eye, (MIDDLE - 10, MIDDLE + 12))));
    }
}
