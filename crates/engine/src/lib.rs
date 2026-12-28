//! Headless API for Kiri.
//!
//! Both the native UI (`kiri-ui`) and command-line tool (`kiri-cli`) interact
//! with projects exclusively through [`Engine`].

pub mod commands;
pub mod engine;
pub mod error;
pub mod settings_storage;
pub mod storage;

pub use engine::{APP_LICENSE, APP_NAME, APP_VERSION, AppInfo, Engine, FrameRenderSummary};
pub use error::EngineError;
pub use kiri_core::{
    AccentColor, BatchResponse, BatchStep, BatchStepResult, CommandDescriptor, CommandError,
    CommandResponse, DEFAULT_ACCENT_HEX, DEFAULT_UI_SCALE, EditorTheme, ErrorCode, FrameRate,
    LayoutAxis, LayoutNode, MAX_UI_SCALE, MIN_UI_SCALE, PanelId, ProjectSummary,
    SETTINGS_SCHEMA_VERSION, Settings, ThemeMode, Tick,
};
pub use settings_storage::{
    MAX_SETTINGS_FILE_BYTES, SETTINGS_FILE_NAME, SettingsLoadOutcome, default_settings_path,
    load_settings_file, save_settings_file,
};
pub use storage::{MAX_PROJECT_FILE_BYTES, read_capped_bytes};
