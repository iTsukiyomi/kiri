//! Headless API for Kiri.
//!
//! Both the native UI (`kiri-ui`) and command-line tool (`kiri-cli`) interact
//! with projects exclusively through [`Engine`].

pub mod commands;
pub mod engine;
pub mod error;
pub mod registry;
pub mod settings_storage;
pub mod storage;

pub use engine::{
    APP_LICENSE, APP_NAME, APP_VERSION, AppInfo, Engine, FrameRenderSummary, ShortcutEntry,
    ShortcutsSnapshot,
};
pub use error::EngineError;
pub use kiri_core::{
    AccentColor, BatchResponse, BatchStep, BatchStepResult, CommandDescriptor, CommandError,
    CommandResponse, CommandScope, DEFAULT_ACCENT_HEX, DEFAULT_UI_SCALE, EditorTheme, ErrorCode,
    FrameRate, HistoryEntry, HistorySnapshot, KeyBinding, LayoutAxis, LayoutNode,
    MAX_COMMAND_ID_LEN, MAX_SHORTCUT_OVERRIDES, MAX_SHORTCUT_STRING_LEN, MAX_UI_SCALE,
    MIN_UI_SCALE, PanelId, ProjectSummary, SETTINGS_SCHEMA_VERSION, Settings, ShortcutConflict,
    ThemeMode, Tick, default_keymap, find_conflicts, normalize_key_name, resolve_keymap,
    validate_shortcut_overrides,
};
pub use registry::{CommandHandler, CommandRegistry, RegisteredCommand};
pub use settings_storage::{
    MAX_SETTINGS_FILE_BYTES, SETTINGS_FILE_NAME, SettingsLoadOutcome, default_settings_path,
    load_settings_file, save_settings_file,
};
pub use storage::{MAX_PROJECT_FILE_BYTES, read_capped_bytes};
