//! The graphics planes over the video.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub use bdj_hdmv::Rect;

/// The planes, bottom to top. Menu and Java never show at the same time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plane {
    Subtitles,
    /// HDMV menus.
    Menu,
    /// Whatever a BD-J title draws. Where no film shows, its background is
    /// below that.
    Java,
}

/// A plane's new contents.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    pub plane: Plane,
    pub width: u32,
    pub height: u32,
    /// The whole plane, `0xAARRGGBB` with straight alpha, `width` per row.
    pub pixels: &'a [u32],
    /// What changed since the plane's last frame.
    pub dirty: &'a [Rect],
    /// When to show it on the clip's clock (90 kHz), or at once. Only
    /// subtitles carry one, and only for hosts that do not report positions.
    pub pts: Option<i64>,
}

/// Receives overlay changes, on whichever thread makes them. Must not call
/// back into the player.
pub trait OverlaySink: Send {
    fn frame(&mut self, frame: &Frame<'_>);

    /// The plane shows nothing from now on.
    fn clear(&mut self, plane: Plane);
}

/// The sink the player's threads share.
#[derive(Clone, Default)]
pub(crate) struct OverlaySlot {
    sink: Arc<Mutex<Option<Box<dyn OverlaySink>>>>,
}

impl OverlaySlot {
    pub fn set(&self, sink: Option<Box<dyn OverlaySink>>) {
        let old = std::mem::replace(&mut *self.lock(), sink);
        drop(old);
    }

    pub fn frame(&self, frame: &Frame<'_>) {
        if let Some(sink) = &mut *self.lock() {
            sink.frame(frame);
        }
    }

    pub fn clear(&self, plane: Plane) {
        if let Some(sink) = &mut *self.lock() {
            sink.clear(plane);
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Box<dyn OverlaySink>>> {
        self.sink.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A sink that keeps the planes for a host that would rather look when it
/// draws. Clones share the planes.
#[derive(Clone, Default)]
pub struct OverlayBuffer(Arc<Mutex<[PlaneImage; 3]>>);

/// One plane of an [`OverlayBuffer`].
#[derive(Clone, Debug, Default)]
pub struct PlaneImage {
    pub width: u32,
    pub height: u32,
    /// `0xAARRGGBB` with straight alpha, `width` per row.
    pub pixels: Vec<u32>,
    pub visible: bool,
    /// Changed areas. Clear the list after uploading them.
    pub dirty: Vec<Rect>,
}

impl OverlayBuffer {
    /// Looks at one plane. The player waits for `look` to finish before it
    /// draws again.
    pub fn with<R>(&self, plane: Plane, look: impl FnOnce(&mut PlaneImage) -> R) -> R {
        let mut planes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        look(&mut planes[plane as usize])
    }
}

impl OverlaySink for OverlayBuffer {
    fn frame(&mut self, frame: &Frame<'_>) {
        self.with(frame.plane, |image| {
            image.visible = true;
            if (image.width, image.height) != (frame.width, frame.height) {
                (image.width, image.height) = (frame.width, frame.height);
                image.pixels = frame.pixels.to_vec();
                image.dirty = vec![Rect::new(0, 0, frame.width, frame.height)];
                return;
            }
            for rect in frame.dirty {
                let (x, w) = (rect.x as usize, rect.w as usize);
                for y in rect.y as usize..(rect.y + rect.h) as usize {
                    let row = y * frame.width as usize + x;
                    image.pixels[row..row + w].copy_from_slice(&frame.pixels[row..row + w]);
                }
            }
            image.dirty.extend(frame.dirty);
        });
    }

    fn clear(&mut self, plane: Plane) {
        self.with(plane, |image| {
            if std::mem::take(&mut image.visible) {
                image.pixels.fill(0);
                image.dirty = vec![Rect::new(0, 0, image.width, image.height)];
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_buffer_holds_the_latest_picture_and_what_changed() {
        let buffer = OverlayBuffer::default();
        let draw = |pixels: &[u32], dirty| {
            let frame = Frame { plane: Plane::Menu, width: 2, height: 2, pixels, dirty: &[dirty], pts: None };
            buffer.clone().frame(&frame);
        };
        let look = || {
            buffer.with(Plane::Menu, |p| (p.pixels.clone(), std::mem::take(&mut p.dirty), p.visible))
        };
        draw(&[1, 2, 3, 4], Rect::new(0, 0, 1, 1));
        assert_eq!(look(), (vec![1, 2, 3, 4], vec![Rect::new(0, 0, 2, 2)], true));
        draw(&[9, 9, 9, 9], Rect::new(1, 1, 1, 1));
        assert_eq!(look(), (vec![1, 2, 3, 9], vec![Rect::new(1, 1, 1, 1)], true));
        buffer.clone().clear(Plane::Menu);
        assert_eq!(look(), (vec![0; 4], vec![Rect::new(0, 0, 2, 2)], false));
        assert!(!look().2);
    }
}
