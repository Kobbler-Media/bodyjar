//! Test helper: draw onto a small raster and read the result as text.

use super::geom::Rect;
use super::raster::Raster;

/// Translucent white: one blend over black is 0x80 grey, a second is brighter.
pub const INK: i32 = 0x80FF_FFFFu32 as i32;
const GROUND: i32 = 0xFF00_0000u32 as i32;
const ONCE: i32 = 0xFF80_8080u32 as i32;

/// Rows of `.` (untouched), `#` (blended once) and `!` (anything else). Also
/// checks that the returned rectangle is exactly the bounds of the drawn pixels.
pub fn draw(w: i32, h: i32, op: impl FnOnce(&mut Raster, Rect) -> Rect) -> Vec<String> {
    let mut r = Raster::new(w, h);
    r.pixels_mut().fill(GROUND);
    let clip = r.bounds();
    let touched = op(&mut r, clip);
    let mut bounds = Rect::default();
    let mut rows = vec![String::new(); h as usize];
    for y in 0..h {
        for x in 0..w {
            let mark = match r.get(x, y) {
                GROUND => '.',
                ONCE => '#',
                _ => '!',
            };
            if mark != '.' {
                bounds = bounds.union(Rect::xywh(x, y, 1, 1));
            }
            rows[y as usize].push(mark);
        }
    }
    assert_eq!(touched, bounds, "touched rectangle for {rows:#?}");
    rows
}
