//! What lies behind the video: a colour and perhaps a still image over it.

use crate::awt2d::blit::{draw_image, ImageDraw};
use crate::awt2d::composite::Composite;
use crate::awt2d::geom::Rect;
use crate::awt2d::raster::Raster;
use crate::awt2d::shapes::clear_rect;
use crate::session::Session;

use super::pixels::Content;
use super::GuiState;

/// An image stretched over part of the screen, given as shares of its size.
pub struct Still {
    pub picture: Raster,
    /// Left, top, width and height.
    pub area: [f32; 4],
}

/// Replace everything on the background plane.
pub fn show(s: &Session, color: i32, still: Option<&Still>) {
    let plane = GuiState::lock(s).background();
    let all = plane.bounds();
    if let Content::Ready(r) = &mut *plane.screen().lock() {
        clear_rect(r, all, all, color);
        if let Some(still) = still {
            let op = ImageDraw {
                dst: on_plane(still.area, all),
                src: still.picture.bounds(),
                flip_x: false,
                flip_y: false,
                background: None,
                composite: Composite::default(),
                smooth: true,
            };
            draw_image(r, all, &still.picture, &op);
        }
    }
    plane.touch(all);
    plane.present();
}

fn on_plane([x, y, w, h]: [f32; 4], plane: Rect) -> Rect {
    let (pw, ph) = (plane.width() as f32, plane.height() as f32);
    let at = |v: f32, size: f32| (v * size).round() as i32;
    Rect::new(at(x, pw), at(y, ph), at(x + w, pw), at(y + h, ph))
}
