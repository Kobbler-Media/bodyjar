//! What BD-J titles draw, for `bd_register_argb_overlay_proc`.

use std::ffi::c_void;
use std::ptr::null;

use bodyjar::{Frame, Rect};

use super::{CLOSE, DRAW, FLUSH, INIT, MENU, NO_PTS};
use crate::types::{ArgbBuffer, ArgbOverlay, ArgbOverlayProc, DirtyArea};

pub struct ArgbPlane {
    handle: *mut c_void,
    proc: ArgbOverlayProc,
    buffer: *mut ArgbBuffer,
    /// The plane's size, while it is open.
    size: Option<(u32, u32)>,
}

// SAFETY: hosts of this interface expect calls from any thread, one at a time.
unsafe impl Send for ArgbPlane {}

impl ArgbPlane {
    pub fn new(handle: *mut c_void, proc: ArgbOverlayProc, buffer: *mut ArgbBuffer) -> Self {
        Self { handle, proc, buffer, size: None }
    }

    fn send(&self, cmd: u8, area: Rect, stride: u32, argb: *const u32) {
        let overlay = ArgbOverlay {
            pts: NO_PTS,
            plane: MENU,
            cmd,
            x: area.x as u16,
            y: area.y as u16,
            w: area.w as u16,
            h: area.h as u16,
            stride: stride as u16,
            argb,
        };
        // SAFETY: registered together with `handle`, for such calls.
        unsafe { (self.proc)(self.handle, &overlay) }
    }

    pub fn frame(&mut self, frame: &Frame<'_>) {
        let size = (frame.width, frame.height);
        let whole = Rect::new(0, 0, frame.width, frame.height);
        let mut dirty = frame.dirty;
        if self.size != Some(size) {
            self.close();
            self.size = Some(size);
            self.send(INIT, whole, 0, null());
            dirty = std::slice::from_ref(&whole);
        }
        if dirty.is_empty() {
            return;
        }
        for area in dirty {
            if !self.draw_into_buffer(frame, *area) {
                // VLC copies whole rows, so what follows the area has to be the plane.
                let start = (area.y * frame.width + area.x) as usize;
                self.send(DRAW, *area, frame.width, frame.pixels[start..].as_ptr());
            }
        }
        self.send(FLUSH, Rect::new(0, 0, 0, 0), 0, null());
    }

    /// Copies to the host's buffer. False if it has none that is large enough.
    fn draw_into_buffer(&self, frame: &Frame<'_>, area: Rect) -> bool {
        // SAFETY: the host keeps the buffer until it registers another one.
        let Some(buffer) = (unsafe { self.buffer.as_mut() }) else { return false };
        let (width, height) = (buffer.width as u32, buffer.height as u32);
        let pixels = buffer.buf[usize::from(MENU)];
        if pixels.is_null() || width < frame.width || height < frame.height {
            return false;
        }
        let start = pixels.wrapping_add((area.y * width + area.x) as usize);
        // SAFETY: the area lies within the frame, and that within the buffer.
        unsafe {
            if let Some(lock) = buffer.lock {
                lock(self.buffer);
            }
            for row in 0..area.h {
                let from = ((area.y + row) * frame.width + area.x) as usize;
                let from = &frame.pixels[from..from + area.w as usize];
                let to = start.wrapping_add((row * width) as usize);
                std::ptr::copy_nonoverlapping(from.as_ptr(), to, from.len());
            }
            if let Some(unlock) = buffer.unlock {
                unlock(self.buffer);
            }
        }
        buffer.dirty[usize::from(MENU)] = DirtyArea {
            x0: area.x as u16,
            y0: area.y as u16,
            x1: (area.x + area.w).saturating_sub(1) as u16,
            y1: (area.y + area.h).saturating_sub(1) as u16,
        };
        self.send(DRAW, area, width, start);
        true
    }

    pub fn close(&mut self) {
        if self.size.take().is_some() {
            self.send(CLOSE, Rect::new(0, 0, 0, 0), 0, null());
        }
    }
}

impl Drop for ArgbPlane {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use bodyjar::Plane;

    use super::*;

    /// Copies like VLC does: all in one go, up to the end of the last row.
    unsafe extern "C" fn copy_rows(handle: *mut c_void, overlay: *const ArgbOverlay) {
        let (copied, o) = (&mut *handle.cast::<Vec<Vec<u32>>>(), &*overlay);
        if o.cmd == DRAW {
            let len = usize::from(o.stride) * usize::from(o.h) - usize::from(o.x);
            copied.push(std::slice::from_raw_parts(o.argb, len).to_vec());
        }
    }

