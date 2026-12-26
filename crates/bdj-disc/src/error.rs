use std::result;

pub type Result<T> = result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("disc I/O: {0}")]
    Io(#[from] std::io::Error),

    /// An HTTP request failed or its answer cannot be used.
    #[error("HTTP range request failed: {0}")]
    Http(String),

    /// The data is malformed or not supported.
    #[error("format error: {0}")]
    Format(String),

    #[error("no such path in the image: {0}")]
    NotFound(String),
}

impl Error {
    pub fn format(msg: impl std::fmt::Display) -> Self {
        Error::Format(msg.to_string())
    }
}