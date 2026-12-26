//! Lets the host's callbacks run one at a time, and none after `bd_close`.

use std::sync::Mutex;

use crate::handle::lock;

#[derive(Default)]
pub struct Gate {
    shut: Mutex<bool>,
}

impl Gate {
    /// Runs `call` unless the gate is shut.
    pub fn pass<R>(&self, call: impl FnOnce() -> R) -> Option<R> {
        let shut = lock(&self.shut);
        (!*shut).then(call)
    }

    /// Waits for a call in progress and refuses later ones.
    pub fn shut(&self) {
        *lock(&self.shut) = true;
    }
}
