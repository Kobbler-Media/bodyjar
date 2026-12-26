//! Running a disc's titles: which BD-J applications are alive, and the
//! switch from one title's application table to the next.
//!
//! Apps and the host only queue requests ([`Session::request_title`]).
//! The [`TitleManager`] carries them out from the session's pump, one
//! non-blocking step at a time, so an app can start another title from
//! the very thread its own teardown waits for.
//!
//! [`Session::request_title`]: crate::Session::request_title

mod events;
mod home;
mod launch;
mod manager;
mod natives;
mod prepare;
mod request;
mod source;
mod teardown;

pub use home::jar_path;
pub use manager::{AppStatus, TitleManager, TitleStatus};
pub use request::{TitleRequest, TitleRequests, TITLE_FIRST_PLAY, TITLE_TOP_MENU};
pub use source::{ClassFiles, TitleSource, DiscTitles};

pub(crate) use natives::{classes, register};
