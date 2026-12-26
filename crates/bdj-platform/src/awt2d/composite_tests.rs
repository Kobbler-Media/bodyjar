use super::*;

const COLOURS: [(u32, u32); 4] = [
    (0x12_3456, 0x89_ABCD),
    (0xFF_FFFF, 0),
    (0, 0xFF_FFFF),
    (0xFE_01_80, 0x7F_FF_02),
];

fn px(a: u32, rgb: u32) -> i32 {
    (a << 24 | rgb) as i32
}

fn unit(rule: Rule) -> Composite {
    Composite { rule, alpha: 1.0 }
}

#[test]
fn awt_constants() {
    use Rule::*;
    let rules = [
        Clear, Src, SrcOver, DstOver, SrcIn, DstIn, SrcOut, DstOut, Dst, SrcAtop, DstAtop, Xor,
    ];
    for (i, rule) in rules.into_iter().enumerate() {
        assert_eq!(Rule::from_awt(i as i32 + 1), Some(rule));
    }
    for bad in [0, 13, -1, i32::MIN] {
        assert_eq!(Rule::from_awt(bad), None);
    }
}

#[test]
fn div255_is_exact() {
    for x in 0..=255 * 255u32 {
        assert_eq!(div255_pair(x << 16 | x), (x / 255) * 0x1_0001);
    }
}

#[test]
fn src_over_equals_source_over_for_every_alpha_pair() {
    for (sc, dc) in COLOURS {
        for sa in 0..=255 {
            let s = px(sa, sc);
            // Uniform destinations reach each chunk form; the ramp mixes them.
            for da in 0..=255 {
                let mut filled = [px(da, dc); LANES + 3];
                let mut blended = filled;
                let want = source_over(s, px(da, dc));
                fill_span(&mut filled, s, Composite::default());
                blend_span(&mut blended, &[s; LANES + 3], Composite::default());
                assert_eq!(filled, [want; LANES + 3], "fill {s:x} on {da:x}");
                assert_eq!(blended, [want; LANES + 3], "blend {s:x} on {da:x}");
            }
            let ramp: Vec<i32> = (0..256).map(|da| px(da, dc)).collect();
            let srcs: Vec<i32> = (0..256).map(|i| px((sa + i) % 256, sc)).collect();
            let want: Vec<i32> = srcs
                .iter()
                .zip(&ramp)
                .map(|(&s, &d)| source_over(s, d))
                .collect();
            let mut got = ramp;
            blend_span(&mut got, &srcs, Composite::default());
            assert_eq!(got, want);
        }
    }
}

#[test]
fn every_rule_by_hand() {
    use Rule::*;
    let (red, blue) = (px(255, 0xFF_0000), px(255, 0xFF));
    let (half_red, half_blue) = (px(128, 0xFF_0000), px(128, 0xFF));
    // Per rule: opaque red on opaque blue, red on clear, clear on blue, half on half.
    for (rule, want) in [
        (Clear, [0, 0, 0, 0]),
        (Src, [red, red, 0, half_red]),
        (SrcOver, [red, red, blue, px(191, 0xAA_0055 - 0x01)]),
        (DstOver, [blue, red, blue, px(191, 0x54_00AA)]),
        (SrcIn, [red, 0, 0, px(64, 0xFF_0000)]),
        (DstIn, [blue, 0, 0, px(64, 0xFF)]),
        (SrcOut, [0, red, 0, px(63, 0xFF_0000)]),
        (DstOut, [0, 0, blue, px(63, 0xFF)]),
        (SrcAtop, [red, 0, blue, px(128, 0x80_007F)]),
        (DstAtop, [blue, red, 0, px(128, 0x7F_0080)]),
        (Xor, [0, red, blue, px(127, 0x7F_007F)]),
        (Dst, [blue, 0, blue, half_blue]),
    ] {
        let mut dst = [blue, 0, blue, half_blue];
        blend_span(&mut dst, &[red, red, 0, half_red], unit(rule));
        assert_eq!(
            dst.map(|p| format!("{p:08x}")),
            want.map(|p| format!("{p:08x}")),
            "{rule:?}"
        );
        for (s, d) in [(red, blue), (half_red, half_blue), (0, blue), (half_red, 0)] {
            let (mut a, mut b) = ([d], [d]);
            blend_span(&mut a, &[s], unit(rule));
            fill_span(&mut b, s, unit(rule));
            assert_eq!(a, b, "{rule:?} fill and blend agree");
        }
    }
}

