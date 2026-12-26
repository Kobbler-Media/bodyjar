//! The `java.awt` surface: class tables with their natives.

use std::sync::Arc;

use bdj_vm::Machine;

use crate::session::Session;
use crate::table::{self, ClassDef};

pub mod color;
pub mod component;
pub mod composite;
pub mod container;
pub mod device;
pub mod event;
pub mod font;
mod fontindex;
pub mod geom;
pub mod graphics;
pub mod host;
pub mod image;
pub(crate) mod keycodes;
pub mod list;
mod members;
pub mod producer;
pub mod toolkit;
pub mod tracker;

const TABLES: &[&[ClassDef]] = &[
    &color::CLASSES,
    &component::CLASSES,
    &composite::CLASSES,
    &container::CLASSES,
    &device::CLASSES,
    &event::CLASSES,
    &font::CLASSES,
    &geom::CLASSES,
    &graphics::CLASSES,
    &host::CLASSES,
    &image::CLASSES,
    &producer::CLASSES,
    &toolkit::CLASSES,
    &tracker::CLASSES,
    &crate::gui::queue::CLASSES,
];

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    table::classes(TABLES)
}

pub fn register(machine: &mut Machine, session: &Arc<Session>) {
    table::register(machine, session, TABLES);
}
