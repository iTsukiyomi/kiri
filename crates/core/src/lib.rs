//! Platform-independent core types for Kiri.
//!
//! Contains integer tick time, rational frame rates, project model,
//! command envelopes, error codes, and bounded undo history.

pub mod command;
pub mod error;
pub mod id;
pub mod project;
pub mod time;

pub use command::{
    BatchResponse, BatchStep, BatchStepResult, CommandDescriptor, CommandError, CommandResponse,
    DEFAULT_MAX_UNDO_DEPTH, ErrorCode, UndoStack,
};
pub use error::CoreError;
pub use id::ProjectId;
pub use project::{
    DEFAULT_HEIGHT, DEFAULT_WIDTH, MAX_DIMENSION, MAX_PROJECT_NAME_LEN, PROJECT_SCHEMA_VERSION,
    Project, ProjectSummary,
};
pub use time::{FrameRate, TICKS_PER_SECOND, Tick};
