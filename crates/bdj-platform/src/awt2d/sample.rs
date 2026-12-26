//! Exact destination-to-source mapping and row resampling.

use super::raster::Raster;

/// Maps offsets into a destination extent onto source coordinates, sampling at
/// pixel centres.
pub(super) struct Axis {
    origin: i64,
    source: i64,
    dest: i64,
    flip: bool,
}

impl Axis {
    pub(super) fn new(src: (i32, i32), dst: (i32, i32), flip: bool) -> Axis {
        Axis {
            origin: src.0.into(),
            source: i64::from(src.1) - i64::from(src.0),
            dest: i64::from(dst.1) - i64::from(dst.0),
            flip,
        }
    }

    pub(super) fn unscaled(&self) -> bool {
        self.source == self.dest
    }

    /// The source coordinate under destination offset `i`.
    pub(super) fn texel(&self, i: i64) -> i64 {
        self.walk(i, 1).at
    }

    /// The part of `lo..hi` whose texels fall inside `0..limit`.
    pub(super) fn visible(&self, lo: i64, hi: i64, limit: i64) -> (i64, i64) {
        if self.flip {
            let start = first(lo, hi, |i| self.texel(i) < limit);
            (start, first(start, hi, |i| self.texel(i) < 0))
        } else {
            let start = first(lo, hi, |i| self.texel(i) >= 0);
            (start, first(start, hi, |i| self.texel(i) >= limit))
        }
    }

    /// Source positions in `1/scale` texels from offset `i` on, without drift.
    fn walk(&self, i: i64, scale: i64) -> Walk {
        let i = if self.flip { self.dest - 1 - i } else { i };
        let den = 2 * self.dest;
        let num = i128::from(2 * i + 1) * i128::from(self.source * scale);
        let (step, step_rem) = (2 * self.source * scale / den, 2 * self.source * scale % den);
        let sign = if self.flip { -1 } else { 1 };
        Walk {
            at: self.origin * scale + (num / i128::from(den)) as i64,
            rem: (num % i128::from(den)) as i64,
            step: sign * step,
            step_rem: sign * step_rem,
            den,
        }
    }
}

struct Walk {
    at: i64,
    rem: i64,
    step: i64,
    step_rem: i64,
    den: i64,
}

impl Walk {
    #[inline]
    fn next(&mut self) -> i64 {
        let at = self.at;
        self.at += self.step;
        self.rem += self.step_rem;
        if self.rem >= self.den {
            self.rem -= self.den;
            self.at += 1;
        } else if self.rem < 0 {
            self.rem += self.den;
            self.at -= 1;
        }
        at
    }
}

