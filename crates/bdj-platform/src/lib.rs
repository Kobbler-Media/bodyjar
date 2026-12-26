//! The Blu-ray Java platform on top of `bdj-vm`: the `java.awt`, `javax.tv`, `org.havi`, `org.dvb`,
//! `org.davic` and `org.bluray` classes, and what runs a disc's applications.
#![forbid(unsafe_code)]

pub mod app;
pub mod awt;
pub mod awt2d;
pub mod bean;
pub mod bdplus;
pub mod bluray;
pub mod codegen;
mod compiled;
pub mod davic;
pub mod discvfs;
pub mod dispatch;
pub mod dvb;
pub mod gui;
pub mod harness;
pub mod havi;
pub mod jmf;
pub mod lease;
pub mod lifecycle;
pub mod mock;
pub mod natutil;
pub mod navigator;
pub mod permissions;
pub mod playback;
pub mod pointer;
pub mod policy;
pub mod recording;
pub mod session;
pub mod si;
pub mod signing;
pub mod stubs;
pub mod table;
pub mod tv;
pub mod titles;
mod trace;
pub mod util_tv;

pub use gui::Surface;
pub use discvfs::DiscVfs;
pub use mock::MockNavigator;
pub use navigator::{BdjEvent, NavCall, Navigator, Reg};
pub use playback::clock_player::ClockPlayer;
pub use recording::RecordingNav;
pub use session::{BdjError, Session};