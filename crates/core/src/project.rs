//! Non-destructive Kiri project model.

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::id::ProjectId;
use crate::time::FrameRate;

/// Current serialized project schema version.
pub const PROJECT_SCHEMA_VERSION: u32 = 1;

/// Default project width in pixels.
pub const DEFAULT_WIDTH: u32 = 1920;

/// Default project height in pixels.
pub const DEFAULT_HEIGHT: u32 = 1080;

/// Maximum supported frame dimension in either axis.
pub const MAX_DIMENSION: u32 = 16_384;

/// Maximum allowed project name length in UTF-8 bytes.
pub const MAX_PROJECT_NAME_LEN: usize = 128;

/// Immutable-friendly Kiri project model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Schema version for forward-compatible loading.
    pub schema_version: u32,
    /// Stable project identifier.
    pub id: ProjectId,
    /// Display name of the project.
    pub name: String,
    /// Sequence width in pixels.
    pub width: u32,
    /// Sequence height in pixels.
    pub height: u32,
    /// Sequence frame rate (rational).
    pub frame_rate: FrameRate,
    /// Monotonically increasing edit revision counter.
    pub revision: u64,
}

impl Project {
    /// Creates a new validated empty project.
    ///
    /// # Errors
    /// Returns [`CoreError`] if the name, dimensions, or frame rate are invalid.
    pub fn new(
        id: ProjectId,
        name: &str,
        width: u32,
        height: u32,
        frame_rate: FrameRate,
    ) -> Result<Self, CoreError> {
        let project = Self {
            schema_version: PROJECT_SCHEMA_VERSION,
            id,
            name: validate_name(name)?,
            width,
            height,
            frame_rate,
            revision: 0,
        };
        project.validate()?;
        Ok(project)
    }

    /// Validates all invariants on a project (including data loaded from disk).
    ///
    /// # Errors
    /// Returns [`CoreError`] if any field violates safety or model invariants.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.schema_version == 0 || self.schema_version > PROJECT_SCHEMA_VERSION {
            return Err(CoreError::UnsupportedSchemaVersion {
                found: self.schema_version,
                supported: PROJECT_SCHEMA_VERSION,
            });
        }
        ProjectId::parse(self.id.as_str())?;
        let _ = validate_name(&self.name)?;
        if self.width == 0
            || self.height == 0
            || self.width > MAX_DIMENSION
            || self.height > MAX_DIMENSION
        {
            return Err(CoreError::InvalidDimensions {
                width: self.width,
                height: self.height,
                max: MAX_DIMENSION,
            });
        }
        self.frame_rate.validate()?;
        Ok(())
    }

    /// Returns a new copy of this project with an updated name and incremented revision.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidProjectName`] or [`CoreError::RevisionOverflow`].
    pub fn with_name(&self, name: &str) -> Result<Self, CoreError> {
        let validated = validate_name(name)?;
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        Ok(Self {
            schema_version: self.schema_version,
            id: self.id.clone(),
            name: validated,
            width: self.width,
            height: self.height,
            frame_rate: self.frame_rate,
            revision: next_revision,
        })
    }

    /// Builds a lightweight JSON-friendly summary of the project.
    #[must_use]
    pub fn summary(&self, can_undo: bool, can_redo: bool) -> ProjectSummary {
        ProjectSummary {
            schema_version: self.schema_version,
            id: self.id.clone(),
            name: self.name.clone(),
            width: self.width,
            height: self.height,
            frame_rate: self.frame_rate,
            revision: self.revision,
            can_undo,
            can_redo,
        }
    }
}

/// Summary view of a project returned by engine queries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSummary {
    pub schema_version: u32,
    pub id: ProjectId,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub frame_rate: FrameRate,
    pub revision: u64,
    pub can_undo: bool,
    pub can_redo: bool,
}

fn validate_name(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidProjectName(
            "project name cannot be empty".into(),
        ));
    }
    if trimmed.len() > MAX_PROJECT_NAME_LEN {
        return Err(CoreError::InvalidProjectName(format!(
            "project name length {} exceeds max {MAX_PROJECT_NAME_LEN}",
            trimmed.len()
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CoreError::InvalidProjectName(
            "project name cannot contain control characters".into(),
        ));
    }
    Ok(trimmed.to_owned())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn sample_project() -> Project {
        Project::new(
            ProjectId::parse("proj-1").unwrap(),
            "Untitled",
            DEFAULT_WIDTH,
            DEFAULT_HEIGHT,
            FrameRate::FPS_30,
        )
        .unwrap()
    }

    #[test]
    fn creates_and_renames_immutably() {
        let original = sample_project();
        let renamed = original.with_name("  My Edit  ").unwrap();

        assert_eq!(original.name, "Untitled");
        assert_eq!(original.revision, 0);
        assert_eq!(renamed.name, "My Edit");
        assert_eq!(renamed.revision, 1);
    }

    #[test]
    fn rejects_empty_control_or_oversized_name() {
        let project = sample_project();
        assert!(matches!(
            project.with_name("   "),
            Err(CoreError::InvalidProjectName(_))
        ));
        assert!(matches!(
            project.with_name("bad\nname"),
            Err(CoreError::InvalidProjectName(_))
        ));
        assert!(matches!(
            project.with_name(&"x".repeat(MAX_PROJECT_NAME_LEN + 1)),
            Err(CoreError::InvalidProjectName(_))
        ));
    }

    #[test]
    fn rejects_invalid_dimensions_and_schema_version() {
        let id = ProjectId::parse("proj-1").unwrap();
        assert!(matches!(
            Project::new(id.clone(), "Ok", 0, 1080, FrameRate::FPS_30),
            Err(CoreError::InvalidDimensions { .. })
        ));
        assert!(matches!(
            Project::new(id, "Ok", MAX_DIMENSION + 1, 1080, FrameRate::FPS_30),
            Err(CoreError::InvalidDimensions { .. })
        ));

        let mut bad_schema = sample_project();
        bad_schema.schema_version = PROJECT_SCHEMA_VERSION + 1;
        assert!(matches!(
            bad_schema.validate(),
            Err(CoreError::UnsupportedSchemaVersion { .. })
        ));
    }
}
