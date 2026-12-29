//! Stateful headless engine coordinating `kiri-core`, `kiri-render`, command registry, and storage.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use kiri_core::{
    AccentColor, BatchResponse, BatchStep, BatchStepResult, CommandDescriptor, CommandResponse,
    DEFAULT_HEIGHT, DEFAULT_WIDTH, EditorTheme, FrameRate, HistorySnapshot, KeyBinding, LayoutNode,
    PROJECT_SCHEMA_VERSION, Project, ProjectId, ProjectSummary, Settings, ShortcutConflict,
    ThemeMode, Tick, UndoStack, default_keymap, find_conflicts, resolve_keymap,
};
use kiri_render::{FrameBuffer, render_empty_frame};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::EngineError;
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

/// Headless Kiri engine owning project state, settings, undo history, and command registry.
#[derive(Debug)]
pub struct Engine {
    registry: CommandRegistry,
    project: Option<Project>,
    project_path: Option<PathBuf>,
    undo: UndoStack,
    settings: Settings,
    settings_path: Option<PathBuf>,
    settings_warning: Option<String>,
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            registry: CommandRegistry::new(),
            project: None,
            project_path: None,
            undo: UndoStack::new(),
            settings: Settings::default(),
            settings_path: None,
            settings_warning: None,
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
    /// If the file is missing, defaults are used silently. If the file is corrupt or invalid,
    /// defaults are loaded without crashing and [`Self::settings_warning`] explains what happened.
    #[must_use]
    pub fn with_settings_path(path: PathBuf) -> Self {
        let outcome = load_settings_file(&path);
        Self {
            registry: CommandRegistry::new(),
            project: None,
            project_path: None,
            undo: UndoStack::new(),
            settings: outcome.settings,
            settings_path: Some(path),
            settings_warning: outcome.warning,
        }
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

    /// Returns a human-readable warning if loading settings fell back to defaults.
    #[must_use]
    pub fn settings_warning(&self) -> Option<&str> {
        self.settings_warning.as_deref()
    }

    /// Dismisses any pending settings load warning.
    pub fn clear_settings_warning(&mut self) {
        self.settings_warning = None;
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

            // Show commands that have a default shortcut, an override, or are directly interactive UI/edit actions.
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
        let id = ProjectId::parse(format!("proj-{seq}"))?;
        let project = Project::new(id, name, width, height, frame_rate)?;
        let summary = project.summary(false, false);
        self.undo.reset_to(
            "project.new",
            &format!("Create \"{}\"", project.name),
            project.clone(),
        );
        self.project = Some(project);
        self.project_path = None;
        Ok(summary)
    }

    /// Opens and validates a project file from disk, replacing the active project.
    ///
    /// # Errors
    /// Returns [`EngineError`] if loading or validation fails.
    pub fn open_project(&mut self, path: &Path) -> Result<ProjectSummary, EngineError> {
        let project = load_project_file(path)?;
        let summary = project.summary(false, false);
        self.undo.reset_to(
            "project.open",
            &format!("Open \"{}\"", project.name),
            project.clone(),
        );
        self.project = Some(project);
        self.project_path = Some(path.to_path_buf());
        Ok(summary)
    }

    /// Saves the active project atomically to `path`.
    ///
    /// # Errors
    /// Returns [`EngineError`] if no project is open or writing fails.
    pub fn save_project(&mut self, path: &Path) -> Result<ProjectSummary, EngineError> {
        let project = self.project.as_ref().ok_or(EngineError::NoProjectOpen)?;
        save_project_file(project, path)?;
        self.project_path = Some(path.to_path_buf());
        Ok(project.summary(self.undo.can_undo(), self.undo.can_redo()))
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
        self.undo.push(
            "project.rename",
            &format!("Rename to \"{}\"", updated.name),
            updated.clone(),
        );
        self.project = Some(updated);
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
            path: String,
        }
        let parsed: Params = parse_params(params)?;
        if parsed.path.trim().is_empty() {
            return Err(EngineError::InvalidParams("path cannot be empty".into()));
        }
        let summary = self.save_project(Path::new(&parsed.path))?;
        Ok(json!({ "path": parsed.path, "project": summary }))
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

        self.commit_settings(next)?;
        to_json_value(&self.settings)
    }

    pub(crate) fn dispatch_settings_reset(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        self.commit_settings(Settings::default())?;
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

fn parse_params<T: for<'de> Deserialize<'de>>(params: &Value) -> Result<T, EngineError> {
    T::deserialize(params).map_err(|err| EngineError::InvalidParams(err.to_string()))
}

fn ensure_no_extra_keys(params: &Value, allowed: &[&str]) -> Result<(), EngineError> {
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

fn to_json_value<T: Serialize>(value: &T) -> Result<Value, EngineError> {
    serde_json::to_value(value).map_err(|err| EngineError::Internal(err.to_string()))
}