/// The first value in `lo..hi` satisfying a predicate that never turns false again.
fn first(mut lo: i64, mut hi: i64, pred: impl Fn(i64) -> bool) -> i64 {
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if pred(mid) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

pub(super) fn row(src: &Raster, y: i64) -> &[i32] {
    let stride = src.width as usize;
    let start = y as usize * stride;
    &src.pixels()[start..start + stride]
}

/// Fills `out` with the nearest texels, starting at destination offset `i`.
pub(super) fn nearest(out: &mut [i32], row: &[i32], xs: &Axis, i: i64) {
    let at = xs.texel(i);
    if xs.unscaled() && !xs.flip {
        let at = at as usize;
        out.copy_from_slice(&row[at..at + out.len()]);
    } else if xs.unscaled() {
        let end = at as usize + 1;
        for (o, &p) in out.iter_mut().zip(row[..end].iter().rev()) {
            *o = p;
        }
    } else {
        let mut walk = xs.walk(i, 1);
        out.iter_mut().for_each(|o| *o = row[walk.next() as usize]);
    }
}

/// Fills `out` by bilinear interpolation. Neighbours are clamped to the drawn
/// part of the source, so adjacent sprites on a sheet never leak in.
pub(super) fn bilinear(out: &mut [i32], src: &Raster, xs: &Axis, ys: &Axis, i: i64, j: i64) {
    let neighbours = |at: i64, axis: &Axis, limit: i32| {
        let lo = axis.origin.max(0);
        let hi = (axis.origin + axis.source).min(limit.into()) - 1;
        // Texel centres sit half a texel in.
        let at = at - 128;
        let near = at >> 8;
        (
            near.clamp(lo, hi) as usize,
            (near + 1).clamp(lo, hi) as usize,
            (at & 255) as u32,
        )
    };
    let (y0, y1, fy) = neighbours(ys.walk(j, 256).at, ys, src.height);
    let rows = [row(src, y0 as i64), row(src, y1 as i64)];
    let mut walk = xs.walk(i, 256);
    let mut held = (usize::MAX, usize::MAX);
    let (mut left, mut right) = (Column::default(), Column::default());
    for o in out {
        let (x0, x1, fx) = neighbours(walk.next(), xs, src.width);
        // Enlarging revisits the same columns, so keep their vertical blend.
        if (x0, x1) != held {
            left = if x0 == held.1 {
                right
            } else {
                Column::load(rows, x0, fy)
            };
            right = Column::load(rows, x1, fy);
            held = (x0, x1);
        }
        *o = if left.opaque && right.opaque {
            across(left.blend, right.blend, fx)
        } else {
            let (gx, gy) = (256 - fx, 256 - fy);
            let texels = [left.top, right.top, left.bottom, right.bottom];
            mix(texels, [gx * gy, fx * gy, gx * fy, fx * fy])
        };
    }
}

/// Two vertically adjacent texels and their blend.
#[derive(Clone, Copy, Default)]
struct Column {
    top: u32,
    bottom: u32,
    opaque: bool,
    /// Four 16-bit channels scaled by 256.
    blend: u64,
}

impl Column {
    #[inline]
    fn load(rows: [&[i32]; 2], x: usize, fy: u32) -> Column {
        let (top, bottom) = (rows[0][x] as u32, rows[1][x] as u32);
        Column {
            top,
            bottom,
            opaque: (top & bottom) >> 24 == 255,
            blend: spread(top) * u64::from(256 - fy) + spread(bottom) * u64::from(fy),
        }
    }
}

/// Moves each byte into its own 16-bit lane.
#[inline]
fn spread(p: u32) -> u64 {
    let p = u64::from(p);
    let p = (p | p << 16) & 0x0000_FFFF_0000_FFFF;
    (p | p << 8) & 0x00FF_00FF_00FF_00FF
}

/// Blends two columns horizontally; exact only when all four texels are opaque.
#[inline]
fn across(left: u64, right: u64, fx: u32) -> i32 {
    const LANES: u64 = 0x0000_FFFF_0000_FFFF;
    const HALF: u64 = 0x0000_8000_0000_8000;
    let (gx, fx) = (u64::from(256 - fx), u64::from(fx));
    let pair = |shift: u32| {
        let sum = (left >> shift & LANES) * gx + (right >> shift & LANES) * fx + HALF;
        let sum = sum >> 16 & LANES;
        (sum | sum >> 16) as u32
    };
    (pair(0) | pair(16) << 8) as i32
}

/// Averages four texels by weights summing to 65536, colour weighted by alpha.
#[inline]
fn mix(texels: [u32; 4], weights: [u32; 4]) -> i32 {
    let any = texels[0] | texels[1] | texels[2] | texels[3];
    if any >> 24 == 0 {
        return 0;
    }
    let mut total = 0;
    let mut sums = [0u64; 3];
    for (&t, &w) in texels.iter().zip(&weights) {
        let weight = u64::from(w) * u64::from(t >> 24);
        total += weight;
        for (sum, shift) in sums.iter_mut().zip([16, 8, 0]) {
            *sum += u64::from(t >> shift & 0xFF) * weight;
        }
    }
    let a = (total + 0x8000) >> 16;
    if a == 0 {
        return 0;
    }
    let [r, g, b] = sums.map(|sum| (sum + total / 2) / total);
    (a << 24 | r << 16 | g << 8 | b) as u32 as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_matches_direct_mapping() {
        for (src, dst) in [
            ((0, 10), (0, 15)),
            ((-3, 6), (2, 9)),
            ((0, 100), (0, 7)),
            ((5, 6), (0, 9)),
        ] {
            for flip in [false, true] {
                let axis = Axis::new(src, dst, flip);
                let mut walk = axis.walk(0, 1);
                let texels: Vec<i64> = (0..axis.dest).map(|_| walk.next()).collect();
                let direct: Vec<i64> = (0..axis.dest)
                    .map(|i| {
                        let i = if flip { axis.dest - 1 - i } else { i };
                        axis.origin + (2 * i + 1) * axis.source / (2 * axis.dest)
                    })
                    .collect();
                assert_eq!(texels, direct, "{src:?} {dst:?} {flip}");
            }
        }
    }

    #[test]
    fn opaque_shortcut_agrees_with_the_weighted_form() {
        let texels = [0xFF10_2030u32, 0xFFFF_0080, 0xFF00_FF01, 0xFF7F_7F7F];
        let rows = [&texels[..2], &texels[2..]].map(|r| [r[0] as i32, r[1] as i32]);
        for fy in 0..256 {
            for fx in 0..256 {
                let [left, right] = [0, 1].map(|x| Column::load([&rows[0], &rows[1]], x, fy));
                let (gx, gy) = (256 - fx, 256 - fy);
                let weighted = mix(texels, [gx * gy, fx * gy, gx * fy, fx * fy]);
                assert_eq!(across(left.blend, right.blend, fx), weighted, "{fx} {fy}");
            }
        }
    }
}
