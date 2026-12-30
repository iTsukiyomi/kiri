//! Headless API for Kiri.
//!
//! Both the native UI (`kiri-ui`) and command-line tool (`kiri-cli`) interact
//! with projects exclusively through [`Engine`].

pub mod commands;
pub mod engine;
pub mod error;
pub mod media_ops;
pub mod recovery;
pub mod registry;
pub mod settings_storage;
pub mod storage;
pub mod viewer;

pub use engine::{
    APP_LICENSE, APP_NAME, APP_VERSION, AppInfo, Engine, FrameRenderSummary, ShortcutEntry,
    ShortcutsSnapshot,
};
pub use error::EngineError;
pub use kiri_core::{
    AccentColor, BatchResponse, BatchStep, BatchStepResult, BinId, Clip, ClipId, ColorMatrix,
    ColorRange, CommandDescriptor, CommandError, CommandResponse, CommandScope, DEFAULT_ACCENT_HEX,
    DEFAULT_AUTOSAVE_INTERVAL_SECS, DEFAULT_AUTOSAVE_VERSIONS, DEFAULT_STILL_DURATION_SECS,
    DEFAULT_THUMBNAIL_CACHE_MB, DEFAULT_UI_SCALE, EditorTheme, ErrorCode, FrameRate, HistoryEntry,
    HistorySnapshot, KeyBinding, LayoutAxis, LayoutNode, MAX_AUTOSAVE_INTERVAL_SECS,
    MAX_AUTOSAVE_VERSIONS, MAX_BINS_PER_PROJECT, MAX_COMMAND_ID_LEN, MAX_MEDIA_ITEMS_PER_PROJECT,
    MAX_RECENT_PROJECTS, MAX_SHORTCUT_OVERRIDES, MAX_SHORTCUT_STRING_LEN, MAX_THUMBNAIL_CACHE_MB,
    MAX_UI_SCALE, MIN_AUTOSAVE_INTERVAL_SECS, MIN_AUTOSAVE_VERSIONS, MIN_PROJECT_SCHEMA_VERSION,
    MIN_THUMBNAIL_CACHE_MB, MIN_UI_SCALE, MediaBin, MediaId, MediaItem, MediaKind, MediaLabel,
    MediaMetadata, MediaSortField, MediaViewMode, PROJECT_SCHEMA_VERSION, PanelId,
    PlaybackResolution, ProjectSummary, SETTINGS_SCHEMA_VERSION, Sequence, SequenceId, Settings,
    ShortcutConflict, SortOrder, ThemeMode, Tick, Track, TrackId, TrackKind, ViewerZoomMode,
    default_keymap, find_conflicts, normalize_key_name, resolve_keymap, validate_autosave_interval,
    validate_autosave_versions, validate_shortcut_overrides, validate_thumbnail_cache_mb,
};
pub use kiri_media::{
    CacheStats, DEFAULT_FRAME_CACHE_BYTES, DecodeRequest, DecodedFrame, DecodedPixelFormat,
    FfmpegCliDecoder, FrameCache, FrameCacheKey, FrameCacheStats, FrameDecoder, FrameIndex,
    ImportErrorEntry, ImportJobEvent, ImportJobHandle, MediaError, ProbedImportItem,
    ThumbnailCache, ThumbnailEvent, ThumbnailImage, ThumbnailJob, ThumbnailRequest,
    ThumbnailWorker, VideoStreamReader, resolve_media_tool, spawn_import_job,
};
pub use kiri_render::{YuvCoefficients, ycbcr_to_rgb8, yuv_coefficients, yuv420p_to_rgba8};
pub use media_ops::{MediaQuery, filter_and_sort_media, is_media_offline};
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
pub use viewer::{ShuttleAction, ViewerState, next_shuttle_rate};
