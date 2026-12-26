//! Straight-alpha compositing.

/// Source-over of two non-premultiplied ARGB pixels. The destination alpha counts, so translucent
/// ink over a transparent plane stays translucent.
pub fn source_over(src: i32, dst: i32) -> i32 {
    let s = src as u32;
    let d = dst as u32;
    let sa = (s >> 24) & 0xFF;
    let da = (d >> 24) & 0xFF;

    // With both alphas zero the general formula drops RGB, so this returns 0 and not dst.
    if sa == 0 {
        return if da == 0 { 0 } else { dst };
    }
    if sa == 255 || da == 0 {
        return src;
    }

    // Every intermediate is at most 255 * 255 * 255, so u32 is exact.
    let inv = 255 - sa;
    let out_a_num = sa * 255 + da * inv;
    let channel = |sc: u32, dc: u32| quotient(sc * sa * 255 + dc * da * inv, out_a_num);
    let r = channel((s >> 16) & 0xFF, (d >> 16) & 0xFF);
    let g = channel((s >> 8) & 0xFF, (d >> 8) & 0xFF);
    let b = channel(s & 0xFF, d & 0xFF);
    let out_a = out_a_num / 255;
    ((out_a << 24) | (r << 16) | (g << 8) | b) as i32
}

/// `total / weight`, where `weight` is at most `255 * 255` and the quotient at most 255, so f32 is
/// exact. Not every 32-bit ARM has integer division.
#[inline]
pub fn quotient(total: u32, weight: u32) -> u32 {
    (total as f32 / weight as f32) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotients_are_exact_on_both_sides_of_every_step() {
        for weight in 1..=255 * 255 {
            for step in 1..=255 {
                assert_eq!(quotient(step * weight, weight), step);
                assert_eq!(quotient(step * weight - 1, weight), step - 1, "{step} * {weight} - 1");
            }
        }
    }

    /// The unoptimized formula, which `source_over` must match.
    fn reference_source_over(src: i32, dst: i32) -> i32 {
        let s = src as u32;
        let d = dst as u32;
        let sa = u64::from((s >> 24) & 0xFF);
        let da = u64::from((d >> 24) & 0xFF);
        let inv = 255 - sa;
        let out_a_num = sa * 255 + da * inv;
        if out_a_num == 0 {
            return 0;
        }
        let channel = |sc: u32, dc: u32| {
            ((u64::from(sc) * sa * 255 + u64::from(dc) * da * inv) / out_a_num) as u32
        };
        let r = channel((s >> 16) & 0xFF, (d >> 16) & 0xFF);
        let g = channel((s >> 8) & 0xFF, (d >> 8) & 0xFF);
        let b = channel(s & 0xFF, d & 0xFF);
        let out_a = (out_a_num / 255) as u32;
        ((out_a << 24) | (r << 16) | (g << 8) | b) as i32
    }

    #[test]
    fn source_over_matches_u64_reference_for_every_alpha_pair() {
        let colors = [
            (0x0012_3456, 0x0089_abcd),
            (0x00ff_ffff, 0),
            (0, 0x00ff_ffff),
        ];
        for sa in 0..=255u32 {
            for da in 0..=255u32 {
                for (src_rgb, dst_rgb) in colors {
                    let src = ((sa << 24) | src_rgb) as i32;
                    let dst = ((da << 24) | dst_rgb) as i32;
                    assert_eq!(
                        source_over(src, dst),
                        reference_source_over(src, dst),
                        "src alpha={sa}, dst alpha={da}, src={src:#x}, dst={dst:#x}"
                    );
                }
            }
        }
    }

    #[test]
    fn source_over_preserves_translucent_source_over_transparent_dst() {
        let src = 0x80FF_FFFFu32 as i32;
        assert_eq!(source_over(src, 0), src);
        assert_eq!(source_over(0x40FF_0000u32 as i32, src), 0x9FFF_9898u32 as i32);
        assert_eq!(source_over(src, 0xFF00_0000u32 as i32), 0xFF80_8080u32 as i32);
    }
}