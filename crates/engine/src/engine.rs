//! Stateful headless engine coordinating `kiri-core`, `kiri-render`, and storage.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use kiri_core::{
    AccentColor, BatchResponse, BatchStep, BatchStepResult, CommandDescriptor, CommandResponse,
    DEFAULT_HEIGHT, DEFAULT_WIDTH, EditorTheme, FrameRate, LayoutNode, PROJECT_SCHEMA_VERSION,
    Project, ProjectId, ProjectSummary, Settings, ThemeMode, Tick, UndoStack,
};
use kiri_render::{FrameBuffer, render_empty_frame};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::command_descriptors;
use crate::error::EngineError;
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

/// Headless Kiri engine owning project state, settings, undo history, and command dispatch.
#[derive(Debug, Default)]
pub struct Engine {
    project: Option<Project>,
    project_path: Option<PathBuf>,
    undo: UndoStack,
    settings: Settings,
    settings_path: Option<PathBuf>,
    settings_warning: Option<String>,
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
            project: None,
            project_path: None,
            undo: UndoStack::default(),
            settings: outcome.settings,
            settings_path: Some(path),
            settings_warning: outcome.warning,
        }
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
        command_descriptors()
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

    /// Creates a new empty project and resets undo history.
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
        self.project = Some(project);
        self.project_path = None;
        self.undo.clear();
        Ok(summary)
    }

    /// Opens and validates a project file from disk, replacing the active project.
    ///
    /// # Errors
    /// Returns [`EngineError`] if loading or validation fails.
    pub fn open_project(&mut self, path: &Path) -> Result<ProjectSummary, EngineError> {
        let project = load_project_file(path)?;
        let summary = project.summary(false, false);
        self.project = Some(project);
        self.project_path = Some(path.to_path_buf());
        self.undo.clear();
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

    /// Executes a registered command by ID with JSON parameters.
    ///
    /// # Errors
    /// Returns [`EngineError`] on unknown command, invalid parameters, or runtime failure.
    pub fn execute(&mut self, command_id: &str, params: &Value) -> Result<Value, EngineError> {
        match command_id {
            "app.info" => {
                ensure_no_extra_keys(params, &[])?;
                to_json_value(&Self::app_info())
            }
            "project.new" => self.cmd_project_new(params),
            "project.info" => {
                ensure_no_extra_keys(params, &[])?;
                to_json_value(&self.project_summary()?)
            }
            "project.rename" => self.cmd_project_rename(params),
            "project.undo" => {
                ensure_no_extra_keys(params, &[])?;
                self.cmd_project_undo()
            }
            "project.redo" => {
                ensure_no_extra_keys(params, &[])?;
                self.cmd_project_redo()
            }
            "project.open" => self.cmd_project_open(params),
            "project.save" => self.cmd_project_save(params),
            "frame.render" => self.cmd_frame_render(params),
            "settings.get" => {
                ensure_no_extra_keys(params, &[])?;
                to_json_value(&self.settings)
            }
            "settings.set" => self.cmd_settings_set(params),
            "settings.reset" => {
                ensure_no_extra_keys(params, &[])?;
                self.cmd_settings_reset()
            }
            "layout.get" => {
                ensure_no_extra_keys(params, &[])?;
                to_json_value(&self.settings.layout)
            }
            "layout.set" => self.cmd_layout_set(params),
            "layout.reset" => {
                ensure_no_extra_keys(params, &[])?;
                self.cmd_layout_reset()
            }
            other => Err(EngineError::UnknownCommand(other.to_owned())),
        }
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

    fn cmd_project_new(&mut self, params: &Value) -> Result<Value, EngineError> {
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

    fn cmd_project_rename(&mut self, params: &Value) -> Result<Value, EngineError> {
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
        self.undo.record(current.clone());
        self.project = Some(updated);
        to_json_value(&self.project_summary()?)
    }

    fn cmd_project_undo(&mut self) -> Result<Value, EngineError> {
        if self.project.is_none() {
            return Err(EngineError::NoProjectOpen);
        }
        let applied = if self.undo.can_undo() {
            let Some(current) = self.project.clone() else {
                return Err(EngineError::NoProjectOpen);
            };
            match self.undo.undo(current) {
                Some(previous) => {
                    self.project = Some(previous);
                    true
                }
                None => false,
            }
        } else {
            false
        };
        let summary = self.project_summary()?;
        Ok(json!({ "applied": applied, "project": summary }))
    }

    fn cmd_project_redo(&mut self) -> Result<Value, EngineError> {
        if self.project.is_none() {
            return Err(EngineError::NoProjectOpen);
        }
        let applied = if self.undo.can_redo() {
            let Some(current) = self.project.clone() else {
                return Err(EngineError::NoProjectOpen);
            };
            match self.undo.redo(current) {
                Some(next) => {
                    self.project = Some(next);
                    true
                }
                None => false,
            }
        } else {
            false
        };
        let summary = self.project_summary()?;
        Ok(json!({ "applied": applied, "project": summary }))
    }

    fn cmd_project_open(&mut self, params: &Value) -> Result<Value, EngineError> {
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

    fn cmd_project_save(&mut self, params: &Value) -> Result<Value, EngineError> {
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

    fn cmd_frame_render(&self, params: &Value) -> Result<Value, EngineError> {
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

    fn cmd_settings_set(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            theme: Option<ThemeMode>,
            editor_theme: Option<EditorTheme>,
            accent_color: Option<String>,
            ui_scale: Option<f32>,
            layout: Option<LayoutNode>,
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

        self.commit_settings(next)?;
        to_json_value(&self.settings)
    }

    fn cmd_settings_reset(&mut self) -> Result<Value, EngineError> {
        self.commit_settings(Settings::default())?;
        to_json_value(&self.settings)
    }

    fn cmd_layout_set(&mut self, params: &Value) -> Result<Value, EngineError> {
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

    fn cmd_layout_reset(&mut self) -> Result<Value, EngineError> {
        let next = self.settings.with_layout(LayoutNode::default_workspace())?;
        self.commit_settings(next)?;
        to_json_value(&self.settings.layout)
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
