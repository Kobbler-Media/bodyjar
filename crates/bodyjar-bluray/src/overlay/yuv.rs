//! HDMV menus and subtitles, for `bd_register_overlay_proc`.
//!
//! Hosts keep a list of the rectangles they were sent and blend all of them,
//! so an area may only be sent again as the same rectangle, or after a clear.

use std::ffi::c_void;
use std::ptr::null;

use bodyjar::{Frame, Plane, Rect};

use super::palette::encode;
use super::shared::SharedRuns;
use super::{CLEAR, CLOSE, DRAW, FLUSH, INIT, MENU, NO_PTS, SUBTITLES};
use crate::types::{Overlay, OverlayProc};

pub struct YuvPlanes {
    host: Host,
    planes: [State; 2],
}

struct Host {
    handle: *mut c_void,
    proc: OverlayProc,
}

// SAFETY: hosts of this interface expect calls from any thread, one at a time.
unsafe impl Send for Host {}

#[derive(Default)]
struct State {
    /// The plane's size, while it is open.
    size: Option<(u32, u32)>,
    /// The rectangles the host has.
    areas: Vec<Rect>,
}

fn number(plane: Plane) -> u8 {
    match plane {
        Plane::Subtitles => SUBTITLES,
        _ => MENU,
    }
}

const NOWHERE: Rect = Rect { x: 0, y: 0, w: 0, h: 0 };

impl YuvPlanes {
    pub fn new(handle: *mut c_void, proc: OverlayProc) -> Self {
        Self { host: Host { handle, proc }, planes: Default::default() }
    }

    pub fn frame(&mut self, frame: &Frame<'_>) {
        let plane = number(frame.plane);
        let state = &mut self.planes[usize::from(plane)];
        let pts = frame.pts.unwrap_or(NO_PTS);
        let size = (frame.width, frame.height);
        if state.size != Some(size) {
            if state.size.is_some() {
                self.host.send(plane, CLOSE, NO_PTS, NOWHERE);
            }
            *state = State { size: Some(size), areas: Vec::new() };
            self.host.send(plane, INIT, NO_PTS, Rect::new(0, 0, size.0, size.1));
        }
        let mut redrawn = Vec::new();
        let mut added = Vec::new();
        for area in frame.dirty {
            if state.areas.contains(area) {
                redrawn.push(*area);
            } else {
                added.extend(visible_part(frame, *area));
            }
        }
        let all = || state.areas.iter().chain(&added);
        if added.iter().any(|new| all().any(|a| a != new && overlap(a, new))) {
            self.host.send(plane, CLEAR, NO_PTS, NOWHERE);
            state.areas.clear();
            redrawn.clear();
            let whole = Rect::new(0, 0, frame.width, frame.height);
            added = visible_part(frame, whole).into_iter().collect();
        }
        for area in redrawn {
            self.host.draw(frame, plane, pts, area);
        }
        for area in added {
            state.areas.extend(self.host.draw(frame, plane, pts, area));
        }
        self.host.send(plane, FLUSH, pts, NOWHERE);
    }

    pub fn clear(&mut self, plane: Plane) {
        let plane = number(plane);
        let state = &mut self.planes[usize::from(plane)];
        if !std::mem::take(&mut state.areas).is_empty() {
            self.host.send(plane, CLEAR, NO_PTS, NOWHERE);
            self.host.send(plane, FLUSH, NO_PTS, NOWHERE);
        }
    }

    pub fn close(&mut self, plane: u8) {
        let state = &mut self.planes[usize::from(plane)];
        if std::mem::take(state).size.is_some() {
            self.host.send(plane, CLOSE, NO_PTS, NOWHERE);
        }
    }
}

impl Drop for YuvPlanes {
    fn drop(&mut self) {
        self.close(SUBTITLES);
        self.close(MENU);
        // The host's sign that no more will come.
        // SAFETY: as in `send`.
        unsafe { (self.host.proc)(self.host.handle, null()) }
    }
}

impl Host {
    fn send(&self, plane: u8, cmd: u8, pts: i64, area: Rect) {
        self.call(&Overlay {
            pts,
            plane,
            cmd,
            palette_update_flag: 0,
            x: area.x as u16,
            y: area.y as u16,
            w: area.w as u16,
            h: area.h as u16,
            palette: null(),
            img: null(),
        });
    }

    fn call(&self, overlay: &Overlay) {
        // SAFETY: registered together with `handle`, for such calls.
        unsafe { (self.proc)(self.handle, overlay) }
    }