    type Call = (u8, [u16; 4], u16);

    unsafe extern "C" fn record(handle: *mut c_void, overlay: *const ArgbOverlay) {
        let (calls, o) = (&mut *handle.cast::<Vec<Call>>(), &*overlay);
        calls.push((o.cmd, [o.x, o.y, o.w, o.h], o.stride));
    }

    fn frame<'a>(width: u32, pixels: &'a [u32], dirty: &'a [Rect]) -> Frame<'a> {
        let height = pixels.len() as u32 / width;
        Frame { plane: Plane::Java, width, height, pixels, dirty, pts: None }
    }

    #[test]
    fn a_plane_opens_once_and_every_change_ends_with_a_flush() {
        const NONE: [u16; 4] = [0; 4];
        let mut calls: Vec<Call> = Vec::new();
        let recorder = &raw mut calls;
        let mut plane = ArgbPlane::new(recorder.cast(), record, std::ptr::null_mut());
        let (small, large) = ([0; 8], [0; 18]);
        let corner = [Rect::new(1, 1, 2, 1)];
        // SAFETY: nothing else looks at the calls meanwhile.
        let expect = |what: &str, wanted: &[Call]| unsafe {
            assert_eq!(std::mem::take(&mut *recorder), wanted, "{what}");
        };
        let opened = [(INIT, [0, 0, 4, 2], 0), (DRAW, [0, 0, 4, 2], 4), (FLUSH, NONE, 0)];

        plane.frame(&frame(4, &small, &corner));
        expect("the first frame is drawn whole", &opened);
        plane.frame(&frame(4, &small, &corner));
        expect("then what changed", &[(DRAW, [1, 1, 2, 1], 4), (FLUSH, NONE, 0)]);
        plane.frame(&frame(4, &small, &[]));
        expect("which may be nothing", &[]);
        plane.frame(&frame(6, &large, &corner));
        let whole = [0, 0, 6, 3];
        let reopened = [(CLOSE, NONE, 0), (INIT, whole, 0), (DRAW, whole, 6), (FLUSH, NONE, 0)];
        expect("another size", &reopened);
        plane.close();
        plane.close();
        expect("closing twice", &[(CLOSE, NONE, 0)]);
        plane.frame(&frame(4, &small, &corner));
        expect("opening again", &opened);
        drop(plane);
        expect("going away", &[(CLOSE, NONE, 0)]);
    }

    #[test]
    fn areas_go_into_a_buffer_of_the_hosts_with_its_own_width() {
        let mut calls: Vec<Call> = Vec::new();
        let mut memory = [0; 15];
        // SAFETY: all of it may be zero.
        let mut buffer: ArgbBuffer = unsafe { std::mem::zeroed() };
        (buffer.width, buffer.height) = (5, 3);
        buffer.buf[usize::from(MENU)] = memory.as_mut_ptr();
        let mut plane = ArgbPlane::new((&raw mut calls).cast(), record, &mut buffer);
        plane.frame(&frame(3, &[1, 2, 3, 4, 5, 6], &[]));
        plane.frame(&frame(3, &[9, 9, 9, 9, 7, 8], &[Rect::new(1, 1, 2, 1)]));
        drop(plane);
        assert_eq!(memory, [1, 2, 3, 0, 0, 4, 7, 8, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(calls[3], (DRAW, [1, 1, 2, 1], 5));
        let dirty = &buffer.dirty[usize::from(MENU)];
        assert_eq!([dirty.x0, dirty.y0, dirty.x1, dirty.y1], [1, 1, 2, 1]);
    }

    #[test]
    fn an_area_can_be_copied_together_with_the_rest_of_its_rows() {
        let mut copied: Vec<Vec<u32>> = Vec::new();
        let pixels: Vec<u32> = (0..20).collect();
        let mut plane = ArgbPlane::new((&raw mut copied).cast(), copy_rows, std::ptr::null_mut());
        for area in [Rect::new(0, 0, 5, 4), Rect::new(2, 1, 2, 2), Rect::new(4, 3, 1, 1)] {
            plane.frame(&Frame {
                plane: Plane::Java,
                width: 5,
                height: 4,
                pixels: &pixels,
                dirty: &[area],
                pts: None,
            });
        }
        drop(plane);
        assert_eq!(copied, [(0..20).collect(), (7..15).collect(), vec![19]]);
    }
}
