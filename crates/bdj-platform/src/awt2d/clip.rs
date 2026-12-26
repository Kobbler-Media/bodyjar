//! Clips that are not rectangles.

use super::geom::Rect;
use super::polygon::scan;
use super::raster::Raster;

/// Rows with the same spans.
#[derive(Clone, Debug, PartialEq)]
struct Band {
    y0: i32,
    y1: i32,
    /// Disjoint, left to right, never empty.
    spans: Vec<(i32, i32)>,
}

/// The pixels a clip leaves drawable, as bands from top to bottom.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipShape {
    bands: Vec<Band>,
    /// The polygon this came from, until something cuts it.
    points: Vec<(i32, i32)>,
}

impl ClipShape {
    /// The pixels `fill_polygon` would paint inside `limit`.
    pub fn polygon(points: Vec<(i32, i32)>, limit: Rect) -> ClipShape {
        let mut shape = ClipShape::default();
        let mut row = (limit.y0, Vec::new());
        scan(&points, limit, |y, x0, x1| {
            let clamp = |x: i64| x.clamp(limit.x0.into(), limit.x1.into()) as i32;
            if y != row.0 {
                shape.push(row.0, row.0 + 1, std::mem::take(&mut row.1));
                row.0 = y;
            }
            row.1.push((clamp(x0), clamp(x1)));
        });
        shape.push(row.0, row.0 + 1, row.1);
        shape.points = points;
        shape
    }

    pub fn rect(r: Rect) -> ClipShape {
        let mut shape = ClipShape::default();
        shape.push(r.y0, r.y1, vec![(r.x0, r.x1)]);
        shape
    }

    /// Appends a band below the others, joining spans that meet and equal bands.
    fn push(&mut self, y0: i32, y1: i32, spans: Vec<(i32, i32)>) {
        let mut joined: Vec<(i32, i32)> = Vec::with_capacity(spans.len());
        for (x0, x1) in spans.into_iter().filter(|s| s.0 < s.1) {
            match joined.last_mut() {
                Some(last) if last.1 >= x0 => last.1 = last.1.max(x1),
                _ => joined.push((x0, x1)),
            }
        }
        if joined.is_empty() || y0 >= y1 {
            return;
        }
        match self.bands.last_mut() {
            Some(b) if b.y1 == y0 && b.spans == joined => b.y1 = y1,
            _ => self.bands.push(Band { y0, y1, spans: joined }),
        }
    }

    pub fn intersect(&self, other: &ClipShape) -> ClipShape {
        let mut out = ClipShape::default();
        let (mut i, mut j) = (0, 0);
        while let (Some(a), Some(b)) = (self.bands.get(i), other.bands.get(j)) {
            let spans = a.spans.iter().flat_map(|s| {
                b.spans.iter().map(move |t| (s.0.max(t.0), s.1.min(t.1)))
            });
            out.push(a.y0.max(b.y0), a.y1.min(b.y1), spans.collect());
            if a.y1 <= b.y1 { i += 1 } else { j += 1 }
        }
        out
    }

