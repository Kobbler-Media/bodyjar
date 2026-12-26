use super::raster::Raster;

/// The source index of each output index when pixels are repeated or left out.
fn origins(from: i32, to: i32) -> Vec<usize> {
    let (from, to) = (i64::from(from), i64::from(to));
    (0..to).map(|i| ((2 * i * from + from) / (2 * to)) as usize).collect()
}

/// A copy that repeats or leaves out pixels.
pub fn replicate(src: &Raster, width: i32, height: i32) -> Raster {
    let mut out = Raster::new(width, height);
    if out.pixels().is_empty() || src.pixels().is_empty() {
        return out;
    }
    let columns = origins(src.width, out.width);
    let (from, to) = (src.width as usize, out.width as usize);
    let rows = origins(src.height, out.height);
    for (line, row) in out.pixels_mut().chunks_exact_mut(to).zip(rows) {
        let row = &src.pixels()[row * from..][..from];
        for (v, column) in line.iter_mut().zip(&columns) {
            *v = row[*column];
        }
    }
    out
}

/// The source pixels an output pixel covers, with how much of each in units of `1 / to`.
fn spans(from: i32, to: i32) -> Vec<Vec<(usize, f32)>> {
    let (from, to) = (i64::from(from), i64::from(to));
    let cover = |i: i64| {
        let (start, end) = (i * from, (i + 1) * from);
        (start / to..(end + to - 1) / to)
            .map(|p| (p as usize, (end.min((p + 1) * to) - start.max(p * to)) as f32))
            .collect()
    };
    (0..to).map(cover).collect()
}

/// A copy whose pixels are the average of what they cover, weighted by alpha.
pub fn average(src: &Raster, width: i32, height: i32) -> Raster {
    let mut out = Raster::new(width, height);
    if out.pixels().is_empty() || src.pixels().is_empty() {
        return out;
    }
    let (from, to) = (src.width as usize, out.width as usize);
    let (columns, rows) = (spans(src.width, out.width), spans(src.height, out.height));
    let whole = src.width as f32 * src.height as f32;
    let mut sums = vec![[0f32; 4]; to];
    for (line, covered) in out.pixels_mut().chunks_exact_mut(to).zip(rows) {
        sums.fill([0.0; 4]);
        for (y, high) in covered {
            let row = &src.pixels()[y * from..][..from];
            for (sum, covered) in sums.iter_mut().zip(&columns) {
                for (x, wide) in covered {
                    let v = row[*x];
                    let alpha = (v >> 24 & 0xFF) as f32;
                    let area = wide * high;
                    let part = area * alpha / 255.0;
                    sum[0] += area * alpha;
                    for (i, shift) in [16, 8, 0].into_iter().enumerate() {
                        sum[i + 1] += part * (v >> shift & 0xFF) as f32;
                    }
                }
            }
        }
        for (v, [alpha, red, green, blue]) in line.iter_mut().zip(&sums) {
            let weight = alpha / 255.0;
            let channel = |sum: &f32| if weight > 0.0 { (sum / weight).round().min(255.0) as i32 } else { 0 };
            let alpha = (alpha / whole).round().min(255.0) as i32;
            *v = if alpha == 0 { 0 } else { alpha << 24 | channel(red) << 16 | channel(green) << 8 | channel(blue) };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[test]
    fn pixels_are_repeated_left_out_or_averaged() {
        let (white, black, clear) = (0xFFFF_FFFF_u32, 0xFF00_0000_u32, 0x0012_3456_u32);
        type Scale = fn(&Raster, i32, i32) -> Raster;
        type Case<'a> = (Scale, &'a [u32], (i32, i32), &'a [u32]);
        let cases: [Case<'_>; 6] = [
            (replicate, &[1, 2], (4, 1), &[1, 1, 2, 2]),
            (replicate, &[1, 2, 3, 4], (2, 1), &[2, 4]),
            (replicate, &[1, 2], (1, 2), &[2, 2]),
            (average, &[white, black], (1, 1), &[0xFF80_8080]),
            (average, &[white, clear], (1, 1), &[0x80FF_FFFF]),
            (average, &[white, black], (3, 1), &[white, 0xFF80_8080, black]),
        ];
        for (i, (scale, src, (w, h), want)) in cases.into_iter().enumerate() {
            let pixels = src.iter().map(|v| *v as i32).collect();
            let out = scale(&Raster::from_pixels(src.len() as i32, 1, Arc::new(pixels)), w, h);
            let got: Vec<u32> = out.pixels().iter().map(|v| *v as u32).collect();
            assert_eq!(got, want, "case {i}");
        }
    }
}
