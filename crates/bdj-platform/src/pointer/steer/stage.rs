//! What steering needs from the running menu.

use super::eye::Eye;
use super::key::Key;

/// A newer event, another key press or the end of the session makes the current job pointless.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

pub trait Stage {
    /// Milliseconds on a clock that never goes back.
    fn now(&self) -> u64;

    /// Whether there is only time left to put the highlight back.
    fn is_late(&self) -> bool {
        false
    }

    /// Wait until something was painted or the time has come.
    fn wait(&mut self, until: u64) -> Result<(), Cancelled>;

    /// Show the eye what was painted since the last time.
    fn show(&mut self, eye: &mut Eye);

    /// Show the eye the latest state and press a key if that still is what the caller expects.
    /// Returns whether the key was pressed.
    fn press(
        &mut self,
        key: Key,
        eye: &mut Eye,
        expected: &mut dyn FnMut(&Eye) -> bool,
    ) -> Result<bool, Cancelled>;
}
