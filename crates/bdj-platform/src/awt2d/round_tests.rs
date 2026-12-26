use super::super::testart::{draw, INK};
use super::*;

const OVER: fn() -> Composite = Composite::default;

#[test]
fn ovals() {
    assert_eq!(
        draw(8, 8, |r, c| fill_oval(r, c, 0, 0, 8, 8, INK, OVER())),
        [
            "..####..", ".######.", "########", "########", "########", "########", ".######.",
            "..####.."
        ]
    );
    assert_eq!(
        draw(8, 8, |r, c| draw_oval(r, c, 0, 0, 7, 7, INK, OVER())),
        [
            "..####..", ".#....#.", "#......#", "#......#", "#......#", "#......#", ".#....#.",
            "..####.."
        ]
    );
    assert_eq!(
        draw(5, 3, |r, c| draw_oval(r, c, 0, 0, 4, 2, INK, OVER())),
        [".###.", "#...#", ".###."]
    );
}

#[test]
fn round_rects() {
    assert_eq!(
        draw(8, 6, |r, c| fill_round_rect(
            r,
            c,
            0,
            0,
            8,
            6,
            4,
            4,
            INK,
            OVER()
        )),
        [".######.", "########", "########", "########", "########", ".######."]
    );
    assert_eq!(
        draw(8, 6, |r, c| draw_round_rect(
            r,
            c,
            0,
            0,
            7,
            5,
            3,
            3,
            INK,
            OVER()
        )),
        [".######.", "#......#", "#......#", "#......#", "#......#", ".######."]
    );
    assert_eq!(
        draw(4, 3, |r, c| draw_round_rect(
            r,
            c,
            0,
            0,
            3,
            2,
            0,
            9,
            INK,
            OVER()
        )),
        ["####", "#..#", "####"]
    );
}

#[test]
fn arcs() {
    let cases: [(i32, i32, [&str; 4]); 7] = [
        (0, 90, ["..#.", "..##", "....", "...."]),
        (90, 90, [".#..", "##..", "....", "...."]),
        (0, -90, ["....", "....", "..##", "..#."]),
        (180, 180, ["....", "....", "####", ".##."]),
        (0, 270, [".##.", "####", "##..", ".#.."]),
        (450, 90, [".#..", "##..", "....", "...."]),
        (17, 400, [".##.", "####", "####", ".##."]),
    ];
    for (start, extent, want) in cases {
        let got = draw(4, 4, |r, c| {
            fill_arc(r, c, 0, 0, 4, 4, start, extent, INK, OVER())
        });
        assert_eq!(got, want, "{start} {extent}");
    }
    assert_eq!(
        draw(8, 8, |r, c| draw_arc(r, c, 0, 0, 7, 7, 0, 90, INK, OVER())),
        [
            "....##..", "......#.", ".......#", ".......#", "........", "........", "........",
            "........"
        ]
    );
}

#[test]
fn slices_tile_the_oval() {
    let (w, h) = (31, 18);
    let ink = 0xFFFF_FFFFu32 as i32;
    let mut whole = Raster::new(w, h);
    let mut slices = Raster::new(w, h);
    let clip = whole.bounds();
    fill_oval(&mut whole, clip, 0, 0, w, h, ink, OVER());
    for start in (0..360).step_by(40) {
        fill_arc(&mut slices, clip, 0, 0, w, h, start, 40, ink, OVER());
    }
    assert_eq!(whole.pixels(), slices.pixels());
}

#[test]
fn extremes_and_empties() {
    let blank = ["....", "....", "...."];
    let full = ["####"; 3];
    for (w, h) in [(0, 0), (-1, 5), (5, i32::MIN)] {
        assert_eq!(
            draw(4, 3, |r, c| fill_oval(r, c, 0, 0, w, h, INK, OVER())),
            blank
        );
        assert_eq!(
            draw(4, 3, |r, c| fill_arc(r, c, 0, 0, w, h, 0, 90, INK, OVER())),
            blank
        );
    }
    assert_eq!(
        draw(4, 3, |r, c| fill_arc(r, c, 0, 0, 4, 3, 5, 0, INK, OVER())),
        blank
    );
    const MAX: i32 = i32::MAX;
    let mid = -(MAX / 2);
    assert_eq!(
        draw(4, 3, |r, c| fill_oval(
            r,
            c,
            mid,
            mid,
            MAX,
            MAX,
            INK,
            OVER()
        )),
        full
    );
    assert_eq!(
        draw(4, 3, |r, c| draw_oval(
            r,
            c,
            mid,
            mid,
            MAX,
            MAX,
            INK,
            OVER()
        )),
        blank
    );
    for v in [i32::MIN, -1, 0, 1, MAX] {
        for s in [i32::MIN, 0, 1, MAX] {
            let mut r = Raster::new(4, 3);
            let clip = r.bounds();
            fill_arc(&mut r, clip, v, v, s, s, v, s, INK, OVER());
            draw_arc(&mut r, clip, v, v, s, s, s, v, INK, OVER());
            draw_round_rect(&mut r, clip, v, v, s, s, s, v, INK, OVER());
            fill_round_rect(&mut r, clip, v, v, s, s, v, s, INK, OVER());
        }
    }
}
