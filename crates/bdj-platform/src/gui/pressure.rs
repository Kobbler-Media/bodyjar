//! Makes the collector aware of image memory it cannot see.

use bdj_vm::Machine;

use crate::session::Session;

use super::GuiState;

/// New image bytes after which unreachable images should be collected.
const BUDGET: usize = 96 << 20;

/// Account for new image memory. Every `BUDGET` bytes the Java heap is
/// collected, so that finalizers get to release dead images.
pub fn note(machine: &mut Machine, session: &Session, bytes: usize) {
    let due = {
        let mut g = GuiState::lock(session);
        g.unaccounted += bytes;
        let due = g.unaccounted > BUDGET;
        if due {
            g.unaccounted = 0;
        }
        due
    };
    if due {
        machine.memory().want_collection();
    }
}
