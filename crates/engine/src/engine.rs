//! Stateful headless engine coordinating `kiri-core`, `kiri-render`, command registry,
//! rolling autosave, crash-recovery journals, and atomic storage.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use kiri_core::{
    AccentColor, BatchResponse, BatchStep, BatchStepResult, Clip, ClipId, CommandDescriptor,
    CommandResponse, DEFAULT_HEIGHT, DEFAULT_WIDTH, EditorTheme, FrameRate, HistorySnapshot,
    KeyBinding, LayoutNode, MediaId, PROJECT_SCHEMA_VERSION, PlaybackResolution, Project,
    ProjectId, ProjectSummary, Sequence, SequenceId, Settings, ShortcutConflict, ThemeMode, Tick,
    Track, TrackId, TrackKind, UndoStack, default_keymap, find_conflicts, resolve_keymap,
};
use kiri_media::{FrameCache, FrameIndex, ThumbnailCache};
use kiri_render::{FrameBuffer, render_empty_frame};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::EngineError;
use crate::recovery::{
    AutosaveVersion, JournalEntry, RecoveryCandidate, append_journal_entry, clear_journal,
    list_autosaves, list_recovery_candidates, now_epoch_ms, read_journal_entries, write_autosave,
};
use crate::registry::CommandRegistry;
use crate::settings_storage::{load_settings_file, save_settings_file};
use crate::storage::{load_project_file, save_project_file};

/// Application display name.
pub const APP_NAME: &str = "Kiri";

/// Application version from crate metadata.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// SPDX licence identifier.
pub const APP_LICENSE: &str = "GPL-3.0-or-later";

/// Short application description shown in About / `app.info`.
pub const APP_DESCRIPTION: &str = "Free, offline, lightweight video editor built in Rust.";

static NEXT_PROJECT_SEQ: AtomicU64 = AtomicU64::new(1);

/// Application metadata returned by `app.info`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub license: String,
    pub schema_version: u32,
    pub description: String,
}

/// Summary metadata of a headlessly rendered frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameRenderSummary {
    pub width: u32,
    pub height: u32,
    pub tick: i64,
    pub layer_count: usize,
    pub byte_len: usize,
    pub checksum_fnv1a: String,
}

impl FrameRenderSummary {
    /// Builds a JSON-friendly summary from a rendered [`FrameBuffer`].
    #[must_use]
    pub fn from_buffer(buffer: &FrameBuffer) -> Self {
        Self {
            width: buffer.width,
            height: buffer.height,
            tick: buffer.tick.raw(),
            layer_count: buffer.layer_count,
            byte_len: buffer.byte_len(),
            checksum_fnv1a: format!("{:016x}", buffer.checksum_fnv1a()),
        }
    }
}

/// Effective keyboard shortcut entry returned by `shortcuts.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutEntry {
    pub command_id: String,
    pub title: String,
    pub category: String,
    pub default_binding: Option<String>,
    pub binding: Option<String>,
    pub is_overridden: bool,
    pub conflicts_with: Vec<String>,
}

/// Full effective shortcut table and active conflict report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortcutsSnapshot {
    pub shortcuts: Vec<ShortcutEntry>,
    pub conflicts: Vec<ShortcutConflict>,
}

/// Headless Kiri engine owning project state, settings, undo history, registry, and recovery.
#[derive(Debug)]
pub struct Engine {
    registry: CommandRegistry,
    project: Option<Project>,
    project_path: Option<PathBuf>,
    project_dirty: bool,
    undo: UndoStack,
    settings: Settings,
    settings_path: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    settings_warning: Option<String>,
    journal_seq: u64,
    last_autosave_ms: u64,
    pub(crate) next_media_seq: u64,
    pub(crate) next_bin_seq: u64,
    thumb_cache: Arc<Mutex<ThumbnailCache>>,
    pub(crate) viewer: crate::viewer::ViewerState,
    pub(crate) frame_index: Option<FrameIndex>,
    frame_cache: Arc<Mutex<FrameCache>>,
}

impl Default for Engine {
    fn default() -> Self {
        let settings = Settings::default();
        let max_bytes = u64::from(settings.thumbnail_cache_mb).saturating_mul(1024 * 1024);
        Self {
            registry: CommandRegistry::new(),
            project: None,
            project_path: None,
            project_dirty: false,
            undo: UndoStack::new(),
            settings,
            settings_path: None,
            data_dir: None,
            settings_warning: None,
            journal_seq: 0,
            last_autosave_ms: 0,
            next_media_seq: 1,
            next_bin_seq: 1,
            thumb_cache: Arc::new(Mutex::new(ThumbnailCache::new(None, max_bytes))),
            viewer: crate::viewer::ViewerState::default(),
            frame_index: None,
            frame_cache: Arc::new(Mutex::new(FrameCache::default())),
        }
    }
}

