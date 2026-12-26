//! The host's two overlay callbacks: run-length encoded YCbCr for HDMV menus
//! and subtitles, ARGB for BD-J.

mod argb;
mod palette;
mod shared;
mod yuv;

use std::ffi::c_void;
use std::sync::{Arc, Mutex};

use bodyjar::{Frame, OverlaySink, Plane};

use argb::ArgbPlane;
use yuv::YuvPlanes;

use crate::handle::{lock, with, Bluray};
use crate::types::{ArgbBuffer, ArgbOverlayProc, OverlayProc};

const SUBTITLES: u8 = 0;
/// HDMV menus and BD-J share a plane; only one of them is ever up.
const MENU: u8 = 1;

const INIT: u8 = 0;
const CLOSE: u8 = 1;
const CLEAR: u8 = 2;
const DRAW: u8 = 3;
const FLUSH: u8 = 6;

const NO_PTS: i64 = -1;

#[derive(Default)]
pub struct Overlays {
    yuv: Mutex<Option<YuvPlanes>>,
    argb: Mutex<Option<ArgbPlane>>,
}

impl Overlays {
    /// Forgets the callbacks. None runs after this returns.
    pub fn clear(&self) {
        *lock(&self.yuv) = None;
        *lock(&self.argb) = None;
    }

    pub fn sink(self: &Arc<Self>) -> Box<dyn OverlaySink> {
        Box::new(Sink(self.clone()))
    }
}

struct Sink(Arc<Overlays>);

impl OverlaySink for Sink {
    fn frame(&mut self, frame: &Frame<'_>) {
        match frame.plane {
            Plane::Java => {
                if let Some(yuv) = &mut *lock(&self.0.yuv) {
                    yuv.close(MENU);
                }
                if let Some(argb) = &mut *lock(&self.0.argb) {
                    argb.frame(frame);
                }
            }
            plane => {
                if plane == Plane::Menu {
                    if let Some(argb) = &mut *lock(&self.0.argb) {
                        argb.close();
                    }
                }
                if let Some(yuv) = &mut *lock(&self.0.yuv) {
                    yuv.frame(frame);
                }
            }
        }
    }

    fn clear(&mut self, plane: Plane) {
        match plane {
            Plane::Java => {
                if let Some(argb) = &mut *lock(&self.0.argb) {
                    argb.close();
                }
            }
            Plane::Menu | Plane::Subtitles => {
                if let Some(yuv) = &mut *lock(&self.0.yuv) {
                    yuv.clear(plane);
                }
            }
        }
    }
}

/// Gives a new callback the current picture.
fn repaint(bd: &Bluray) {
    if let Some(player) = bd.player() {
        player.set_overlay(Some(bd.overlays.sink()));
    }
}

#[no_mangle]
pub unsafe extern "C" fn bd_register_overlay_proc(
    bd: *mut Bluray,
    handle: *mut c_void,
    proc: Option<OverlayProc>,
) {
    with(bd, (), |bd| {
        *lock(&bd.overlays.yuv) = proc.map(|proc| YuvPlanes::new(handle, proc));
        proc.map(|_| repaint(bd))
    });
}

/// `buffer` is optional: memory of the host's to draw into.
#[no_mangle]
pub unsafe extern "C" fn bd_register_argb_overlay_proc(
    bd: *mut Bluray,
    handle: *mut c_void,
    proc: Option<ArgbOverlayProc>,
    buffer: *mut ArgbBuffer,
) {
    with(bd, (), |bd| {
        *lock(&bd.overlays.argb) = proc.map(|proc| ArgbPlane::new(handle, proc, buffer));
        proc.map(|_| repaint(bd))
    });
}
