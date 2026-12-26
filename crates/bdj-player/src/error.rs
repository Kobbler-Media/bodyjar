pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Disc(#[from] bdj_disc::Error),
    #[error("the disc size is unknown, so nothing on it can be located")]
    UnknownSize,
    #[error("playlist {0:05} is not on this disc")]
    PlaylistMissing(u32),
    #[error("playlist {0:05} has no play items")]
    PlaylistEmpty(u32),
    #[error("clip {0} is not on this disc")]
    ClipMissing(String),
    #[error("the stream is encrypted")]
    Encrypted,
    #[error("there is no {what} {index}")]
    OutOfRange { what: &'static str, index: u64 },
}

impl Error {
    pub(crate) fn out_of_range(what: &'static str, index: impl TryInto<u64>) -> Self {
        Error::OutOfRange {
            what,
            index: index.try_into().unwrap_or(u64::MAX),
        }
    }
}
