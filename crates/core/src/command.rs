//! Command descriptors, response envelopes, stable error codes, and undo history.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::project::Project;

/// Default cap on undo stack depth to bound memory usage.
pub const DEFAULT_MAX_UNDO_DEPTH: usize = 100;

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

/// Self-describing metadata for a registered Kiri command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandDescriptor {
    pub id: String,
    pub title: String,
    pub description: String,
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

/// Bounded undo/redo stack storing immutable project snapshots.
#[derive(Debug, Clone)]
pub struct UndoStack {
    max_depth: usize,
    past: VecDeque<Project>,
    future: Vec<Project>,
}

impl UndoStack {
    /// Creates an undo stack with the given maximum depth.
    #[must_use]
    pub fn new(max_depth: usize) -> Self {
        Self {
            max_depth,
            past: VecDeque::new(),
            future: Vec::new(),
        }
    }

    /// Records the pre-edit snapshot and clears redo history.
    pub fn record(&mut self, before: Project) {
        if self.max_depth == 0 {
            return;
        }
        if self.past.len() >= self.max_depth {
            self.past.pop_front();
        }
        self.past.push_back(before);
        self.future.clear();
    }

    /// Pops the previous snapshot, pushing `current` onto redo history.
    pub fn undo(&mut self, current: Project) -> Option<Project> {
        let previous = self.past.pop_back()?;
        self.future.push(current);
        Some(previous)
    }

    /// Pops the next snapshot from redo history, pushing `current` onto undo history.
    pub fn redo(&mut self, current: Project) -> Option<Project> {
        let next = self.future.pop()?;
        if self.max_depth > 0 && self.past.len() >= self.max_depth {
            self.past.pop_front();
        }
        self.past.push_back(current);
        Some(next)
    }

    /// Returns whether an undo operation is available.
    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    /// Returns whether a redo operation is available.
    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Clears all undo and redo entries.
    pub fn clear(&mut self) {
        self.past.clear();
        self.future.clear();
    }
}

impl Default for UndoStack {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_UNDO_DEPTH)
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
    fn undo_redo_roundtrip_and_clears_redo_on_new_edit() {
        let mut stack = UndoStack::new(10);
        let p0 = project_named("v0");
        let p1 = p0.with_name("v1").unwrap();
        let p2 = p1.with_name("v2").unwrap();

        stack.record(p0.clone());
        stack.record(p1.clone());
        assert!(stack.can_undo());
        assert!(!stack.can_redo());

        let back1 = stack.undo(p2.clone()).unwrap();
        assert_eq!(back1.name, "v1");
        assert!(stack.can_redo());

        let fwd = stack.redo(back1.clone()).unwrap();
        assert_eq!(fwd.name, "v2");

        let back2 = stack.undo(fwd).unwrap();
        stack.record(back2);
        assert!(!stack.can_redo());
    }

    #[test]
    fn undo_stack_respects_max_depth() {
        let mut stack = UndoStack::new(2);
        stack.record(project_named("a"));
        stack.record(project_named("b"));
        stack.record(project_named("c"));

        let r1 = stack.undo(project_named("d")).unwrap();
        assert_eq!(r1.name, "c");
        let r2 = stack.undo(r1).unwrap();
        assert_eq!(r2.name, "b");
        assert!(stack.undo(r2).is_none());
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
