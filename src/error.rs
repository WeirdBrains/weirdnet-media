//! The crate's error type.

use std::fmt;

/// What went wrong. Messages never contain the media itself, a transcript or a file's contents.
#[derive(Debug)]
#[non_exhaustive]
pub enum MediaError {
    /// The input can't be read as what it claims to be (a truncated WAV, an unknown container).
    Invalid(String),
    /// The input or the request is refused on purpose (a URL, a playlist, a disallowed format).
    Refused(String),
    /// A limit was reached (input size, output size, duration, a missing limit that planning needs).
    Limit(String),
    /// A child process ran past its time limit and was stopped.
    Timeout {
        /// The limit, in seconds.
        seconds: u64,
    },
    /// ffmpeg or ffprobe is missing or couldn't start.
    Unavailable(String),
    /// ffmpeg or ffprobe exited with an error. `stderr` is truncated to 2 KiB.
    Failed {
        /// `ffmpeg` or `ffprobe`.
        tool: &'static str,
        /// The exit status, as text.
        status: String,
        /// The first 2 KiB of the child's stderr.
        stderr: String,
    },
    /// An I/O error reading or writing a file the caller named.
    Io(std::io::Error),
}

/// `Result` with [`MediaError`].
pub type Result<T, E = MediaError> = std::result::Result<T, E>;

impl MediaError {
    pub(crate) fn invalid(msg: impl Into<String>) -> Self {
        MediaError::Invalid(msg.into())
    }

    pub(crate) fn refused(msg: impl Into<String>) -> Self {
        MediaError::Refused(msg.into())
    }

    pub(crate) fn limit(msg: impl Into<String>) -> Self {
        MediaError::Limit(msg.into())
    }
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MediaError::Invalid(m) => write!(f, "invalid media: {m}"),
            MediaError::Refused(m) => write!(f, "refused: {m}"),
            MediaError::Limit(m) => write!(f, "limit: {m}"),
            MediaError::Timeout { seconds } => write!(f, "stopped after the {seconds} s time limit"),
            MediaError::Unavailable(m) => write!(f, "unavailable: {m}"),
            MediaError::Failed { tool, status, stderr } => {
                if stderr.is_empty() {
                    write!(f, "{tool} failed ({status})")
                } else {
                    write!(f, "{tool} failed ({status}): {stderr}")
                }
            }
            MediaError::Io(e) => write!(f, "i/o: {e}"),
        }
    }
}

impl std::error::Error for MediaError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            MediaError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for MediaError {
    fn from(e: std::io::Error) -> Self {
        MediaError::Io(e)
    }
}
