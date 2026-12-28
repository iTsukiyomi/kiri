//! Platform-independent core types for Kiri.
//!
//! Contains integer tick time, rational frame rates, project model,
//! command envelopes, error codes, and bounded undo history.

pub mod command;
pub mod error;
pub mod id;
pub mod project;
pub mod settings;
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
pub use settings::{
    AccentColor, DEFAULT_ACCENT_HEX, DEFAULT_UI_SCALE, EditorTheme, LayoutAxis, LayoutNode,
    MAX_LAYOUT_CHILDREN, MAX_LAYOUT_DEPTH, MAX_LAYOUT_NODES, MAX_UI_SCALE, MIN_UI_SCALE, PanelId,
    SETTINGS_SCHEMA_VERSION, Settings, ThemeMode, validate_ui_scale,
};
pub use time::{FrameRate, TICKS_PER_SECOND, Tick};
