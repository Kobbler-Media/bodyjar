//! libbluray's C interface over [`bodyjar`], for players that already use it.
//!
//! `include/libbluray` declares it, and `include/bodyjar.h` what this library
//! adds. Every function that takes a `BLURAY *` may be called from any thread.

#![allow(clippy::missing_safety_doc)]

#[cfg(all(target_os = "android", target_arch = "arm"))]
mod arm_memory;
mod clpi;
mod debug;
mod events;
mod extensions;
mod files;
mod gate;
mod handle;
mod info;
mod lifecycle;
mod memory;
mod menus;
mod meta;
mod overlay;
mod playback;
mod settings;
mod sources;
mod title_info;
mod titles;
mod types;
mod unsupported;

#[cfg(test)]
mod background_tests;
#[cfg(test)]
mod layout_tests;
#[cfg(test)]
mod teardown_tests;
