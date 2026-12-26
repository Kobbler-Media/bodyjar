//! The overlay planes, composed like a video output does.

use std::sync::{Arc, Mutex};

use bodyjar::{Frame, OverlaySink, Plane};

pub const WIDTH: u32 = 1920;
pub const HEIGHT: u32 = 1080;

/// `WIDTH` by `HEIGHT` pixels, straight-alpha RGBA.
pub type Picture = Vec<u8>;

#[derive(Default)]
struct PlaneCopy {
    width: u32,
    pixels: Vec<u32>,
}

#[derive(Default)]
struct State {
    planes: [PlaneCopy; 3],
    changes: usize,
}

#[derive(Clone, Default)]
pub struct Screen(Arc<Mutex<State>>);

impl OverlaySink for Screen {
    fn frame(&mut self, frame: &Frame<'_>) {
        let mut state = self.0.lock().unwrap();
        let plane = &mut state.planes[frame.plane as usize];
        let mut changed = false;
        if plane.pixels.len() != frame.pixels.len() || plane.width != frame.width {
            *plane = PlaneCopy { width: frame.width, pixels: vec![0; frame.pixels.len()] };
            plane.pixels.copy_from_slice(frame.pixels);
            changed = true;
        }
        // Only what is said to have changed is copied, to notice when that is wrong.
        for rect in frame.dirty {
            for y in rect.y..rect.y + rect.h {
                let start = (y * frame.width + rect.x) as usize;
                let row = start..start + rect.w as usize;
                changed |= plane.pixels[row.clone()] != frame.pixels[row.clone()];
                plane.pixels[row.clone()].copy_from_slice(&frame.pixels[row]);
            }
        }
        state.changes += usize::from(changed);
    }

    fn clear(&mut self, plane: Plane) {
        let mut state = self.0.lock().unwrap();
        state.planes[plane as usize] = PlaneCopy::default();
        state.changes += 1;
    }
}

impl Screen {
    /// How often the planes changed since the last call.
    pub fn take_changes(&self) -> usize {
        std::mem::take(&mut self.0.lock().unwrap().changes)
    }

    /// Whether anything can be seen on a plane.
    #[allow(dead_code)]
    pub fn shows(&self, plane: Plane) -> bool {
        self.0.lock().unwrap().planes[plane as usize].pixels.iter().any(|p| p >> 24 != 0)
    }

    pub fn picture(&self) -> Picture {
        let state = self.0.lock().unwrap();
        let mut composed = vec![0u32; (WIDTH * HEIGHT) as usize];
        for plane in state.planes.iter().filter(|p| p.width > 0) {
            let rows = plane.pixels.chunks(plane.width as usize);
            for (to, from) in composed.chunks_mut(WIDTH as usize).zip(rows) {
                for (to, from) in to.iter_mut().zip(from) {
                    *to = over(*from, *to);
                }
            }
        }
        let rgba = |p: u32| if p >> 24 == 0 { [0; 4] } else { p.rotate_left(8).to_be_bytes() };
        composed.into_iter().flat_map(rgba).collect()
    }
}

fn over(top: u32, bottom: u32) -> u32 {
    let (top_alpha, bottom_alpha) = (top >> 24, bottom >> 24);
    if top_alpha == 255 || bottom_alpha == 0 {
        return top;
    }
    let below = bottom_alpha * (255 - top_alpha);
    let alpha = top_alpha * 255 + below;
    let mix = |shift: u32| {
        let part = |colour: u32| colour >> shift & 0xff;
        ((part(top) * top_alpha * 255 + part(bottom) * below + alpha / 2) / alpha) << shift
    };
    ((alpha + 127) / 255) << 24 | mix(16) | mix(8) | mix(0)
}
