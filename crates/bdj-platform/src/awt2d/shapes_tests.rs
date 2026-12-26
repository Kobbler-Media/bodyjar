use super::super::testart::{draw, INK};
use super::*;

type Point = (i32, i32);

const OVER: fn() -> Composite = Composite::default;

#[test]
fn rects() {
    let clip = Rect::new(1, 0, 4, 2);
    assert_eq!(
        draw(5, 3, |r, _| fill_rect(
            r,
            clip,
            Rect::new(-9, 1, 9, 9),
            INK,
            OVER()
        )),
        [".....", ".###.", "....."]
    );
    let mut r = Raster::new(3, 1);
    r.pixels_mut().fill(-1);
    let all = r.bounds();
    assert_eq!(
        clear_rect(&mut r, all, Rect::new(1, 0, 9, 9), 0x0012_3456),
        Rect::new(1, 0, 3, 1)
    );
    assert_eq!(r.pixels(), [-1, 0x0012_3456, 0x0012_3456]);
}

#[test]
fn rect_outlines() {
    let cases: [(i32, i32, [&str; 4]); 5] = [
        (3, 2, ["####.", "#..#.", "####.", "....."]),
        (0, 2, ["#....", "#....", "#....", "....."]),
        (3, 0, ["####.", ".....", ".....", "....."]),
        (0, 0, ["#....", ".....", ".....", "....."]),
        (-1, 2, ["....."; 4]),
    ];
    for (w, h, want) in cases {
        assert_eq!(
            draw(5, 4, |r, c| draw_rect(r, c, 0, 0, w, h, INK, OVER())),
            want,
            "{w} {h}"
        );
    }
}

#[test]
fn lines() {
    let cases: [(Point, Point, [&str; 4]); 7] = [
        ((0, 0), (3, 3), ["#....", ".#...", "..#..", "...#."]),
        ((4, 0), (0, 0), ["#####", ".....", ".....", "....."]),
        ((2, 3), (2, 1), [".....", "..#..", "..#..", "..#.."]),
        ((0, 0), (4, 1), ["###..", "...##", ".....", "....."]),
        ((4, 1), (0, 0), ["##...", "..###", ".....", "....."]),
        ((1, 0), (2, 3), [".#...", ".#...", "..#..", "..#.."]),
        ((2, 2), (2, 2), [".....", ".....", "..#..", "....."]),
    ];
    for (a, b, want) in cases {
        let got = draw(5, 4, |r, c| {
            draw_line(r, c, a.0, a.1, b.0, b.1, INK, OVER())
        });
        assert_eq!(got, want, "{a:?} {b:?}");
    }
}

#[test]
fn clipping_a_line_keeps_its_pixels() {
    let clip = Rect::new(7, 3, 20, 9);
    for (a, b) in [
        ((-31, -9), (57, 23)),
        ((57, 23), (-31, -9)),
        ((3, -40), (19, 60)),
    ] {
        let whole = draw(30, 30, |r, c| {
            draw_line(r, c, a.0, a.1, b.0, b.1, INK, OVER())
        });
        let part = draw(30, 30, |r, _| {
            draw_line(r, clip, a.0, a.1, b.0, b.1, INK, OVER())
        });
        for (y, (whole, part)) in whole.iter().zip(&part).enumerate() {
            for (x, (w, p)) in whole.chars().zip(part.chars()).enumerate() {
                let inside = clip.contains(Rect::xywh(x as i32, y as i32, 1, 1));
                assert_eq!(p, if inside { w } else { '.' }, "{x},{y}");
            }
        }
    }
}

#[test]
fn polylines_blend_joints_and_crossings_once() {
    let bow = [(0, 0), (3, 3), (3, 0), (0, 3)];
    assert_eq!(
        draw(4, 4, |r, c| draw_polyline(r, c, &bow, INK, OVER())),
        ["#..#", ".###", ".###", "#..#"]
    );
    assert_eq!(
        draw(4, 4, |r, c| draw_polygon(r, c, &bow, INK, OVER())),
        ["#..#", "####", "####", "#..#"]
    );
    for points in [&[(1, 1)][..], &[(1, 1), (1, 1)]] {
        assert_eq!(
            draw(3, 2, |r, c| draw_polyline(r, c, points, INK, OVER())),
            ["...", ".#."]
        );
        assert_eq!(
            draw(3, 2, |r, c| draw_polygon(r, c, points, INK, OVER())),
            ["...", ".#."]
        );
    }
    assert_eq!(
        draw(3, 2, |r, c| draw_polygon(r, c, &[], INK, OVER())),
        ["...", "..."]
    );
}

#[test]
fn extremes_do_not_panic_or_stall() {
    const ENDS: [i32; 5] = [i32::MIN, -1, 0, 3, i32::MAX];
    let mut r = Raster::new(8, 8);
    let clip = Rect::new(i32::MIN, i32::MIN, i32::MAX, i32::MAX);
    for a in ENDS {
        for b in ENDS {
            draw_line(&mut r, clip, a, b, b, a, INK, OVER());
            draw_line(&mut r, clip, a, a, b, b, INK, OVER());
            draw_rect(&mut r, clip, a, b, b, a, INK, OVER());
            fill_rect(&mut r, clip, Rect::xywh(a, b, b, a), INK, OVER());
            draw_polygon(&mut r, clip, &[(a, b), (b, a), (a, a)], INK, OVER());
        }
    }
}

#[test]
fn nothing_to_draw_leaves_shared_pixels_shared() {
    let mut r = Raster::new(4, 4);
    let shared = r.share();
    let dst = Composite {
        rule: Rule::Dst,
        alpha: 1.0,
    };
    let all = r.bounds();
    fill_rect(&mut r, Rect::default(), all, INK, OVER());
    assert_eq!(fill_rect(&mut r, all, all, INK, dst), Rect::default());
    assert!(std::sync::Arc::ptr_eq(&shared, &r.share()));
}
