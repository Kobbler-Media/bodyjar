//! `org.bluray.ui`: frame-accurate animation, device configurations and remote-control keys.

use std::sync::Arc;

use bdj_vm::Machine;

use crate::session::Session;
use crate::table::{self, ClassDef};

pub mod animation;
mod buffers;
mod config;
mod images;
mod params;
mod player;
mod runner;
mod sequence;
mod sync;

pub use animation::{forget_context, Animations};

const TABLES: &[&[ClassDef]] =
    &[&params::CLASSES, &animation::CLASSES, &images::CLASSES, &sync::CLASSES, &runner::CLASSES, &config::CLASSES];

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    table::classes(TABLES)
}

pub fn register(machine: &mut Machine, session: &Arc<Session>) {
    table::register(machine, session, TABLES);
}
