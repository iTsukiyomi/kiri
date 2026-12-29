//! Error types for `kiri-media`.

use thiserror::Error;

/// Errors produced during media discovery, probing, thumbnail extraction, or caching.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MediaError {
    /// The media file or directory does not exist.
    #[error("media file not found: {0}")]
    NotFound(String),

    /// The file extension or stream format is unsupported.
    #[error("unsupported media format: {0}")]
    UnsupportedFormat(String),

    /// Probing metadata failed (corrupt, truncated, or unreadable file).
    #[error("failed to probe media '{path}': {reason}")]
    ProbeFailed { path: String, reason: String },

    /// Thumbnail generation failed or produced invalid image bytes.
    #[error("failed to generate thumbnail for '{path}': {reason}")]
    ThumbnailFailed { path: String, reason: String },

    /// Required external media tool (`ffprobe` or `ffmpeg`) could not be launched.
    #[error("media tool '{tool}' is unavailable: {reason}")]
    ToolUnavailable { tool: String, reason: String },

    /// Subprocess exceeded the safety timeout.
    #[error("media operation timed out after {secs}s for '{path}'")]
    Timeout { path: String, secs: u64 },

    /// Input path or dimension violated safety bounds.
    #[error("invalid media input: {0}")]
    InvalidInput(String),

    /// Thumbnail cache read/write/eviction failure.
    #[error("thumbnail cache error: {0}")]
    CacheError(String),

    /// Generic filesystem I/O failure.
    #[error("media I/O error: {0}")]
    Io(String),
}
