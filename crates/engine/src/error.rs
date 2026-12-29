//! Error types for `kiri-engine` mapped to stable [`ErrorCode`] values.

use kiri_core::{CommandError, CoreError, ErrorCode};
use kiri_media::MediaError;
use kiri_render::RenderError;
use thiserror::Error;

/// Errors returned by [`crate::Engine`] operations.
#[derive(Debug, Error)]
pub enum EngineError {
    #[error("unknown command: {0}")]
    UnknownCommand(String),

    #[error("invalid parameters: {0}")]
    InvalidParams(String),

    #[error("no project is currently open")]
    NoProjectOpen,

    #[error("project file not found: {0}")]
    ProjectNotFound(String),

    #[error("validation failed: {0}")]
    Validation(#[from] CoreError),

    #[error("render failed: {0}")]
    Render(#[from] RenderError),

    #[error("media error: {0}")]
    Media(#[from] MediaError),

    #[error("I/O error: {0}")]
    Io(String),

    #[error("internal error: {0}")]
    Internal(String),
}

impl EngineError {
    /// Returns the stable machine-readable [`ErrorCode`] for this error.
    #[must_use]
    pub const fn code(&self) -> ErrorCode {
        match self {
            Self::UnknownCommand(_) => ErrorCode::UnknownCommand,
            Self::InvalidParams(_) => ErrorCode::InvalidParams,
            Self::NoProjectOpen | Self::ProjectNotFound(_) => ErrorCode::ProjectNotFound,
            Self::Validation(_) => ErrorCode::ValidationError,
            Self::Render(_) => ErrorCode::RenderError,
            Self::Media(_) => ErrorCode::MediaError,
            Self::Io(_) => ErrorCode::IoError,
            Self::Internal(_) => ErrorCode::InternalError,
        }
    }

    /// Converts this error into a serializable [`CommandError`].
    #[must_use]
    pub fn to_command_error(&self) -> CommandError {
        CommandError::new(self.code(), self.to_string())
    }
}