#[test]
fn extra_alpha_truncates_into_the_source() {
    for alpha in [0.0f32, 0.25, 0.3, 0.5, 0.999, 1.0] {
        for a in 0..=255 {
            let s = px(a, 0x40_8020);
            let scaled = px((a as f32 * alpha) as i32 as u32, 0x40_8020);
            for d in [px(255, 0x10_2030), px(90, 0x10_2030), 0] {
                let (mut blended, mut filled) = ([d; 20], [d; 20]);
                let comp = Composite {
                    alpha,
                    ..Composite::default()
                };
                blend_span(&mut blended, &[s; 20], comp);
                fill_span(&mut filled, s, comp);
                assert_eq!(blended, [source_over(scaled, d); 20], "{alpha} {a}");
                assert_eq!(filled, blended);
            }
            let mut copied = [1; 2];
            blend_span(
                &mut copied,
                &[s; 2],
                Composite {
                    rule: Rule::Src,
                    alpha,
                },
            );
            assert_eq!(copied, [scaled; 2]);
        }
    }
    for (alpha, want) in [(f32::NAN, 0), (-1.0, 0), (9.0, 255)] {
        let mut d = [0];
        fill_span(
            &mut d,
            px(255, 0),
            Composite {
                rule: Rule::Src,
                alpha,
            },
        );
        assert_eq!(alpha_of(d[0]), want);
    }
}

#[test]
fn a_faded_span_equals_fading_each_pixel() {
    // Runs of one alpha, runs that break inside a chunk, and no runs at all.
    let runs = [1, 5, LANES, LANES + 1, 3 * LANES];
    for (run, alpha) in runs.into_iter().flat_map(|r| [0.0, 0.003, 0.5, 0.997].map(|a| (r, a))) {
        let src: Vec<i32> = (0..2 * BLOCK + 7)
            .map(|i| px([255, 0, 128, 1][i / run % 4], (i * 0x01_0305) as u32 & 0xFF_FFFF))
            .collect();
        for da in [0, 90, 255] {
            let mut got = vec![px(da, 0x40_80C0); src.len()];
            blend_span(&mut got, &src, Composite { rule: Rule::SrcOver, alpha });
            for (i, (&got, &s)) in got.iter().zip(&src).enumerate() {
                let faded = with_alpha(s, scaled(alpha_of(s), alpha));
                let want = source_over(faded, px(da, 0x40_80C0));
                assert_eq!(got, want, "pixel {i}, runs of {run}, alpha {alpha} on {da}");
            }
        }
    }
}

#[test]
fn coverage() {
    let mask: Vec<u8> = (0..40).map(|i| [0, 255, 127, 1][i % 4]).collect();
    for ground in [px(255, 0x20_4060), px(77, 0x20_4060), px(0, 0x20_4060)] {
        for color in [px(255, 0xFF_FFFF), px(100, 0x12_3456)] {
            let mut d = [ground; 40];
            cover_span(&mut d, color, &mask, Composite::default());
            for (i, &c) in mask.iter().enumerate() {
                let a = alpha_of(color) * u32::from(c) / 255;
                let want = if a == 0 {
                    ground
                } else {
                    source_over(with_alpha(color, a), ground)
                };
                assert_eq!(d[i], want, "{i}");
            }
        }
    }
    let mut d = [px(255, 0xFF); 3];
    cover_span(&mut d, px(255, 0xFF_0000), &[0, 255, 51], unit(Rule::Src));
    assert_eq!(d, [px(255, 0xFF), px(255, 0xFF_0000), px(255, 0x33_00CC)]);
}

#[test]
fn spans_of_different_length_use_the_shorter() {
    let mut d = [0; 3];
    blend_span(&mut d, &[5 | 255 << 24; 2], unit(Rule::Src));
    cover_span(&mut d, -1, &[], Composite::default());
    assert_eq!(d, [px(255, 5), px(255, 5), 0]);
}
