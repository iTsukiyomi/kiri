//! Rolling versioned autosaves and durable JSONL crash-recovery journals.

use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use kiri_core::Project;
use serde::{Deserialize, Serialize};

use crate::error::EngineError;
use crate::storage::write_bytes_atomic;

/// Subdirectory under the engine data dir storing rolling autosave snapshots.
pub const AUTOSAVE_DIR_NAME: &str = "autosave";

/// Subdirectory under the engine data dir storing crash-recovery journals.
pub const JOURNAL_DIR_NAME: &str = "journal";

/// Maximum journal file size read during recovery (32 MiB).
pub const MAX_JOURNAL_FILE_BYTES: u64 = 32 * 1024 * 1024;

/// Returns current UNIX epoch time in milliseconds (never panics on clock skew).
#[must_use]
pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Metadata for one rolling autosave snapshot file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutosaveVersion {
    pub project_id: String,
    pub path: String,
    pub filename: String,
    pub timestamp_ms: u64,
    pub revision: u64,
    pub byte_len: u64,
}

/// One append-only JSONL entry inside a project's crash-recovery journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub command_id: String,
    pub label: String,
    pub revision: u64,
    pub project_path: Option<String>,
    pub project: Project,
}

/// Summary of an unrecovered dirty journal detected on startup or via `recovery.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryCandidate {
    pub project_id: String,
    pub project_name: String,
    pub project_path: Option<String>,
    pub revision: u64,
    pub entry_count: usize,
    pub last_timestamp_ms: u64,
    pub last_command_id: String,
}

/// Directory storing rolling autosave files for `project_id`.
#[must_use]
pub fn autosave_dir(data_dir: &Path, project_id: &str) -> PathBuf {
    data_dir.join(AUTOSAVE_DIR_NAME).join(project_id)
}

/// Path to the append-only recovery journal file for `project_id`.
#[must_use]
pub fn journal_file_path(data_dir: &Path, project_id: &str) -> PathBuf {
    data_dir
        .join(JOURNAL_DIR_NAME)
        .join(format!("{project_id}.jsonl"))
}

/// Writes an atomic rolling autosave snapshot and prunes older snapshots above `keep_count`.
///
/// # Errors
/// Returns [`EngineError`] if serialization, directory creation, write, or pruning fails.
pub fn write_autosave(
    data_dir: &Path,
    project: &Project,
    keep_count: u32,
    timestamp_ms: u64,
) -> Result<AutosaveVersion, EngineError> {
    project.validate()?;
    let dir = autosave_dir(data_dir, project.id.as_str());
    let filename = format!("{timestamp_ms:013}-rev{:06}.kiri", project.revision);
    let path = dir.join(&filename);
    let payload = serde_json::to_vec_pretty(project)
        .map_err(|err| EngineError::Internal(format!("failed to serialize autosave: {err}")))?;
    write_bytes_atomic(&payload, &path, "autosave")?;
    let byte_len = u64::try_from(payload.len().saturating_add(1)).unwrap_or(u64::MAX);

    prune_autosaves(&dir, keep_count.max(1) as usize);

    Ok(AutosaveVersion {
        project_id: project.id.as_str().to_owned(),
        path: path.display().to_string(),
        filename,
        timestamp_ms,
        revision: project.revision,
        byte_len,
    })
}

/// Lists rolling autosave versions for `project_id`, newest first.
#[must_use]
pub fn list_autosaves(data_dir: &Path, project_id: &str) -> Vec<AutosaveVersion> {
    let dir = autosave_dir(data_dir, project_id);
    let Ok(read_dir) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut versions = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("kiri") {
            continue;
        }
        let Some(filename) = path.file_name().and_then(|f| f.to_str()).map(str::to_owned) else {
            continue;
        };
        let Some((timestamp_ms, revision)) = parse_autosave_filename(&filename) else {
            continue;
        };
        let byte_len = entry.metadata().map_or(0, |m| m.len());
        versions.push(AutosaveVersion {
            project_id: project_id.to_owned(),
            path: path.display().to_string(),
            filename,
            timestamp_ms,
            revision,
            byte_len,
        });
    }
    versions.sort_by(|a, b| {
        b.timestamp_ms
            .cmp(&a.timestamp_ms)
            .then(b.revision.cmp(&a.revision))
            .then(b.filename.cmp(&a.filename))
    });
    versions
}

