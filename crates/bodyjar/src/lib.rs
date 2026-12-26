//! Plays a Blu-ray disc: its films, its HDMV and BD-J menus, and the jumps between them, over one
//! reader and one set of player registers.
//!
//! A host owns a [`Player`] and does four things:
//!
//! - calls [`Player::read`] for transport-stream bytes, with [`Event`]s in between that say what
//!   the next bytes are;
//! - calls [`Player::set_position`] with the timestamp on screen, which drives menus, marks and
//!   timers;
//! - passes keys and pointer input on;
//! - shows the overlay planes, pushed to an [`OverlaySink`] or polled from an [`OverlayBuffer`].
//!
//! BD-J menus run on a thread of their own. Only [`Player::pointer_targets`] and [`Player::close`]
//! wait for it.

#![forbid(unsafe_code)]

mod clock;
mod core;
mod error;
mod event;
mod info;
mod input;
mod interruptible;
mod java;
mod log;
mod overlay;
mod player;
mod registers;
mod uo;

pub use bdj_disc::{DiscFiles, DiscSource, FolderFiles, HttpRangeSource, LocalDiscSource, SoundEffect};
pub use bdj_hdmv::MenuButton;
pub use bdj_platform::pointer::{Kind as PointerKind, Status as PointerStatus};
pub use bdj_player as playback;
pub use error::{Error, Result};
pub use event::{Area, Event, Fault, VideoWindow};
pub use info::{DiscInfo, TitleEntry};
pub use input::{Key, KeyAction};
pub use log::{LogLevel, LogSink};
pub use overlay::{Frame, OverlayBuffer, OverlaySink, Plane, PlaneImage, Rect};
pub use player::{Player, PlayerOptions, Read};
pub use registers::RegisterFile;
pub use uo::{Restriction, UserOperation, UserOperations};
