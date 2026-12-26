//! The crate's diagnostic switches.

use bdj_vm::trace::Switch;

/// Player register reads and writes.
pub(crate) static REGISTERS: Switch = Switch::new("BDJ_REG_TRACE");
/// Objects the session keeps, and events fired at them.
pub(crate) static ROOTS: Switch = Switch::new("BODYJAR_ROOTS_TRACE");
/// Keep objects through a second handle instead of promoting their own.
pub(crate) static RETAIN_TWIN: Switch = Switch::new("BODYJAR_RETAIN_TWIN");
