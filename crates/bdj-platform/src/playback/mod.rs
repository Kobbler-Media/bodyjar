//! What Java hears about playback: the disc's titles, the register rules and event delivery.
//!
//! Events are queued and sent by [`drain_emissions`] once the navigator lock is free.
//! A listener may call back into the navigator, which would deadlock under the lock.

pub mod clock_player;
pub mod disc;
pub mod registers;

use bdj_vm::Machine;

use crate::navigator::Navigator;
use crate::session::Session;

/// Sends the queued events to the applications. The caller must not hold the navigator lock.
/// A failing listener is logged and does not keep the others from their events.
pub fn drain_emissions(
    machine: &mut Machine,
    session: &Session,
    nav: &std::sync::Arc<std::sync::Mutex<dyn Navigator + Send>>,
) {
    let queued = nav.lock().expect("navigator lock poisoned").take_emissions();
    for (event, param) in queued {
        if let Err(e) = crate::dispatch::route(machine, session, event, param, &[]) {
            session.log(
                "error",
                "playback",
                &format!("emission {:?}({param}) failed: {e}", event),
            );
        }
    }
}