    pub fn translate(mut self, dx: i32, dy: i32) -> ClipShape {
        for b in &mut self.bands {
            (b.y0, b.y1) = (b.y0 + dy, b.y1 + dy);
            b.spans.iter_mut().for_each(|s| *s = (s.0 + dx, s.1 + dx));
        }
        for p in &mut self.points {
            *p = (p.0.saturating_add(dx), p.1.saturating_add(dy));
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.bands.is_empty()
    }

    /// A polygon that covers the shape's pixels under the even-odd rule.
    pub fn outline(&self) -> Vec<(i32, i32)> {
        if !self.points.is_empty() {
            return self.points.clone();
        }
        let mut out = Vec::new();
        let Some(home) = self.bands.first().map(|b| (b.spans[0].0, b.y0)) else { return out };
        // Every rectangle is reached from one corner and left along the same line, so the
        // connecting edges cancel out.
        for b in &self.bands {
            for &(x0, x1) in &b.spans {
                out.extend([home, (x0, b.y0), (x1, b.y0), (x1, b.y1), (x0, b.y1), (x0, b.y0)]);
            }
        }
        out.push(home);
        out
    }

    /// Runs a drawing operation limited to `area` and puts back what it changed outside the
    /// shape, so every operation behaves as it does under a rectangle.
    pub fn confine(
        &self,
        dst: &mut Raster,
        area: Rect,
        draw: impl FnOnce(&mut Raster, Rect) -> Rect,
    ) -> Rect {
        let area = area.intersect(self.bounds()).intersect(dst.bounds());
        if area.is_empty() {
            return area;
        }
        let (stride, width) = (dst.width as usize, area.width() as usize);
        let at = |x: i32, y: i32| y as usize * stride + x as usize;
        let mut before = Vec::with_capacity(width * area.height() as usize);
        for y in area.y0..area.y1 {
            before.extend_from_slice(&dst.pixels()[at(area.x0, y)..][..width]);
        }
        let touched = draw(dst, area);
        if touched.is_empty() {
            return touched;
        }
        let pixels = dst.pixels_mut();
        let mut bands = self.bands.iter().peekable();
        for y in touched.y0..touched.y1 {
            while bands.next_if(|b| b.y1 <= y).is_some() {}
            let spans = bands.peek().filter(|b| b.y0 <= y).map_or(&[][..], |b| &b.spans);
            let row = &before[(y - area.y0) as usize * width..][..width];
            let mut x = area.x0;
            for (from, to) in spans.iter().copied().chain([(area.x1, area.x1)]) {
                let end = from.clamp(x, area.x1);
                pixels[at(x, y)..at(end, y)]
                    .copy_from_slice(&row[(x - area.x0) as usize..(end - area.x0) as usize]);
                x = to.clamp(end, area.x1);
            }
        }
        touched
    }

    fn bounds(&self) -> Rect {
        self.bands.iter().fold(Rect::default(), |all, b| {
            let (x0, x1) = (b.spans[0].0, b.spans[b.spans.len() - 1].1);
            all.union(Rect::new(x0, b.y0, x1, b.y1))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::blit::copy_area;
    use super::super::shapes::clear_rect;
    use super::*;

    const ALL: Rect = Rect::new(0, 0, 5, 4);
    const TRIANGLE: [(i32, i32); 3] = [(0, 0), (5, 0), (0, 5)];

    fn picture(shape: &ClipShape) -> Vec<String> {
        let mut r = Raster::new(5, 4);
        let touched = shape.confine(&mut r, ALL, |r, clip| clear_rect(r, clip, ALL, 1));
        assert!(ALL.contains(touched));
        let row = |p: &[i32]| p.iter().map(|p| if *p == 0 { '.' } else { '#' }).collect();
        r.pixels().chunks(5).map(row).collect()
    }

    #[test]
    fn drawing_stays_inside_and_the_outline_describes_it() {
        let triangle = || ClipShape::polygon(TRIANGLE.to_vec(), ALL);
        let ring = vec![
            (0, 0), (5, 0), (5, 4), (0, 4), (0, 0), (1, 1), (4, 1), (4, 3), (1, 3), (1, 1),
        ];
        let ring = || ClipShape::polygon(ring.clone(), ALL);
        let rect = |x0, y0, x1, y1| ClipShape::rect(Rect::new(x0, y0, x1, y1));
        for (name, shape, want) in [
            ("triangle", triangle(), ["####.", "###..", "##...", "#...."]),
            ("cut", triangle().intersect(&rect(1, 1, 9, 9)), [".....", ".##..", ".#...", "....."]),
            ("ring", ring(), ["#####", "#...#", "#...#", "#####"]),
            ("both", ring().intersect(&triangle()), ["####.", "#....", "#....", "#...."]),
            ("apart", rect(0, 0, 2, 2).intersect(&rect(3, 0, 5, 2)), ["....."; 4]),
            ("no points", ClipShape::polygon(Vec::new(), ALL), ["....."; 4]),
            (
                "beyond the limit",
                ClipShape::polygon(vec![(-9, -9), (99, -9), (99, 2), (-9, 2)], ALL),
                ["#####", "#####", ".....", "....."],
            ),
        ] {
            assert_eq!(picture(&shape), want, "{name}");
            assert_eq!(shape.is_empty(), !want.concat().contains('#'), "{name}");
            let again = ClipShape::polygon(shape.outline(), ALL);
            assert_eq!(picture(&again), want, "{name} from its outline");
        }
        assert_eq!(triangle().outline(), TRIANGLE);
    }

    #[test]
    fn a_copy_reads_pixels_from_before_it() {
        let mut r = Raster::new(5, 4);
        for (i, p) in r.pixels_mut().iter_mut().enumerate() {
            *p = i as i32;
        }
        let shape = ClipShape::polygon(TRIANGLE.to_vec(), ALL);
        shape.confine(&mut r, ALL, |r, clip| copy_area(r, clip, ALL, 0, 1));
        assert_eq!(r.pixels()[5..], [0, 1, 2, 8, 9, 5, 6, 12, 13, 14, 10, 16, 17, 18, 19]);
    }
}
