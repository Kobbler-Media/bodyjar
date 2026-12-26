//! The `org.bluray.*` family.

pub mod application;
mod disc;
mod facts;
pub mod net;
mod sounds;
pub mod storage;
mod storedjar;
pub mod system;
pub mod ti;
mod transport;
pub mod ui;
pub mod vfs;

pub use transport::nav;

use bdj_vm::Machine;

use std::sync::Arc;

use crate::session::Session;

const TABLES: &[&[crate::table::ClassDef]] = &[&disc::CLASSES];

pub fn classes() -> Vec<(&'static str, Vec<u8>)> {
    let mut out = application::classes();
    out.extend(system::classes());
    out.extend(ti::classes());
    out.extend(storage::classes());
    out.extend(vfs::classes());
    out.extend(ui::classes());
    out.extend(crate::table::classes(TABLES));
    out
}

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    application::register(machine, Arc::clone(&session));
    transport::register(machine, &session);
    facts::register(machine, &session);
    ti::register(machine, Arc::clone(&session));
    storage::register(machine, Arc::clone(&session));
    vfs::register(machine, Arc::clone(&session));
    ui::register(machine, &session);
    crate::table::register(machine, &session, TABLES);
}
