//! Platform-independent core types for Kiri.
//!
//! Contains integer tick time, rational frame rates, project model,
//! command envelopes, error codes, and bounded undo history.

pub mod command;
pub mod error;
pub mod id;
pub mod media;
pub mod project;
pub mod settings;
pub mod shortcut;
pub mod time;

pub use command::{
    BatchResponse, BatchStep, BatchStepResult, CommandDescriptor, CommandError, CommandResponse,
    CommandScope, ErrorCode, HistoryEntry, HistorySnapshot, UndoStack,
};
pub use error::CoreError;
pub use id::{BinId, ClipId, MAX_ID_LEN, MediaId, ProjectId, SequenceId, TrackId};
pub use media::{
    ColorMatrix, ColorRange, DEFAULT_STILL_DURATION_SECS, MAX_BINS_PER_PROJECT,
    MAX_MEDIA_ITEMS_PER_PROJECT, MAX_MEDIA_NAME_LEN, MAX_MEDIA_PATH_LEN, MediaBin, MediaItem,
    MediaKind, MediaLabel, MediaMetadata, MediaSortField, MediaViewMode, PlaybackResolution,
    SortOrder, ViewerZoomMode,
};
pub use project::{
    Clip, DEFAULT_HEIGHT, DEFAULT_WIDTH, MAX_CLIPS_PER_TRACK, MAX_DIMENSION, MAX_PROJECT_NAME_LEN,
    MAX_SEQUENCES_PER_PROJECT, MAX_SOURCE_ID_LEN, MAX_TRACKS_PER_SEQUENCE,
    MIN_PROJECT_SCHEMA_VERSION, PROJECT_SCHEMA_VERSION, Project, ProjectSummary, Sequence, Track,
    TrackKind,
};
pub use settings::{
    AccentColor, DEFAULT_ACCENT_HEX, DEFAULT_AUTOSAVE_INTERVAL_SECS, DEFAULT_AUTOSAVE_VERSIONS,
    DEFAULT_THUMBNAIL_CACHE_MB, DEFAULT_UI_SCALE, EditorTheme, LayoutAxis, LayoutNode,
    MAX_AUTOSAVE_INTERVAL_SECS, MAX_AUTOSAVE_VERSIONS, MAX_LAYOUT_CHILDREN, MAX_LAYOUT_DEPTH,
    MAX_LAYOUT_NODES, MAX_RECENT_PROJECTS, MAX_THUMBNAIL_CACHE_MB, MAX_UI_SCALE,
    MIN_AUTOSAVE_INTERVAL_SECS, MIN_AUTOSAVE_VERSIONS, MIN_THUMBNAIL_CACHE_MB, MIN_UI_SCALE,
    PanelId, SETTINGS_SCHEMA_VERSION, Settings, ThemeMode, validate_autosave_interval,
    validate_autosave_versions, validate_thumbnail_cache_mb, validate_ui_scale,
};
pub use shortcut::{
    KeyBinding, MAX_COMMAND_ID_LEN, MAX_SHORTCUT_OVERRIDES, MAX_SHORTCUT_STRING_LEN,
    ShortcutConflict, default_keymap, find_conflicts, normalize_key_name, resolve_keymap,
    validate_shortcut_overrides,
};
pub use time::{FrameRate, TICKS_PER_SECOND, Tick};
