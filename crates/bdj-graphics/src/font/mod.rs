//! From font files to glyph bitmaps. `sfnt` finds the tables, [`face`] reads one face, `glyf` and
//! `cff` decode its outlines, [`outline`] flattens them and [`raster`] fills them. [`FontDb`] ties
//! these together for callers.

mod cff;
mod cmap;
pub mod db;
pub mod face;
mod glyf;
mod macroman;
mod names;
pub mod outline;
pub mod raster;
mod sfnt;
mod system;
#[cfg(test)]
mod testkit;
#[cfg(test)]
mod tests;

pub use db::{advance_px, scaled_px, FontDb, LinePx};
pub use face::FaceModel;
pub use outline::Contour;
pub use raster::{rasterize, GlyphRaster};
pub use sfnt::FontError;