fn parse_autosave_filename(name: &str) -> Option<(u64, u64)> {
    let stem = name.strip_suffix(".kiri")?;
    let (ts_part, rev_part) = stem.split_once("-rev")?;
    let ts = ts_part.parse::<u64>().ok()?;
    let rev = rev_part.parse::<u64>().ok()?;
    Some((ts, rev))
}

fn prune_autosaves(dir: &Path, keep_count: usize) {
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(String, PathBuf)> = read_dir
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension().and_then(|ext| ext.to_str()) != Some("kiri") {
                return None;
            }
            let name = p.file_name()?.to_str()?.to_owned();
            let _ = parse_autosave_filename(&name)?;
            Some((name, p))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, old_path) in files.into_iter().skip(keep_count) {
        let _ = fs::remove_file(old_path);
    }
}

/// Appends one durable JSONL recovery entry and calls `sync_all()` immediately.
///
/// # Errors
/// Returns [`EngineError`] if directory creation, serialization, write, or sync fails.
pub fn append_journal_entry(data_dir: &Path, entry: &JournalEntry) -> Result<(), EngineError> {
    let path = journal_file_path(data_dir, entry.project.id.as_str());
    let Some(parent) = path.parent() else {
        return Err(EngineError::Internal("invalid journal path".into()));
    };
    if !parent.exists() {
        fs::create_dir_all(parent).map_err(|err| {
            EngineError::Io(format!(
                "failed to create journal dir {}: {err}",
                parent.display()
            ))
        })?;
    }
    let mut line = serde_json::to_vec(entry).map_err(|err| {
        EngineError::Internal(format!("failed to serialize journal entry: {err}"))
    })?;
    line.push(b'\n');

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|err| {
            EngineError::Io(format!("failed to open journal {}: {err}", path.display()))
        })?;
    file.write_all(&line)
        .and_then(|()| file.sync_all())
        .map_err(|err| {
            EngineError::Io(format!("failed to flush journal {}: {err}", path.display()))
        })?;
    Ok(())
}

/// Reads all valid entries from a project's recovery journal, safely skipping a torn trailing line.
///
/// # Errors
/// Returns [`EngineError`] if the file is missing, oversized, or unreadable.
pub fn read_journal_entries(
    data_dir: &Path,
    project_id: &str,
) -> Result<Vec<JournalEntry>, EngineError> {
    let path = journal_file_path(data_dir, project_id);
    let file = File::open(&path).map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            EngineError::ProjectNotFound(format!("no recovery journal for project '{project_id}'"))
        } else {
            EngineError::Io(format!("failed to open journal {}: {err}", path.display()))
        }
    })?;
    let meta = file.metadata().map_err(|err| {
        EngineError::Io(format!("failed to stat journal {}: {err}", path.display()))
    })?;
    if meta.len() > MAX_JOURNAL_FILE_BYTES {
        return Err(EngineError::InvalidParams(format!(
            "journal {} exceeds max size of {MAX_JOURNAL_FILE_BYTES} bytes",
            path.display()
        )));
    }

    let reader = BufReader::new(file);
    let mut entries = Vec::new();
    for line_res in reader.lines() {
        let Ok(line) = line_res else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match serde_json::from_str::<JournalEntry>(trimmed) {
            Ok(entry) if entry.project.validate().is_ok() => entries.push(entry),
            // Tolerate a truncated/torn line left by a hard kill mid-write.
            Ok(_) | Err(_) => continue,
        }
    }
    Ok(entries)
}

/// Deletes a project's crash-recovery journal (called on clean save or clean close).
pub fn clear_journal(data_dir: &Path, project_id: &str) {
    let path = journal_file_path(data_dir, project_id);
    let _ = fs::remove_file(path);
}

/// Lists all valid unrecovered journals inside `<data_dir>/journal/`.
#[must_use]
pub fn list_recovery_candidates(data_dir: &Path) -> Vec<RecoveryCandidate> {
    let dir = data_dir.join(JOURNAL_DIR_NAME);
    let Ok(read_dir) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in read_dir.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("jsonl") {
            continue;
        }
        let Some(project_id) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(entries) = read_journal_entries(data_dir, project_id) else {
            continue;
        };
        let Some(last) = entries.last() else {
            continue;
        };
        out.push(RecoveryCandidate {
            project_id: last.project.id.as_str().to_owned(),
            project_name: last.project.name.clone(),
            project_path: last.project_path.clone(),
            revision: last.revision,
            entry_count: entries.len(),
            last_timestamp_ms: last.timestamp_ms,
            last_command_id: last.command_id.clone(),
        });
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.last_timestamp_ms));
    out
}
