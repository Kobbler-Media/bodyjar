//! An application at run time: its context, its queues and the runner of its xlet. The Java side is
//! `java/src/org/bodyjar`.

pub mod context;
mod runner;

use std::sync::Arc;

use bdj_vm::Machine;

use crate::session::Session;

/// The context an xlet is given.
pub const CONTEXT: &str = "org/bodyjar/AppContext";
/// Takes the xlet through its life.
pub const RUNNER: &str = "org/bodyjar/XletRunner";
/// Makes an application's callbacks on a thread of its own.
pub const QUEUE: &str = "org/bodyjar/CallbackQueue";
/// One queued call.
pub const CALLBACK: &str = "org/bodyjar/Callback";

const LOG: &str = "app";

pub fn register(machine: &mut Machine, session: Arc<Session>) {
    context::register(machine, &session);
    runner::register(machine, &session);
}
