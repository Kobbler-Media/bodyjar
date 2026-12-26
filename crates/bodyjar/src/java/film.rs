//! How much of the screen the film takes, which decides where a BD-J title's
//! background shows.

use bdj_platform::awt2d::blit::{draw_image, ImageDraw};
use bdj_platform::awt2d::composite::{blend_span, Composite};
use bdj_platform::awt2d::geom;
use bdj_platform::awt2d::raster::Raster;

use crate::event::{Area, VideoWindow};
use crate::overlay::Rect;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Film {
    /// Nothing plays, or the title hides it.
    Gone,
    Window(Area),
    #[default]
    Whole,
}

impl Film {
    pub fn playing(window: VideoWindow) -> Self {
        let (source, to) = (window.source, window.destination);
        let hidden = source.w <= 0.0 || source.h <= 0.0 || to.w <= 0.0 || to.h <= 0.0;
        match to {
            _ if hidden => Film::Gone,
            Area::WHOLE => Film::Whole,
            window => Film::Window(window),
        }
    }

    /// The film's pixels on a plane of this size.
    pub fn on_plane(self, width: u32, height: u32) -> Rect {
        let area = match self {
            Film::Gone => return Rect::new(0, 0, 0, 0),
            Film::Whole => return Rect::new(0, 0, width, height),
            Film::Window(area) => area,
        };
        // Casts of floats saturate, which cuts off what lies outside.
        let at = |share: f32, size: u32| ((share * size as f32).round() as u32).min(size);
        let (x, y) = (at(area.x, width), at(area.y, height));
        Rect::new(x, y, at(area.x + area.w, width) - x, at(area.y + area.h, height) - y)
    }
}

/// The background at the size of the graphics.
pub(super) fn scaled(background: Raster, width: u32, height: u32) -> Raster {
    let (width, height) = (width as i32, height as i32);
    if (background.width, background.height) == (width, height) {
        return background;
    }
    let mut scaled = Raster::new(width, height);
    let whole = scaled.bounds();
    let op = ImageDraw {
        dst: whole,
        src: geom::Rect::new(0, 0, background.width, background.height),
        flip_x: false,
        flip_y: false,
        background: None,
        composite: Composite::default(),
        smooth: true,
    };
    draw_image(&mut scaled, whole, &background, &op);
    scaled
}

/// Composes one area: graphics over the background, but only graphics where the film is.
pub(super) fn compose(to: &mut Raster, area: Rect, graphics: Option<&[i32]>, background: &Raster, film: Rect) {
    let stride = to.width as usize;
    let film = film.intersect(&area);
    let left = area.x as usize;
    let to = to.pixels_mut();
    for y in area.y..area.y + area.h {
        let row = y as usize * stride + left;
        let row = row..row + area.w as usize;
        let out = &mut to[row.clone()];
        out.copy_from_slice(&background.pixels()[row.clone()]);
        if !film.is_empty() && (film.y..film.y + film.h).contains(&y) {
            let start = film.x as usize - left;
            out[start..start + film.w as usize].fill(0);
        }
        if let Some(graphics) = graphics {
            blend_span(out, &graphics[row], Composite::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_decides_where_the_film_is() {
        let window = |source: [f32; 4], to: [f32; 4]| VideoWindow { source: source.into(), destination: to.into() };
        const ALL: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
        for (source, to, pixels) in [
            (ALL, ALL, [0, 0, 1920, 1080]),
            (ALL, [0.625, 0.125, 0.25, 0.5], [1200, 135, 480, 540]),
            (ALL, [-0.5, 0.5, 1.0, 1.0], [0, 540, 960, 540]),
            (ALL, [-0.5, -0.5, 2.0, 2.0], [0, 0, 1920, 1080]),
            (ALL, [2.0, 0.0, 1.0, 1.0], [1920, 0, 0, 1080]),
            (ALL, [0.5, 0.5, 0.0, 0.0], [0, 0, 0, 0]),
            ([0.0; 4], ALL, [0, 0, 0, 0]),
        ] {
            let Rect { x, y, w, h } = Film::playing(window(source, to)).on_plane(1920, 1080);
            assert_eq!([x, y, w, h], pixels, "{source:?} to {to:?}");
        }
    }
}
