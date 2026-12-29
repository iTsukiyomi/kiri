//! Command descriptors, response envelopes, stable error codes, and undo history.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::Project;

/// Stable machine-readable error codes returned by engine commands and `kiri-cli`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    /// Parameters failed JSON parsing or schema validation.
    InvalidParams,
    /// Domain invariants rejected the requested state transition.
    ValidationError,
    /// No command with the given ID is registered.
    UnknownCommand,
    /// The requested project file does not exist or no project is loaded.
    ProjectNotFound,
    /// Reading or writing a file failed.
    IoError,
    /// Headless rendering failed.
    RenderError,
    /// Media probing, decoding, or thumbnail generation failed.
    MediaError,
    /// Unexpected internal error.
    InternalError,
}

/// Structured command error payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandError {
    pub code: ErrorCode,
    pub message: String,
}

impl CommandError {
    /// Creates a new structured command error.
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// Declares whether a command runs headlessly or requires the native UI shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandScope {
    /// Works identically in `kiri-cli`, tests, and the desktop app.
    #[default]
    Headless,
    /// Requires a window/UI shell (e.g. opening a dialog or quitting the window).
    Ui,
}

/// Self-describing metadata for a registered Kiri command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandDescriptor {
    pub id: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub scope: CommandScope,
    pub undoable: bool,
    pub params_schema: Value,
    pub result_schema: Value,
}

/// Structured JSON envelope returned for every command invocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandResponse<T = Value> {
    pub ok: bool,
    pub command: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<CommandError>,
}

impl<T> CommandResponse<T> {
    /// Builds a successful command response.
    #[must_use]
    pub fn success(command: impl Into<String>, data: T) -> Self {
        Self {
            ok: true,
            command: command.into(),
            data: Some(data),
            error: None,
        }
    }

    /// Builds a failed command response.
    #[must_use]
    pub fn failure(command: impl Into<String>, error: CommandError) -> Self {
        Self {
            ok: false,
            command: command.into(),
            data: None,
            error: Some(error),
        }
    }
}

/// One step in a `kiri-cli batch` command list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchStep {
    pub command: String,
    #[serde(default = "default_params")]
    pub params: Value,
}

fn default_params() -> Value {
    Value::Object(serde_json::Map::new())
}

/// Result of executing one step in a batch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchStepResult {
    pub index: usize,
    pub command: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<CommandError>,
}

/// Aggregate response returned by `kiri-cli batch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchResponse {
    pub ok: bool,
    pub total_steps: usize,
    pub completed_steps: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failed_step: Option<usize>,
    pub results: Vec<BatchStepResult>,
}

/// Public metadata for one entry inside the undo/redo history timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub index: usize,
    pub command_id: String,
    pub label: String,
    pub revision: u64,
}

/// Serializable snapshot of the full undo/redo history stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistorySnapshot {
    pub entries: Vec<HistoryEntry>,
    pub cursor: usize,
    pub total_steps: usize,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Debug, Clone)]
struct UndoRecord {
    command_id: String,
    label: String,
    snapshot: Project,
}

/// Unlimited undo/redo timeline storing immutable project snapshots and labeled steps.
///
/// Entry `0` represents the base project state (`Initial state` / `Opened project`).
/// `cursor` points to the currently active entry in `0..entries.len()`.
#[derive(Debug, Clone, Default)]
pub struct UndoStack {
    entries: Vec<UndoRecord>,
    cursor: usize,
}

