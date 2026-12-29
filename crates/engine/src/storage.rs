//! Atomic project persistence and size-capped file loading.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use kiri_core::Project;

use crate::error::EngineError;

/// Maximum project JSON file size accepted when opening (16 MiB).
pub const MAX_PROJECT_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// Maximum attempts to pick a unique temp filename before giving up.
const MAX_TEMP_ATTEMPTS: usize = 16;

/// Safe byte cap for the base filename portion of a temp file (leaves room for suffix).
const MAX_TEMP_BASE_BYTES: usize = 180;

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Reads a regular file into raw bytes, rejecting files larger than `max_bytes`.
///
/// Reading bytes before decoding UTF-8 ensures oversized files never fail with a
/// misleading UTF-8 boundary truncation error.
///
/// # Errors
/// Returns [`EngineError::ProjectNotFound`], [`EngineError::InvalidParams`], or [`EngineError::Io`].
pub fn read_capped_bytes(path: &Path, max_bytes: u64) -> Result<Vec<u8>, EngineError> {
    let file = File::open(path).map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            EngineError::ProjectNotFound(path.display().to_string())
        } else {
            EngineError::Io(format!("failed to open {}: {err}", path.display()))
        }
    })?;

    let metadata = file
        .metadata()
        .map_err(|err| EngineError::Io(format!("failed to stat {}: {err}", path.display())))?;
    if !metadata.is_file() {
        return Err(EngineError::Io(format!(
            "path is not a regular file: {}",
            path.display()
        )));
    }
    if metadata.len() > max_bytes {
        return Err(EngineError::InvalidParams(format!(
            "file {} exceeds max size of {max_bytes} bytes",
            path.display()
        )));
    }

    let mut bytes = Vec::new();
    let limit = max_bytes.saturating_add(1);
    file.take(limit)
        .read_to_end(&mut bytes)
        .map_err(|err| EngineError::Io(format!("failed to read {}: {err}", path.display())))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_bytes {
        return Err(EngineError::InvalidParams(format!(
            "file {} exceeded max size of {max_bytes} bytes during read",
            path.display()
        )));
    }
    Ok(bytes)
}

/// Loads, migrates (if legacy v1), and validates a project file from `path`.
///
/// # Errors
/// Returns [`EngineError`] if the file is missing, exceeds [`MAX_PROJECT_FILE_BYTES`],
/// contains invalid JSON, or violates project invariants.
pub fn load_project_file(path: &Path) -> Result<Project, EngineError> {
    let bytes = read_capped_bytes(path, MAX_PROJECT_FILE_BYTES)?;
    let _json: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|err| EngineError::InvalidParams(format!("invalid project JSON: {err}")))?;
    let (project, migrated_from) = Project::from_json_bytes(&bytes)?;
    if let Some(old_ver) = migrated_from {
        tracing::info!(
            path = %path.display(),
            from = old_ver,
            to = project.schema_version,
            "migrated legacy project file"
        );
    }
    Ok(project)
}

/// Saves `project` atomically to `path` (temp file in same directory, fsync, rename, dir fsync).
///
/// # Errors
/// Returns [`EngineError`] if serialization, directory creation, write, sync, or rename fails.
pub fn save_project_file(project: &Project, path: &Path) -> Result<(), EngineError> {
    project.validate()?;
    let payload = serde_json::to_vec_pretty(project)
        .map_err(|err| EngineError::Internal(format!("failed to serialize project: {err}")))?;
    write_bytes_atomic(&payload, path, "project")
}

/// Atomically writes `payload` followed by a trailing newline to `path`.
pub(crate) fn write_bytes_atomic(
    payload: &[u8],
    path: &Path,
    label: &str,
) -> Result<(), EngineError> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if !parent.exists() {
        fs::create_dir_all(parent).map_err(|err| {
            EngineError::Io(format!(
                "failed to create directory {}: {err}",
                parent.display()
            ))
        })?;
    }

    let (temp_path, mut file) = create_unique_temp_file(parent, path, label)?;
    let write_result = file
        .write_all(payload)
        .and_then(|()| file.write_all(b"\n"))
        .and_then(|()| file.sync_all());
    drop(file);
    if let Err(err) = write_result {
        let _ = fs::remove_file(&temp_path);
        return Err(EngineError::Io(format!(
            "failed to write temp file {}: {err}",
            temp_path.display()
        )));
    }

    if let Err(err) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(EngineError::Io(format!(
            "failed to replace {}: {err}",
            path.display()
        )));
    }

    sync_parent_dir(parent);
    Ok(())
}

fn create_unique_temp_file(
    parent: &Path,
    target: &Path,
    label: &str,
) -> Result<(PathBuf, File), EngineError> {
    let base = target.file_name().ok_or_else(|| {
        EngineError::InvalidParams(format!("{label} path must include a file name"))
    })?;
    let base_prefix = truncated_base_name(base, label);
    let pid = std::process::id();

    for _ in 0..MAX_TEMP_ATTEMPTS {
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut name = OsString::from(".");
        name.push(&base_prefix);
        name.push(format!(".{pid}.{seq}.kiri.tmp"));
        let candidate = parent.join(name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(EngineError::Io(format!(
                    "failed to create temp file {}: {err}",
                    candidate.display()
                )));
            }
        }
    }

    Err(EngineError::Io(
        "could not allocate a unique temporary file for atomic save".into(),
    ))
}

fn truncated_base_name(base: &std::ffi::OsStr, fallback: &str) -> OsString {
    match base.to_str() {
        Some(text) if text.len() > MAX_TEMP_BASE_BYTES => {
            let mut end = MAX_TEMP_BASE_BYTES;
            while end > 0 && !text.is_char_boundary(end) {
                end -= 1;
            }
            OsString::from(&text[..end])
        }
        Some(text) => OsString::from(text),
        // Preserve non-UTF-8 OS filenames by using a fixed safe ASCII prefix for the temp file.
        None => OsString::from(fallback),
    }
}

#[cfg(unix)]
fn sync_parent_dir(parent: &Path) {
    if let Ok(dir) = File::open(parent) {
        let _ = dir.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_parent_dir(_parent: &Path) {}
