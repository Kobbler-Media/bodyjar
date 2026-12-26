use std::sync::Arc;

use super::*;

const A: i32 = 0xFF00_000Au32 as i32;
const B: i32 = 0xFF00_000Bu32 as i32;
const C: i32 = 0xFF00_000Cu32 as i32;
const D: i32 = 0xFF00_000Du32 as i32;
const ALL: Rect = Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX);

fn raster(w: i32, pixels: &[i32]) -> Raster {
    Raster::from_pixels(w, pixels.len() as i32 / w, Arc::new(pixels.to_vec()))
}

fn quad() -> Raster {
    raster(2, &[A, B, C, D])
}

type Corners = [i32; 8];

fn op(c: Corners) -> ImageDraw {
    ImageDraw::from_corners(c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7])
}

#[test]
fn corners_normalise() {
    for (corners, flips) in [
        ([0, 0, 4, 4, 0, 0, 2, 2], (false, false)),
        ([4, 0, 0, 4, 0, 0, 2, 2], (true, false)),
        ([0, 0, 4, 4, 0, 2, 2, 0], (false, true)),
        ([4, 4, 0, 0, 2, 2, 0, 0], (false, false)),
    ] {
        let op = op(corners);
        assert_eq!(
            (op.dst, op.src),
            (Rect::new(0, 0, 4, 4), Rect::new(0, 0, 2, 2))
        );
        assert_eq!((op.flip_x, op.flip_y), flips, "{corners:?}");
    }
}

