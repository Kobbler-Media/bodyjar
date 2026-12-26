//! `javax.tv` parts outside service selection, timers and media: containers and service data.

mod container;

use std::sync::Arc;

use bdj_vm::Machine;

use crate::session::Session;
use crate::table::{self, ClassDef};

const TABLES: &[&[ClassDef]] = &[&container::CLASSES];

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    table::classes(TABLES)
}

pub fn register(machine: &mut Machine, session: &Arc<Session>) {
    table::register(machine, session, TABLES);
}
