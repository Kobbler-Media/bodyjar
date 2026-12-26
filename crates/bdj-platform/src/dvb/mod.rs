pub mod application;
pub mod attributes;
pub mod event;
pub mod io;
pub mod ixc;
mod text;
pub mod user;

use bdj_vm::Machine;

use std::sync::Arc;

use crate::session::Session;
use crate::table::{self, ClassDef};

const TABLES: &[&[ClassDef]] = &[&ixc::CLASSES, &text::CLASSES];

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = application::classes();
    out.extend(event::classes());
    out.extend(io::classes());
    out.extend(table::classes(TABLES));
    out
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    application::register(machine, Arc::clone(&session));
    event::register(machine, Arc::clone(&session));
    io::register(machine, Arc::clone(&session));
    ixc::register(machine, Arc::clone(&session));
    user::register(machine, Arc::clone(&session));
    table::register(machine, &session, TABLES);
}