impl Engine {
    /// Creates an empty headless engine with no open project and in-memory default settings.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a headless engine backed by a versioned settings file at `path`.
    ///
    /// Autosave snapshots and crash-recovery journals default to the parent directory of `path`.
    #[must_use]
    pub fn with_settings_path(path: PathBuf) -> Self {
        let outcome = load_settings_file(&path);
        let data_dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf);
        let cache_dir = data_dir.as_ref().map(|d| d.join("thumbnails"));
        let max_bytes = u64::from(outcome.settings.thumbnail_cache_mb).saturating_mul(1024 * 1024);
        Self {
            registry: CommandRegistry::new(),
            project: None,
            project_path: None,
            project_dirty: false,
            undo: UndoStack::new(),
            settings: outcome.settings,
            settings_path: Some(path),
            data_dir,
            settings_warning: outcome.warning,
            journal_seq: 0,
            last_autosave_ms: 0,
            next_media_seq: 1,
            next_bin_seq: 1,
            thumb_cache: Arc::new(Mutex::new(ThumbnailCache::new(cache_dir, max_bytes))),
            viewer: crate::viewer::ViewerState::default(),
            frame_index: None,
            frame_cache: Arc::new(Mutex::new(FrameCache::default())),
        }
    }

    /// Returns the shared bounded decoded frame cache backing both CLI and UI playback.
    #[must_use]
    pub fn frame_cache(&self) -> Arc<Mutex<FrameCache>> {
        Arc::clone(&self.frame_cache)
    }

    /// Overrides the directory used for rolling autosave files, recovery journals, and thumbnails.
    #[must_use]
    pub fn with_data_dir(mut self, dir: PathBuf) -> Self {
        let cache_dir = Some(dir.join("thumbnails"));
        let max_bytes = u64::from(self.settings.thumbnail_cache_mb).saturating_mul(1024 * 1024);
        self.thumb_cache = Arc::new(Mutex::new(ThumbnailCache::new(cache_dir, max_bytes)));
        self.data_dir = Some(dir);
        self
    }

    /// Returns the shared bounded thumbnail cache backing both CLI and UI workers.
    #[must_use]
    pub fn thumbnail_cache(&self) -> Arc<Mutex<ThumbnailCache>> {
        Arc::clone(&self.thumb_cache)
    }

    /// Returns a reference to the command registry.
    #[must_use]
    pub const fn registry(&self) -> &CommandRegistry {
        &self.registry
    }

    /// Returns the active application settings.
    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Returns the configured settings file path, if any.
    #[must_use]
    pub fn settings_path(&self) -> Option<&Path> {
        self.settings_path.as_deref()
    }

    /// Returns the configured data directory for autosaves and recovery journals.
    #[must_use]
    pub fn data_dir(&self) -> Option<&Path> {
        self.data_dir.as_deref()
    }

    /// Returns a human-readable warning if loading settings fell back to defaults.
    #[must_use]
    pub fn settings_warning(&self) -> Option<&str> {
        self.settings_warning.as_deref()
    }

    /// Dismisses any pending settings load warning.
    pub fn clear_settings_warning(&mut self) {
        self.settings_warning = None;
    }

    /// Returns whether the open project has unsaved edits since creation, open, or last save.
    #[must_use]
    pub const fn is_project_dirty(&self) -> bool {
        self.project_dirty
    }

    /// Atomically persists current settings to `path`.
    ///
    /// # Errors
    /// Returns [`EngineError`] if validation or writing fails.
    pub fn save_settings(&self, path: &Path) -> Result<(), EngineError> {
        save_settings_file(&self.settings, path)
    }

    /// Returns static application metadata used by both CLI and UI `About`.
    #[must_use]
    pub fn app_info() -> AppInfo {
        AppInfo {
            name: APP_NAME.to_owned(),
            version: APP_VERSION.to_owned(),
            license: APP_LICENSE.to_owned(),
            schema_version: PROJECT_SCHEMA_VERSION,
            description: APP_DESCRIPTION.to_owned(),
        }
    }

    /// Lists all registered commands and their JSON schemas.
    #[must_use]
    pub fn list_commands(&self) -> Vec<CommandDescriptor> {
        self.registry.list()
    }

    /// Returns the current undo/redo history snapshot.
    #[must_use]
    pub fn history_snapshot(&self) -> HistorySnapshot {
        self.undo.snapshot()
    }

    /// Returns unrecovered crash-recovery candidates discovered in the data directory.
    #[must_use]
    pub fn recovery_candidates(&self) -> Vec<RecoveryCandidate> {
        self.data_dir
            .as_deref()
            .map_or_else(Vec::new, list_recovery_candidates)
    }

    /// Returns the resolved effective shortcut map (`command_id -> KeyBinding`).
    #[must_use]
    pub fn effective_keymap(&self) -> BTreeMap<String, KeyBinding> {
        resolve_keymap(&self.settings.shortcuts)
    }

    /// Computes the full shortcut table (defaults, effective bindings, overrides, and conflicts).
    #[must_use]
    pub fn shortcuts_snapshot(&self) -> ShortcutsSnapshot {
        let defaults = default_keymap();
        let effective = resolve_keymap(&self.settings.shortcuts);
        let conflicts = find_conflicts(&effective);

        let mut conflict_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for conflict in &conflicts {
            for cmd_id in &conflict.command_ids {
                let others: Vec<String> = conflict
                    .command_ids
                    .iter()
                    .filter(|other| *other != cmd_id)
                    .cloned()
                    .collect();
                conflict_map.insert(cmd_id.clone(), others);
            }
        }

        let mut shortcuts = Vec::new();
        for desc in self.registry.list() {
            let default_binding = defaults.get(&desc.id).map(KeyBinding::canonical_string);
            let binding = effective.get(&desc.id).map(KeyBinding::canonical_string);
            let is_overridden = self.settings.shortcuts.contains_key(&desc.id);
            let conflicts_with = conflict_map.remove(&desc.id).unwrap_or_default();

            if default_binding.is_some()
                || is_overridden
                || desc.id == "ui.history"
                || desc.id == "project.rename"
            {
                shortcuts.push(ShortcutEntry {
                    command_id: desc.id,
                    title: desc.title,
                    category: desc.category,
                    default_binding,
                    binding,
                    is_overridden,
                    conflicts_with,
                });
            }
        }

        ShortcutsSnapshot {
            shortcuts,
            conflicts,
        }
    }

    /// Returns the currently open project, if any.
    #[must_use]
    pub fn project(&self) -> Option<&Project> {
        self.project.as_ref()
    }

    /// Returns the file path associated with the active project, if any.
    #[must_use]
    pub fn project_path(&self) -> Option<&Path> {
        self.project_path.as_deref()
    }

    /// Returns a summary of the active project.
    ///
    /// # Errors
    /// Returns [`EngineError::NoProjectOpen`] if no project is open.
    pub fn project_summary(&self) -> Result<ProjectSummary, EngineError> {
        let project = self.project.as_ref().ok_or(EngineError::NoProjectOpen)?;
        Ok(project.summary(self.undo.can_undo(), self.undo.can_redo()))
    }

    /// Creates a new empty project and resets undo history to its initial state.
    ///
    /// # Errors
    /// Returns [`EngineError`] if any project parameter is invalid.
    pub fn new_project(
        &mut self,
        name: &str,
        width: u32,
        height: u32,
        frame_rate: FrameRate,
    ) -> Result<ProjectSummary, EngineError> {
        let seq = NEXT_PROJECT_SEQ.fetch_add(1, Ordering::Relaxed);
        let suffix = now_epoch_ms();
        let id = ProjectId::parse(format!("proj-{suffix}-{seq}"))?;
        let project = Project::new(id, name, width, height, frame_rate)?;
        let summary = project.summary(false, false);
        let label = format!("Create \"{}\"", project.name);
        self.undo.reset_to("project.new", &label, project.clone());
        self.project = Some(project);
        self.project_path = None;
        self.project_dirty = false;
        self.journal_seq = 0;
        self.last_autosave_ms = now_epoch_ms();
        Ok(summary)
    }

    /// Opens, migrates (if legacy v1), and validates a project file from disk.
    ///
    /// # Errors
    /// Returns [`EngineError`] if loading or validation fails.
    pub fn open_project(&mut self, path: &Path) -> Result<ProjectSummary, EngineError> {
        let mut project = load_project_file(path)?;
        // Refresh offline flags immediately on open so moved/deleted media is clearly surfaced.
        let statuses: Vec<(MediaId, bool)> = project
            .media
            .iter()
            .map(|m| (m.id.clone(), crate::media_ops::is_media_offline(m)))
            .collect();
        let _ = project.apply_offline_statuses(&statuses);
        let summary = project.summary(false, false);
        let label = format!("Open \"{}\"", project.name);
        self.undo.reset_to("project.open", &label, project.clone());
        self.project = Some(project);
        self.project_path = Some(path.to_path_buf());
        self.project_dirty = false;
        self.journal_seq = 0;
        self.last_autosave_ms = now_epoch_ms();
        self.record_recent_project(path);
        Ok(summary)
    }

    /// Saves the active project atomically to `path`, records recent, and clears its recovery journal.
    ///
    /// # Errors
    /// Returns [`EngineError`] if no project is open or writing fails.
    pub fn save_project(&mut self, path: &Path) -> Result<ProjectSummary, EngineError> {
        let project = self.project.as_ref().ok_or(EngineError::NoProjectOpen)?;
        save_project_file(project, path)?;
        let id = project.id.as_str().to_owned();
        let summary = project.summary(self.undo.can_undo(), self.undo.can_redo());
        self.project_path = Some(path.to_path_buf());
        self.project_dirty = false;
        self.journal_seq = 0;
        self.last_autosave_ms = now_epoch_ms();
        self.clear_active_journal(&id);
        self.record_recent_project(path);
        Ok(summary)
    }

    /// Closes the active project cleanly and clears its crash-recovery journal.
    pub fn close_project(&mut self) -> bool {
        let Some(project) = self.project.take() else {
            return false;
        };
        self.clear_active_journal(project.id.as_str());
        self.project_path = None;
        self.project_dirty = false;
        self.journal_seq = 0;
        self.undo.clear();
        self.clear_viewer();
        true
    }

    /// Marks a graceful window shutdown by clearing the active recovery journal.
    pub fn mark_clean_close(&mut self) {
        if let Some(project) = &self.project {
            let id = project.id.as_str().to_owned();
            self.clear_active_journal(&id);
        }
    }

    /// Runs a rolling autosave snapshot if the interval has elapsed and unsaved edits exist.
    pub fn tick_autosave(&mut self, now_ms: u64) -> Option<AutosaveVersion> {
        let interval_secs = self.settings.autosave_interval_secs;
        if interval_secs == 0 || !self.project_dirty {
            return None;
        }
        let interval_ms = u64::from(interval_secs).saturating_mul(1000);
        if now_ms.saturating_sub(self.last_autosave_ms) < interval_ms {
            return None;
        }
        let data_dir = self.data_dir.as_deref()?;
        let project = self.project.as_ref()?;
        match write_autosave(
            data_dir,
            project,
            self.settings.autosave_versions_to_keep,
            now_ms,
        ) {
            Ok(version) => {
                self.last_autosave_ms = now_ms;
                Some(version)
            }
            Err(err) => {
                tracing::warn!(error = %err, "autosave failed");
                self.last_autosave_ms = now_ms;
                None
            }
        }
    }

    /// Renders a single frame headlessly using the shared `kiri-render` path.
    ///
    /// # Errors
    /// Returns [`EngineError`] if no project is open or rendering fails.
    pub fn render_frame(&self, tick: Tick) -> Result<FrameBuffer, EngineError> {
        let project = self.project.as_ref().ok_or(EngineError::NoProjectOpen)?;
        Ok(render_empty_frame(project, tick)?)
    }

    /// Executes a registered command by ID with JSON parameters via [`CommandRegistry`].
    ///
    /// # Errors
    /// Returns [`EngineError`] on unknown command, UI-only command, invalid params, or runtime failure.
    pub fn execute(&mut self, command_id: &str, params: &Value) -> Result<Value, EngineError> {
        let registry = self.registry.clone();
        registry.dispatch(self, command_id, params)
    }

    /// Executes a command and wraps the result in a structured [`CommandResponse`].
    #[must_use]
    pub fn execute_envelope(&mut self, command_id: &str, params: &Value) -> CommandResponse {
        match self.execute(command_id, params) {
            Ok(data) => CommandResponse::success(command_id, data),
            Err(err) => CommandResponse::failure(command_id, err.to_command_error()),
        }
    }

    /// Executes a sequence of commands in order, stopping on the first error.
    #[must_use]
    pub fn execute_batch(&mut self, steps: &[BatchStep]) -> BatchResponse {
        let mut results = Vec::with_capacity(steps.len());
        let mut completed_steps = 0_usize;

        for (index, step) in steps.iter().enumerate() {
            match self.execute(&step.command, &step.params) {
                Ok(data) => {
                    completed_steps += 1;
                    results.push(BatchStepResult {
                        index,
                        command: step.command.clone(),
                        ok: true,
                        data: Some(data),
                        error: None,
                    });
                }
                Err(err) => {
                    results.push(BatchStepResult {
                        index,
                        command: step.command.clone(),
                        ok: false,
                        data: None,
                        error: Some(err.to_command_error()),
                    });
                    return BatchResponse {
                        ok: false,
                        total_steps: steps.len(),
                        completed_steps,
                        failed_step: Some(index),
                        results,
                    };
                }
            }
        }

        BatchResponse {
            ok: true,
            total_steps: steps.len(),
            completed_steps,
            failed_step: None,
            results,
        }
    }

    pub(crate) fn apply_project_edit_public(
        &mut self,
        command_id: &str,
        label: String,
        updated: Project,
    ) {
        self.apply_project_edit(command_id, label, updated);
    }

    pub(crate) fn apply_offline_statuses_internal(&mut self, statuses: &[(MediaId, bool)]) {
        if let Some(project) = self.project.as_mut() {
            let _ = project.apply_offline_statuses(statuses);
        }
    }

    fn apply_project_edit(&mut self, command_id: &str, label: String, updated: Project) {
        self.undo.push(command_id, &label, updated.clone());
        self.project = Some(updated);
        self.project_dirty = true;
        self.record_journal(command_id, &label);
    }

    fn record_journal(&mut self, command_id: &str, label: &str) {
        let Some(data_dir) = self.data_dir.as_deref() else {
            return;
        };
        let Some(project) = &self.project else {
            return;
        };
        self.journal_seq = self.journal_seq.saturating_add(1);
        let entry = JournalEntry {
            seq: self.journal_seq,
            timestamp_ms: now_epoch_ms(),
            command_id: command_id.to_owned(),
            label: label.to_owned(),
            revision: project.revision,
            project_path: self.project_path.as_ref().map(|p| p.display().to_string()),
            project: project.clone(),
        };
        if let Err(err) = append_journal_entry(data_dir, &entry) {
            tracing::warn!(error = %err, "failed to append crash-recovery journal entry");
        }
    }

    fn clear_active_journal(&self, project_id: &str) {
        if let Some(data_dir) = self.data_dir.as_deref() {
            clear_journal(data_dir, project_id);
        }
    }

    fn record_recent_project(&mut self, path: &Path) {
        let path_str = path.display().to_string();
        let next = self.settings.with_recent_project_pushed(&path_str);
        if let Err(err) = self.commit_settings(next) {
            tracing::warn!(error = %err, "failed to persist recent projects list");
        }
    }

    pub(crate) fn dispatch_app_info(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        to_json_value(&Self::app_info())
    }

    pub(crate) fn dispatch_project_new(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            name: String,
            #[serde(default = "default_width")]
            width: u32,
            #[serde(default = "default_height")]
            height: u32,
            #[serde(default = "default_fps_num")]
            fps_num: u32,
            #[serde(default = "default_fps_den")]
            fps_den: u32,
        }
        let parsed: Params = parse_params(params)?;
        let rate = FrameRate::new(parsed.fps_num, parsed.fps_den)?;
        let summary = self.new_project(&parsed.name, parsed.width, parsed.height, rate)?;
        to_json_value(&summary)
    }

    pub(crate) fn dispatch_project_info(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        to_json_value(&self.project_summary()?)
    }

    pub(crate) fn dispatch_project_rename(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            name: String,
        }
        let parsed: Params = parse_params(params)?;
        let current = self.project.as_ref().ok_or(EngineError::NoProjectOpen)?;
        if parsed.name.trim() == current.name {
            return to_json_value(&self.project_summary()?);
        }
        let updated = current.with_name(&parsed.name)?;
        let label = format!("Rename to \"{}\"", updated.name);
        self.apply_project_edit("project.rename", label, updated);
        to_json_value(&self.project_summary()?)
    }

    pub(crate) fn dispatch_project_undo(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        if self.project.is_none() {
            return Err(EngineError::NoProjectOpen);
        }
        let applied = match self.undo.undo() {
            Some(previous) => {
                self.project = Some(previous);
                self.project_dirty = true;
                self.record_journal("project.undo", "Undo");
                true
            }
            None => false,
        };
        let summary = self.project_summary()?;
        Ok(json!({ "applied": applied, "project": summary }))
    }

    pub(crate) fn dispatch_project_redo(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        if self.project.is_none() {
            return Err(EngineError::NoProjectOpen);
        }
        let applied = match self.undo.redo() {
            Some(next) => {
                self.project = Some(next);
                self.project_dirty = true;
                self.record_journal("project.redo", "Redo");
                true
            }
            None => false,
        };
        let summary = self.project_summary()?;
        Ok(json!({ "applied": applied, "project": summary }))
    }

    pub(crate) fn dispatch_project_open(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            path: String,
        }
        let parsed: Params = parse_params(params)?;
        if parsed.path.trim().is_empty() {
            return Err(EngineError::InvalidParams("path cannot be empty".into()));
        }
        let summary = self.open_project(Path::new(&parsed.path))?;
        to_json_value(&summary)
    }

    pub(crate) fn dispatch_project_save(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            path: Option<String>,
        }
        let parsed: Params = parse_params(params)?;
        let target = match parsed.path {
            Some(p) if !p.trim().is_empty() => PathBuf::from(p),
            Some(_) => return Err(EngineError::InvalidParams("path cannot be empty".into())),
            None => self.project_path.clone().ok_or_else(|| {
                EngineError::InvalidParams("no save path set; provide 'path' or use Save As".into())
            })?,
        };
        let summary = self.save_project(&target)?;
        Ok(json!({ "path": target.display().to_string(), "project": summary }))
    }

    pub(crate) fn dispatch_project_save_as(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            path: String,
        }
        let parsed: Params = parse_params(params)?;
        if parsed.path.trim().is_empty() {
            return Err(EngineError::InvalidParams("path cannot be empty".into()));
        }
        let target = PathBuf::from(&parsed.path);
        let summary = self.save_project(&target)?;
        Ok(json!({ "path": parsed.path, "project": summary }))
    }

    pub(crate) fn dispatch_project_close(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        let closed = self.close_project();
        Ok(json!({ "closed": closed }))
    }

    pub(crate) fn dispatch_sequence_add(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            name: String,
            width: Option<u32>,
            height: Option<u32>,
            fps_num: Option<u32>,
            fps_den: Option<u32>,
        }
        let parsed: Params = parse_params(params)?;
        let current = self.project.as_ref().ok_or(EngineError::NoProjectOpen)?;
        let width = parsed.width.unwrap_or(current.width);
        let height = parsed.height.unwrap_or(current.height);
        let rate = match (parsed.fps_num, parsed.fps_den) {
            (Some(n), Some(d)) => FrameRate::new(n, d)?,
            (Some(n), None) => FrameRate::new(n, 1)?,
            (None, _) => current.frame_rate,
        };
        let next_num = current.sequences.len().saturating_add(1);
        let seq_id = SequenceId::parse(format!("seq-{next_num}"))?;
        let seq = Sequence::new(seq_id.clone(), &parsed.name, width, height, rate)?;
        let label = format!("Add sequence \"{}\"", seq.name);
        let updated = current.with_added_sequence(seq)?;
        self.apply_project_edit("sequence.add", label, updated);
        Ok(json!({ "sequence_id": seq_id.as_str(), "project": self.project_summary()? }))
    }

    pub(crate) fn dispatch_track_add(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            sequence_id: Option<String>,
            name: String,
            kind: TrackKind,
        }
        let parsed: Params = parse_params(params)?;
        let current = self.project.as_ref().ok_or(EngineError::NoProjectOpen)?;
        let seq_id = parsed.sequence_id.map(SequenceId::parse).transpose()?;
        let target_seq_id = seq_id
            .as_ref()
            .or(current.active_sequence_id.as_ref())
            .ok_or_else(|| {
                EngineError::InvalidParams("project has no active sequence".to_owned())
            })?;
        let seq = current
            .sequences
            .iter()
            .find(|s| &s.id == target_seq_id)
            .ok_or_else(|| {
                EngineError::InvalidParams(format!("sequence '{target_seq_id}' not found"))
            })?;
        let next_num = seq.tracks.len().saturating_add(1);
        let track_id = TrackId::parse(format!("{}-trk-{next_num}", seq.id.as_str()))?;
        let track = Track::new(track_id.clone(), &parsed.name, parsed.kind)?;
        let label = format!("Add track \"{}\"", track.name);
        let updated = current.with_added_track(seq_id.as_ref(), track)?;
        self.apply_project_edit("track.add", label, updated);
        Ok(json!({ "track_id": track_id.as_str(), "project": self.project_summary()? }))
    }

    pub(crate) fn dispatch_clip_add(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            sequence_id: Option<String>,
            track_id: String,
            name: String,
            source_id: String,
            start_ticks: i64,
            duration_ticks: i64,
            #[serde(default)]
            source_in_ticks: i64,
        }
        let parsed: Params = parse_params(params)?;
        let current = self.project.as_ref().ok_or(EngineError::NoProjectOpen)?;
        let seq_id = parsed.sequence_id.map(SequenceId::parse).transpose()?;
        let track_id = TrackId::parse(&parsed.track_id)?;
        let next_num = current.clip_count().saturating_add(1);
        let clip_id = ClipId::parse(format!("clip-{next_num}"))?;
        let clip = Clip::new(
            clip_id.clone(),
            &parsed.name,
            &parsed.source_id,
            Tick::from_raw(parsed.start_ticks),
            Tick::from_raw(parsed.duration_ticks),
            Tick::from_raw(parsed.source_in_ticks),
        )?;
        let label = format!("Add clip \"{}\"", clip.name);
        let updated = current.with_added_clip(seq_id.as_ref(), &track_id, clip)?;
        self.apply_project_edit("clip.add", label, updated);
        Ok(json!({ "clip_id": clip_id.as_str(), "project": self.project_summary()? }))
    }

    pub(crate) fn dispatch_clip_remove(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            sequence_id: Option<String>,
            track_id: String,
            clip_id: String,
        }
        let parsed: Params = parse_params(params)?;
        let current = self.project.as_ref().ok_or(EngineError::NoProjectOpen)?;
        let seq_id = parsed.sequence_id.map(SequenceId::parse).transpose()?;
        let track_id = TrackId::parse(&parsed.track_id)?;
        let clip_id = ClipId::parse(&parsed.clip_id)?;
        let updated = current.with_removed_clip(seq_id.as_ref(), &track_id, &clip_id)?;
        let label = format!("Remove clip \"{}\"", clip_id.as_str());
        self.apply_project_edit("clip.remove", label, updated);
        to_json_value(&self.project_summary()?)
    }

    pub(crate) fn dispatch_recent_list(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        Ok(json!({ "recent_projects": self.settings.recent_projects }))
    }

    pub(crate) fn dispatch_recent_clear(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        let next = self.settings.with_recent_projects_cleared();
        self.commit_settings(next)?;
        Ok(json!({ "recent_projects": self.settings.recent_projects }))
    }

    pub(crate) fn dispatch_autosave_run(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        let project = self.project.as_ref().ok_or(EngineError::NoProjectOpen)?;
        let data_dir = self.data_dir.as_deref().ok_or_else(|| {
            EngineError::InvalidParams("no data directory configured for autosave".into())
        })?;
        let ts = now_epoch_ms();
        let version = write_autosave(
            data_dir,
            project,
            self.settings.autosave_versions_to_keep,
            ts,
        )?;
        self.last_autosave_ms = ts;
        to_json_value(&version)
    }

    pub(crate) fn dispatch_autosave_list(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            project_id: Option<String>,
        }
        let parsed: Params = parse_params(params)?;
        let data_dir = self.data_dir.as_deref().ok_or_else(|| {
            EngineError::InvalidParams("no data directory configured for autosave".into())
        })?;
        let id = match parsed.project_id {
            Some(id) => id,
            None => self
                .project
                .as_ref()
                .ok_or(EngineError::NoProjectOpen)?
                .id
                .as_str()
                .to_owned(),
        };
        let versions = list_autosaves(data_dir, &id);
        Ok(json!({ "versions": versions }))
    }

    pub(crate) fn dispatch_recovery_list(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        let candidates = self.recovery_candidates();
        Ok(json!({ "candidates": candidates }))
    }

    pub(crate) fn dispatch_recovery_recover(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            project_id: String,
        }
        let parsed: Params = parse_params(params)?;
        let data_dir = self.data_dir.as_deref().ok_or_else(|| {
            EngineError::InvalidParams("no data directory configured for recovery".into())
        })?;
        let entries = read_journal_entries(data_dir, &parsed.project_id)?;
        let Some(last) = entries.last() else {
            return Err(EngineError::ProjectNotFound(format!(
                "no valid entries in recovery journal for '{}'",
                parsed.project_id
            )));
        };

        for (i, entry) in entries.iter().enumerate() {
            if i == 0 {
                self.undo
                    .reset_to(&entry.command_id, &entry.label, entry.project.clone());
            } else {
                self.undo
                    .push(&entry.command_id, &entry.label, entry.project.clone());
            }
        }
        self.project = Some(last.project.clone());
        self.project_path = last.project_path.as_ref().map(PathBuf::from);
        self.project_dirty = true;
        self.journal_seq = last.seq;
        self.last_autosave_ms = now_epoch_ms();
        Ok(json!({
            "project": self.project_summary()?,
            "recovered_entries": entries.len()
        }))
    }

    pub(crate) fn dispatch_recovery_discard(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            project_id: String,
        }
        let parsed: Params = parse_params(params)?;
        if let Some(data_dir) = self.data_dir.as_deref() {
            clear_journal(data_dir, &parsed.project_id);
            Ok(json!({ "discarded": true }))
        } else {
            Ok(json!({ "discarded": false }))
        }
    }

    pub(crate) fn dispatch_history_list(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        to_json_value(&self.undo.snapshot())
    }

    pub(crate) fn dispatch_history_jump(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            index: usize,
        }
        let parsed: Params = parse_params(params)?;
        if self.project.is_none() {
            return Err(EngineError::NoProjectOpen);
        }
        let Some(target) = self.undo.jump_to(parsed.index) else {
            let total = self.undo.snapshot().total_steps;
            return Err(EngineError::InvalidParams(format!(
                "history index {} is out of bounds for {total} entries",
                parsed.index
            )));
        };
        self.project = Some(target);
        self.project_dirty = true;
        self.record_journal("history.jump", &format!("Jump to state #{}", parsed.index));
        Ok(json!({
            "project": self.project_summary()?,
            "history": self.undo.snapshot()
        }))
    }

    pub(crate) fn dispatch_frame_render(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            #[serde(default)]
            tick: i64,
        }
        let parsed: Params = parse_params(params)?;
        let frame = self.render_frame(Tick::from_raw(parsed.tick))?;
        to_json_value(&FrameRenderSummary::from_buffer(&frame))
    }

    pub(crate) fn dispatch_settings_get(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        to_json_value(&self.settings)
    }

    pub(crate) fn dispatch_settings_set(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            theme: Option<ThemeMode>,
            editor_theme: Option<EditorTheme>,
            accent_color: Option<String>,
            ui_scale: Option<f32>,
            layout: Option<LayoutNode>,
            shortcuts: Option<BTreeMap<String, Option<String>>>,
            autosave_interval_secs: Option<u32>,
            autosave_versions_to_keep: Option<u32>,
            thumbnail_cache_mb: Option<u32>,
            playback_resolution: Option<PlaybackResolution>,
        }
        let parsed: Params = parse_params(params)?;
        let mut next = self.settings.clone();

        if let Some(theme) = parsed.theme {
            next = next.with_theme(theme);
        }
        if let Some(editor_theme) = parsed.editor_theme {
            next = next.with_editor_theme(editor_theme);
        }
        if let Some(accent_raw) = parsed.accent_color {
            let accent = AccentColor::parse(&accent_raw)?;
            next = next.with_accent_color(accent);
        }
        if let Some(ui_scale) = parsed.ui_scale {
            next = next.with_ui_scale(ui_scale)?;
        }
        if let Some(layout) = parsed.layout {
            next = next.with_layout(layout)?;
        }
        if let Some(shortcuts) = parsed.shortcuts {
            next = next.with_shortcuts(shortcuts)?;
        }
        if let Some(secs) = parsed.autosave_interval_secs {
            next = next.with_autosave_interval(secs)?;
        }
        if let Some(versions) = parsed.autosave_versions_to_keep {
            next = next.with_autosave_versions(versions)?;
        }
        if let Some(cache_mb) = parsed.thumbnail_cache_mb {
            next = next.with_thumbnail_cache_mb(cache_mb)?;
        }
        if let Some(res) = parsed.playback_resolution {
            next = next.with_playback_resolution(res);
        }

        self.commit_settings(next)?;
        let max_bytes = u64::from(self.settings.thumbnail_cache_mb).saturating_mul(1024 * 1024);
        if let Ok(mut guard) = self.thumb_cache.lock() {
            guard.set_max_disk_bytes(max_bytes);
        }
        to_json_value(&self.settings)
    }

    pub(crate) fn dispatch_settings_reset(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        self.commit_settings(Settings::default())?;
        let max_bytes = u64::from(self.settings.thumbnail_cache_mb).saturating_mul(1024 * 1024);
        if let Ok(mut guard) = self.thumb_cache.lock() {
            guard.set_max_disk_bytes(max_bytes);
        }
        to_json_value(&self.settings)
    }

    pub(crate) fn dispatch_layout_get(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        to_json_value(&self.settings.layout)
    }

    pub(crate) fn dispatch_layout_set(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            layout: LayoutNode,
        }
        let parsed: Params = parse_params(params)?;
        let next = self.settings.with_layout(parsed.layout)?;
        self.commit_settings(next)?;
        to_json_value(&self.settings.layout)
    }

    pub(crate) fn dispatch_layout_reset(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        let next = self.settings.with_layout(LayoutNode::default_workspace())?;
        self.commit_settings(next)?;
        to_json_value(&self.settings.layout)
    }

    pub(crate) fn dispatch_shortcuts_list(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        to_json_value(&self.shortcuts_snapshot())
    }

    pub(crate) fn dispatch_shortcuts_set(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            command_id: String,
            binding: Option<String>,
        }
        let parsed: Params = parse_params(params)?;
        if !self.registry.contains(&parsed.command_id) {
            return Err(EngineError::UnknownCommand(parsed.command_id));
        }

        let mut next_overrides = self.settings.shortcuts.clone();
        let defaults = default_keymap();
        match parsed.binding {
            None => {
                if defaults.contains_key(&parsed.command_id) {
                    next_overrides.insert(parsed.command_id, None);
                } else {
                    next_overrides.remove(&parsed.command_id);
                }
            }
            Some(raw) => {
                let normalized = KeyBinding::parse(&raw)?.canonical_string();
                let matches_default = defaults
                    .get(&parsed.command_id)
                    .is_some_and(|d| d.canonical_string() == normalized);
                if matches_default {
                    next_overrides.remove(&parsed.command_id);
                } else {
                    next_overrides.insert(parsed.command_id, Some(normalized));
                }
            }
        }

        let next = self.settings.with_shortcuts(next_overrides)?;
        self.commit_settings(next)?;
        to_json_value(&self.shortcuts_snapshot())
    }

    pub(crate) fn dispatch_shortcuts_reset(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            command_id: Option<String>,
        }
        let parsed: Params = parse_params(params)?;
        let mut next_overrides = self.settings.shortcuts.clone();
        match parsed.command_id {
            None => {
                next_overrides.clear();
            }
            Some(cmd_id) => {
                if !self.registry.contains(&cmd_id) {
                    return Err(EngineError::UnknownCommand(cmd_id));
                }
                next_overrides.remove(&cmd_id);
            }
        }
        let next = self.settings.with_shortcuts(next_overrides)?;
        self.commit_settings(next)?;
        to_json_value(&self.shortcuts_snapshot())
    }

    fn commit_settings(&mut self, next: Settings) -> Result<(), EngineError> {
        next.validate()?;
        if next == self.settings {
            self.settings_warning = None;
            return Ok(());
        }
        if let Some(path) = &self.settings_path {
            save_settings_file(&next, path)?;
        }
        self.settings = next;
        self.settings_warning = None;
        Ok(())
    }
}

const fn default_width() -> u32 {
    DEFAULT_WIDTH
}

const fn default_height() -> u32 {
    DEFAULT_HEIGHT
}

const fn default_fps_num() -> u32 {
    30
}

const fn default_fps_den() -> u32 {
    1
}

pub(crate) fn parse_params<T: for<'de> Deserialize<'de>>(params: &Value) -> Result<T, EngineError> {
    T::deserialize(params).map_err(|err| EngineError::InvalidParams(err.to_string()))
}

pub(crate) fn ensure_no_extra_keys(params: &Value, allowed: &[&str]) -> Result<(), EngineError> {
    let map = params
        .as_object()
        .ok_or_else(|| EngineError::InvalidParams("params must be a JSON object".into()))?;
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(EngineError::InvalidParams(format!(
                "unexpected parameter '{key}'"
            )));
        }
    }
    Ok(())
}

pub(crate) fn to_json_value<T: Serialize>(value: &T) -> Result<Value, EngineError> {
    serde_json::to_value(value).map_err(|err| EngineError::Internal(err.to_string()))
}
