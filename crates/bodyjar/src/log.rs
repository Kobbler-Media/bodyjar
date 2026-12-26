use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Error,
    Info,
    /// Something a disc's own program printed.
    Disc,
}

/// Receives messages from any of the player's threads.
pub type LogSink = Arc<dyn Fn(LogLevel, &str) + Send + Sync>;

/// A sink that may be absent.
#[derive(Clone, Default)]
pub(crate) struct Log(pub Option<LogSink>);

impl Log {
    pub fn error(&self, message: impl std::fmt::Display) {
        self.write(LogLevel::Error, message);
    }

    pub fn write(&self, level: LogLevel, message: impl std::fmt::Display) {
        if let Some(sink) = &self.0 {
            sink(level, &message.to_string());
        }
    }
}