impl UndoStack {
    /// Creates an empty unlimited undo/redo timeline.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
            cursor: 0,
        }
    }

    /// Initializes the history timeline with the base project state.
    pub fn reset_to(&mut self, command_id: &str, label: &str, initial: Project) {
        self.entries.clear();
        self.entries.push(UndoRecord {
            command_id: command_id.to_owned(),
            label: label.to_owned(),
            snapshot: initial,
        });
        self.cursor = 0;
    }

    /// Records a newly applied project state, discarding any redo branch past `cursor`.
    pub fn push(&mut self, command_id: &str, label: &str, after: Project) {
        if self.entries.is_empty() {
            self.reset_to(command_id, label, after);
            return;
        }
        self.entries.truncate(self.cursor + 1);
        self.entries.push(UndoRecord {
            command_id: command_id.to_owned(),
            label: label.to_owned(),
            snapshot: after,
        });
        self.cursor = self.entries.len() - 1;
    }

    /// Steps backward one entry if possible and returns that state's snapshot.
    pub fn undo(&mut self) -> Option<Project> {
        if self.cursor == 0 || self.entries.is_empty() {
            return None;
        }
        self.cursor -= 1;
        self.entries.get(self.cursor).map(|r| r.snapshot.clone())
    }

    /// Steps forward one entry if possible and returns that state's snapshot.
    pub fn redo(&mut self) -> Option<Project> {
        if self.cursor + 1 >= self.entries.len() {
            return None;
        }
        self.cursor += 1;
        self.entries.get(self.cursor).map(|r| r.snapshot.clone())
    }

    /// Jumps directly to `index` in `0..entries.len()` and returns that snapshot.
    #[must_use]
    pub fn jump_to(&mut self, index: usize) -> Option<Project> {
        let record = self.entries.get(index)?;
        self.cursor = index;
        Some(record.snapshot.clone())
    }

    /// Returns a serializable description of every history entry and the active cursor.
    #[must_use]
    pub fn snapshot(&self) -> HistorySnapshot {
        let entries = self
            .entries
            .iter()
            .enumerate()
            .map(|(index, record)| HistoryEntry {
                index,
                command_id: record.command_id.clone(),
                label: record.label.clone(),
                revision: record.snapshot.revision,
            })
            .collect::<Vec<_>>();
        let total_steps = entries.len();
        HistorySnapshot {
            entries,
            cursor: self.cursor,
            total_steps,
            can_undo: self.can_undo(),
            can_redo: self.can_redo(),
        }
    }

    /// Returns whether an undo operation is available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        self.cursor > 0 && !self.entries.is_empty()
    }

    /// Returns whether a redo operation is available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.entries.is_empty() && self.cursor + 1 < self.entries.len()
    }

    /// Clears all recorded history.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.cursor = 0;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::id::ProjectId;
    use crate::time::FrameRate;

    fn project_named(name: &str) -> Project {
        Project::new(
            ProjectId::parse("proj-1").unwrap(),
            name,
            1920,
            1080,
            FrameRate::FPS_30,
        )
        .unwrap()
    }

    #[test]
    fn undo_redo_jump_and_branch_discard_work() {
        let mut stack = UndoStack::new();
        let p0 = project_named("v0");
        let p1 = p0.with_name("v1").unwrap();
        let p2 = p1.with_name("v2").unwrap();

        stack.reset_to("project.new", "New Project", p0);
        stack.push("project.rename", "Rename to v1", p1);
        stack.push("project.rename", "Rename to v2", p2);
        assert!(stack.can_undo());
        assert!(!stack.can_redo());

        let back1 = stack.undo().unwrap();
        assert_eq!(back1.name, "v1");
        assert!(stack.can_redo());

        let fwd = stack.redo().unwrap();
        assert_eq!(fwd.name, "v2");

        let jumped = stack.jump_to(0).unwrap();
        assert_eq!(jumped.name, "v0");
        assert!(!stack.can_undo());
        assert!(stack.can_redo());

        let p3 = jumped.with_name("v3").unwrap();
        stack.push("project.rename", "Rename to v3", p3);
        assert!(!stack.can_redo());
        let snap = stack.snapshot();
        assert_eq!(snap.total_steps, 2);
        assert_eq!(snap.cursor, 1);
        assert_eq!(snap.entries[1].label, "Rename to v3");
    }

    #[test]
    fn undo_stack_is_unlimited_past_old_cap() {
        let mut stack = UndoStack::new();
        let mut current = project_named("step-0");
        stack.reset_to("project.new", "New Project", current.clone());
        for i in 1..=250 {
            current = current.with_name(&format!("step-{i}")).unwrap();
            stack.push("project.rename", &format!("Rename {i}"), current.clone());
        }
        assert_eq!(stack.snapshot().total_steps, 251);
        for expected in (0..250).rev() {
            let prev = stack.undo().unwrap();
            assert_eq!(prev.name, format!("step-{expected}"));
        }
        assert!(stack.undo().is_none());
    }

    #[test]
    fn error_code_serializes_screaming_snake_case() {
        let json = serde_json::to_string(&ErrorCode::InvalidParams).unwrap();
        assert_eq!(json, "\"INVALID_PARAMS\"");
    }

    #[test]
    fn batch_step_rejects_unknown_fields() {
        let bad = r#"{"command":"app.info","param":{}}"#;
        assert!(serde_json::from_str::<BatchStep>(bad).is_err());
    }
}
