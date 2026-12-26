//! The `org.havi.ui` surface: class tables with their natives.

use std::sync::Arc;

use bdj_vm::Machine;

use crate::session::Session;
use crate::table::{self, ClassDef};

pub mod animatelook;
pub mod animation;
pub mod backdrop;
pub mod background;
pub mod component;
pub mod configuration;
pub mod device;
pub mod draw;
pub mod effect;
pub mod emulated;
pub mod entry;
pub mod entrylook;
pub mod event;
pub mod factory;
pub mod fields;
pub mod fontcaps;
pub mod graphiclook;
pub mod icon;
pub mod interfaces;
pub mod keys;
pub mod lines;
pub mod list;
pub mod listlook;
pub mod look;
pub mod matte;
pub mod modes;
pub mod multicaster;
pub mod navigate;
pub mod order;
pub mod orient;
pub mod range;
pub mod rangelook;
pub mod reserve;
pub mod scene;
pub mod shapes;
pub mod sound;
pub mod template;
pub mod text;
pub mod textlayout;
pub mod textlook;
pub mod toggle;
pub mod video;
pub mod visible;

const TABLES: &[&[ClassDef]] = &[
    &interfaces::CLASSES,
    &event::CLASSES,
    &multicaster::CLASSES,
    &keys::CLASSES,
    &device::CLASSES,
    &configuration::CLASSES,
    &template::CLASSES,
    &shapes::CLASSES,
    &background::CLASSES,
    &backdrop::CLASSES,
    &emulated::CLASSES,
    &order::CLASSES,
    &component::CLASSES,
    &scene::CLASSES,
    &factory::CLASSES,
    &matte::CLASSES,
    &fontcaps::CLASSES,
    &visible::CLASSES,
    &textlayout::CLASSES,
    &textlook::CLASSES,
    &graphiclook::CLASSES,
    &animatelook::CLASSES,
    &rangelook::CLASSES,
    &entrylook::CLASSES,
    &listlook::CLASSES,
    &text::CLASSES,
    &icon::CLASSES,
    &animation::CLASSES,
    &effect::CLASSES,
    &range::CLASSES,
    &entry::CLASSES,
    &list::CLASSES,
];

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    table::classes(TABLES)
}

pub fn register(machine: &mut Machine, session: &Arc<Session>) {
    table::register(machine, session, TABLES);
}