#[test]
fn placement_flips_and_scaling() {
    let cases: [(&str, Corners, [i32; 12], Rect); 9] = [
        (
            "plain",
            [1, 0, 3, 2, 0, 0, 2, 2],
            [0, A, B, 0, 0, C, D, 0, 0, 0, 0, 0],
            Rect::new(1, 0, 3, 2),
        ),
        (
            "flip x",
            [2, 0, 0, 2, 0, 0, 2, 2],
            [B, A, 0, 0, D, C, 0, 0, 0, 0, 0, 0],
            Rect::new(0, 0, 2, 2),
        ),
        (
            "flip y",
            [0, 2, 2, 0, 0, 0, 2, 2],
            [C, D, 0, 0, A, B, 0, 0, 0, 0, 0, 0],
            Rect::new(0, 0, 2, 2),
        ),
        (
            "clipped",
            [-1, -1, 1, 1, 0, 0, 2, 2],
            [D, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            Rect::new(0, 0, 1, 1),
        ),
        (
            "clipped flip",
            [1, 0, -1, 2, 0, 0, 2, 2],
            [A, 0, 0, 0, C, 0, 0, 0, 0, 0, 0, 0],
            Rect::new(0, 0, 1, 2),
        ),
        (
            "double width",
            [0, 0, 4, 2, 0, 0, 2, 2],
            [A, A, B, B, C, C, D, D, 0, 0, 0, 0],
            Rect::new(0, 0, 4, 2),
        ),
        (
            "double width flip",
            [4, 0, 0, 2, 0, 0, 2, 2],
            [B, B, A, A, D, D, C, C, 0, 0, 0, 0],
            Rect::new(0, 0, 4, 2),
        ),
        (
            "source beyond image",
            [0, 0, 4, 3, -1, 0, 3, 3],
            [0, A, B, 0, 0, C, D, 0, 0, 0, 0, 0],
            Rect::new(1, 0, 3, 2),
        ),
        (
            "scaled beyond image",
            [0, 0, 4, 1, 1, 0, 3, 1],
            [B, B, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            Rect::new(0, 0, 2, 1),
        ),
    ];
    for (name, corners, want, touched) in cases {
        let mut dst = Raster::new(4, 3);
        assert_eq!(
            draw_image(&mut dst, ALL, &quad(), &op(corners)),
            touched,
            "{name}"
        );
        assert_eq!(dst.pixels(), want, "{name}");
    }
}

#[test]
fn background_shows_only_under_the_drawn_area() {
    let half = 0x80FF_FFFFu32 as i32;
    let src = raster(2, &[0, half]);
    for corners in [[1, 0, 3, 1, 0, 0, 2, 1], [1, 0, 3, 1, 0, 0, 5, 1]] {
        let mut dst = Raster::new(4, 1);
        let draw = ImageDraw {
            background: Some(A),
            ..op(corners)
        };
        draw_image(&mut dst, ALL, &src, &draw);
        assert_eq!(dst.get(0, 0), 0);
        assert_eq!(
            dst.get(1, 0),
            if corners[6] == 2 {
                A
            } else {
                source_over(half, A)
            }
        );
        assert_eq!(dst.get(3, 0), 0);
    }
}

#[test]
fn composite_applies() {
    let mut dst = raster(2, &[A, 0]);
    let composite = Composite {
        rule: Rule::SrcIn,
        alpha: 0.5,
    };
    draw_image(
        &mut dst,
        ALL,
        &quad(),
        &ImageDraw {
            composite,
            ..op([0, 0, 2, 1, 0, 0, 2, 1])
        },
    );
    assert_eq!(dst.pixels(), [0x7F00_000A, 0]);
}

#[test]
fn bilinear_weights_colour_by_alpha() {
    let red = 0xFFFF_0000u32 as i32;
    let clear_green = 0x0000_FF00;
    let smooth = |src: &Raster, w: i32| {
        let mut dst = Raster::new(4, 1);
        let draw = ImageDraw {
            smooth: true,
            ..op([0, 0, 4, 1, 0, 0, w, 1])
        };
        draw_image(&mut dst, ALL, src, &draw);
        dst.pixels()
            .iter()
            .map(|p| format!("{p:08x}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        smooth(&raster(2, &[red, clear_green]), 2),
        ["ffff0000", "bfff0000", "40ff0000", "00000000"]
    );
    let (black, white) = (0xFF00_0000u32 as i32, -1);
    assert_eq!(
        smooth(&raster(2, &[black, white]), 2),
        ["ff000000", "ff404040", "ffbfbfbf", "ffffffff"]
    );
    // A neighbouring sprite outside the source rectangle must not leak in.
    assert_eq!(smooth(&raster(2, &[black, white]), 1), ["ff000000"; 4]);
}

#[test]
fn copy_area_handles_every_overlap() {
    let start: Vec<i32> = (1..=25).collect();
    let area = Rect::new(1, 1, 4, 4);
    for dy in -2..=2 {
        for dx in -2..=2 {
            let mut dst = raster(5, &start);
            let touched = copy_area(&mut dst, ALL, area, dx, dy);
            assert_eq!(touched, area.translate(dx, dy).intersect(dst.bounds()));
            for y in 0..5 {
                for x in 0..5 {
                    let written = touched.contains(Rect::xywh(x, y, 1, 1));
                    let (sx, sy) = if written { (x - dx, y - dy) } else { (x, y) };
                    assert_eq!(dst.get(x, y), 1 + sy * 5 + sx, "{dx},{dy} at {x},{y}");
                }
            }
        }
    }
    let mut dst = raster(5, &start);
    let clip = Rect::new(0, 0, 1, 1);
    assert_eq!(copy_area(&mut dst, clip, ALL, -3, 0), clip);
    assert_eq!(dst.pixels()[..2], [4, 2]);
}

#[test]
fn drawing_onto_itself_reads_the_old_pixels() {
    let mut dst = raster(4, &[A, B, C, D]);
    copy_within_self(&mut dst, ALL, &op([1, 0, 4, 1, 0, 0, 3, 1]));
    assert_eq!(dst.pixels(), [A, A, B, C]);
}

#[test]
fn extremes_do_not_panic() {
    const ENDS: [i32; 5] = [i32::MIN, -1, 0, 2, i32::MAX];
    let src = quad();
    let mut dst = Raster::new(3, 3);
    for a in ENDS {
        for b in ENDS {
            for (s, t) in [(a, b), (0, 2), (i32::MIN, i32::MAX)] {
                for smooth in [false, true] {
                    let draw = ImageDraw {
                        smooth,
                        ..op([a, a, b, b, s, s, t, t])
                    };
                    draw_image(&mut dst, ALL, &src, &draw);
                }
            }
            copy_area(&mut dst, ALL, Rect::xywh(a, a, b, b), b, a);
        }
    }
    draw_image(
        &mut dst,
        ALL,
        &Raster::new(0, 0),
        &op([0, 0, 3, 3, 0, 0, 3, 3]),
    );
}
