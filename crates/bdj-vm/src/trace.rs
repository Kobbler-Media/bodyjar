//! Switches for diagnostic output.

use std::sync::OnceLock;

/// On if an environment variable is set. The variable is read once, so asking is cheap enough for
/// any path.
pub struct Switch {
    variable: &'static str,
    on: OnceLock<bool>,
}

impl Switch {
    pub const fn new(variable: &'static str) -> Switch {
        Switch { variable, on: OnceLock::new() }
    }

    #[inline]
    pub fn is_on(&self) -> bool {
        *self.on.get_or_init(|| std::env::var_os(self.variable).is_some())
    }
}
