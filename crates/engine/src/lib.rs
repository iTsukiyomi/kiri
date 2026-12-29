//! Headless API for Kiri.
//!
//! Both the native UI (`kiri-ui`) and command-line tool (`kiri-cli`) interact
//! with projects exclusively through [`Engine`].

pub mod commands;
pub mod engine;
pub mod error;
pub mod recovery;
pub mod registry;
pub mod settings_storage;
pub mod storage;

pub use engine::{
    APP_LICENSE, APP_NAME, APP_VERSION, AppInfo, Engine, FrameRenderSummary, ShortcutEntry,
    ShortcutsSnapshot,
};
pub use error::EngineError;
pub use kiri_core::{
    AccentColor, BatchResponse, BatchStep, BatchStepResult, Clip, ClipId, CommandDescriptor,
    CommandError, CommandResponse, CommandScope, DEFAULT_ACCENT_HEX,
    DEFAULT_AUTOSAVE_INTERVAL_SECS, DEFAULT_AUTOSAVE_VERSIONS, DEFAULT_UI_SCALE, EditorTheme,
    ErrorCode, FrameRate, HistoryEntry, HistorySnapshot, KeyBinding, LayoutAxis, LayoutNode,
    MAX_AUTOSAVE_INTERVAL_SECS, MAX_AUTOSAVE_VERSIONS, MAX_COMMAND_ID_LEN, MAX_RECENT_PROJECTS,
    MAX_SHORTCUT_OVERRIDES, MAX_SHORTCUT_STRING_LEN, MAX_UI_SCALE, MIN_AUTOSAVE_INTERVAL_SECS,
    MIN_AUTOSAVE_VERSIONS, MIN_PROJECT_SCHEMA_VERSION, MIN_UI_SCALE, PROJECT_SCHEMA_VERSION,
    PanelId, ProjectSummary, SETTINGS_SCHEMA_VERSION, Sequence, SequenceId, Settings,
    ShortcutConflict, ThemeMode, Tick, Track, TrackId, TrackKind, default_keymap, find_conflicts,
    normalize_key_name, resolve_keymap, validate_autosave_interval, validate_autosave_versions,
    validate_shortcut_overrides,
};
pub use recovery::{
    AUTOSAVE_DIR_NAME, AutosaveVersion, JOURNAL_DIR_NAME, JournalEntry, MAX_JOURNAL_FILE_BYTES,
    RecoveryCandidate, append_journal_entry, autosave_dir, clear_journal, journal_file_path,
    list_autosaves, list_recovery_candidates, now_epoch_ms, read_journal_entries, write_autosave,
};
pub use registry::{CommandHandler, CommandRegistry, RegisteredCommand};
pub use settings_storage::{
    MAX_SETTINGS_FILE_BYTES, SETTINGS_FILE_NAME, SettingsLoadOutcome, default_settings_path,
    load_settings_file, save_settings_file,
};
pub use storage::{MAX_PROJECT_FILE_BYTES, read_capped_bytes};
