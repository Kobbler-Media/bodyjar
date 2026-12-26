//! Immediate-mode 2D engine behind the AWT graphics classes: plain pixels in,
//! plain pixels out, with no VM types, locks or globals.

pub mod blit;
pub mod clip;
pub mod composite;
pub mod format;
pub mod geom;
pub mod mask;
mod paint;
mod polygon;
pub mod raster;
pub mod region;
mod round;
mod sample;
pub mod scale;
pub mod shapes;
#[cfg(test)]
mod testart;
pub mod text;
