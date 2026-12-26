pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Playback(#[from] bdj_player::Error),
    #[error(transparent)]
    Disc(#[from] bdj_disc::Error),
    /// No title or playlist is open, so there is nothing to read or seek in.
    #[error("nothing is playing")]
    NothingPlaying,
    #[error("the disc has no menus")]
    NoMenus,
    #[error("the disc has no title {0}")]
    NoSuchTitle(u32),
    /// The disc does not allow this now.
    #[error("the disc forbids {0:?} at this point")]
    Forbidden(crate::UserOperation),
    #[error("the player was closed")]
    Closed,
}
