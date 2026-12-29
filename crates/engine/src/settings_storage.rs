//! Versioned settings persistence with safe fallback to defaults on corrupt files.

use std::path::{Path, PathBuf};

use kiri_core::Settings;

use crate::error::EngineError;
use crate::storage::{read_capped_bytes, write_bytes_atomic};

/// Maximum settings JSON file size accepted when loading (1 MiB).
pub const MAX_SETTINGS_FILE_BYTES: u64 = 1024 * 1024;

/// Default filename inside the per-user configuration directory.
pub const SETTINGS_FILE_NAME: &str = "settings.json";

/// Result of attempting to load persisted settings from disk.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingsLoadOutcome {
    pub settings: Settings,
    pub fallback_used: bool,
    pub warning: Option<String>,
}

/// Returns the platform-standard per-user Kiri settings path without extra dependencies.
#[must_use]
pub fn default_settings_path() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .filter(|v| !v.is_empty())
            .map(|dir| PathBuf::from(dir).join("kiri").join(SETTINGS_FILE_NAME))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|dir| {
                PathBuf::from(dir)
                    .join("Library")
                    .join("Application Support")
                    .join("kiri")
                    .join(SETTINGS_FILE_NAME)
            })
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            let xdg_path = PathBuf::from(xdg);
            if xdg_path.is_absolute() {
                return Some(xdg_path.join("kiri").join(SETTINGS_FILE_NAME));
            }
        }
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|dir| {
                PathBuf::from(dir)
                    .join(".config")
                    .join("kiri")
                    .join(SETTINGS_FILE_NAME)
            })
    }
}

/// Loads and validates settings from `path`, falling back to [`Settings::default()`] on any error.
///
/// A missing file is treated as a normal first launch (`fallback_used == false`).
/// A corrupt, oversized, unreadable, or unsupported-version file never panics and is
/// left untouched on disk while returning `fallback_used == true` and a human-readable warning.
#[must_use]
pub fn load_settings_file(path: &Path) -> SettingsLoadOutcome {
    let bytes = match read_capped_bytes(path, MAX_SETTINGS_FILE_BYTES) {
        Ok(bytes) => bytes,
        Err(EngineError::ProjectNotFound(_)) => {
            return SettingsLoadOutcome {
                settings: Settings::default(),
                fallback_used: false,
                warning: None,
            };
        }
        Err(err) => {
            return SettingsLoadOutcome {
                settings: Settings::default(),
                fallback_used: true,
                warning: Some(format!(
                    "Could not read settings from {} ({err}); using defaults.",
                    path.display()
                )),
            };
        }
    };

    let mut settings: Settings = match serde_json::from_slice(&bytes) {
        Ok(parsed) => parsed,
        Err(err) => {
            return SettingsLoadOutcome {
                settings: Settings::default(),
                fallback_used: true,
                warning: Some(format!(
                    "Settings file {} is corrupted ({err}); using defaults.",
                    path.display()
                )),
            };
        }
    };

    // Upgrade valid persisted layouts from earlier steps that predate newly added panels.
    if settings.schema_version == kiri_core::SETTINGS_SCHEMA_VERSION {
        let _ = settings.layout.migrate_missing_panels();
    }

    if let Err(err) = settings.validate() {
        return SettingsLoadOutcome {
            settings: Settings::default(),
            fallback_used: true,
            warning: Some(format!(
                "Settings file {} is invalid ({err}); using defaults.",
                path.display()
            )),
        };
    }

    SettingsLoadOutcome {
        settings,
        fallback_used: false,
        warning: None,
    }
}

/// Validates and atomically saves `settings` to `path`.
///
/// # Errors
/// Returns [`EngineError`] if validation, serialization, or atomic disk write fails.
pub fn save_settings_file(settings: &Settings, path: &Path) -> Result<(), EngineError> {
    settings.validate()?;
    let payload = serde_json::to_vec_pretty(settings)
        .map_err(|err| EngineError::Internal(format!("failed to serialize settings: {err}")))?;
    write_bytes_atomic(&payload, path, "settings")
}