    /// Returns the rectangles used: several if one palette is not enough.
    fn draw(&self, frame: &Frame<'_>, plane: u8, pts: i64, area: Rect) -> Vec<Rect> {
        let Some(picture) = encode(frame.pixels, frame.width, area, frame.height) else {
            let (a, b) = halves(area);
            return [a, b].into_iter().flat_map(|half| self.draw(frame, plane, pts, half)).collect();
        };
        let runs = SharedRuns::new(picture.runs);
        self.call(&Overlay {
            pts,
            plane,
            cmd: DRAW,
            palette_update_flag: 0,
            x: area.x as u16,
            y: area.y as u16,
            w: area.w as u16,
            h: area.h as u16,
            palette: picture.palette.as_ptr(),
            img: runs.as_ptr(),
        });
        vec![area]
    }
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

fn halves(area: Rect) -> (Rect, Rect) {
    let Rect { x, y, w, h } = area;
    match h > 1 {
        true => (Rect::new(x, y, w, h / 2), Rect::new(x, y + h / 2, w, h - h / 2)),
        false => (Rect::new(x, y, w / 2, h), Rect::new(x + w / 2, y, w - w / 2, h)),
    }
}

/// The smallest rectangle around what can be seen within `area`.
fn visible_part(frame: &Frame<'_>, area: Rect) -> Option<Rect> {
    let mut found: Option<(u32, u32, u32, u32)> = None;
    for y in area.y..area.y + area.h {
        let start = (y * frame.width + area.x) as usize;
        let row = &frame.pixels[start..start + area.w as usize];
        let Some(first) = row.iter().position(|p| p >> 24 != 0) else { continue };
        let last = row.iter().rposition(|p| p >> 24 != 0).unwrap_or(first);
        let (first, last) = (area.x + first as u32, area.x + last as u32);
        let (x0, y0, x1, _) = found.unwrap_or((first, y, last, y));
        found = Some((x0.min(first), y0, x1.max(last), y));
    }
    found.map(|(x0, y0, x1, y1)| Rect::new(x0, y0, x1 - x0 + 1, y1 - y0 + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ON: u32 = 0xff12_3456;

    /// Records (command, x, y, w, h).
    unsafe extern "C" fn record(handle: *mut c_void, overlay: *const Overlay) {
        let calls = &mut *handle.cast::<Vec<(u8, [u16; 4])>>();
        calls.push(overlay.as_ref().map_or((99, [0; 4]), |o| (o.cmd, [o.x, o.y, o.w, o.h])));
    }

    #[test]
    fn rectangles_never_pile_up_at_the_host() {
        let mut calls: Vec<(u8, [u16; 4])> = Vec::new();
        let handle: *mut c_void = (&raw mut calls).cast();
        let taken = || unsafe { std::mem::take(&mut *handle.cast::<Vec<(u8, [u16; 4])>>()) };
        let mut planes = YuvPlanes::new(handle, record);
        let mut pixels = vec![0; 100];
        let mut show = |on: &[(usize, usize)], off: &[(usize, usize)], dirty: Rect| {
            on.iter().for_each(|(x, y)| pixels[y * 10 + x] = ON);
            off.iter().for_each(|(x, y)| pixels[y * 10 + x] = 0);
            planes.frame(&Frame {
                plane: Plane::Menu,
                width: 10,
                height: 10,
                pixels: &pixels,
                dirty: &[dirty],
                pts: None,
            });
            taken()
        };
        let flush = (FLUSH, [0; 4]);
        let button = Rect::new(1, 1, 2, 2);
        assert_eq!(
            show(&[(1, 1), (2, 2)], &[], Rect::new(0, 0, 10, 10)),
            [(INIT, [0, 0, 10, 10]), (DRAW, [1, 1, 2, 2]), flush]
        );
        assert_eq!(show(&[(1, 2)], &[(1, 1)], button), [(DRAW, [1, 1, 2, 2]), flush]);
        assert_eq!(show(&[(8, 8)], &[], Rect::new(7, 7, 3, 3)), [(DRAW, [8, 8, 1, 1]), flush]);
        assert_eq!(
            show(&[(3, 3)], &[], Rect::new(2, 2, 2, 2)),
            [(CLEAR, [0; 4]), (DRAW, [1, 2, 8, 7]), flush]
        );
        planes.clear(Plane::Menu);
        planes.clear(Plane::Menu);
        assert_eq!(taken(), [(CLEAR, [0; 4]), flush]);
        drop(planes);
        assert_eq!(taken(), [(CLOSE, [0; 4]), (99, [0; 4])]);
    }

    #[test]
    fn a_picture_with_many_colours_is_sent_in_pieces() {
        let mut calls: Vec<(u8, [u16; 4])> = Vec::new();
        let pixels: Vec<u32> = (0..400).map(|i| 0xff00_0000 | i).collect();
        let whole = Rect::new(0, 0, 400, 1);
        YuvPlanes::new((&raw mut calls).cast(), record).frame(&Frame {
            plane: Plane::Subtitles,
            width: 400,
            height: 1,
            pixels: &pixels,
            dirty: &[whole],
            pts: Some(5),
        });
        let drawn: Vec<_> = calls.iter().filter(|c| c.0 == DRAW).map(|c| c.1).collect();
        assert_eq!(drawn, [[0, 0, 200, 1], [200, 0, 200, 1]]);
    }
}
