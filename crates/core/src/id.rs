//! Stable typed identifiers for Kiri objects.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Maximum allowed length (in bytes) of an identifier.
pub const MAX_ID_LEN: usize = 64;

/// Stable identifier for a Kiri project.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ProjectId(String);

impl TryFrom<String> for ProjectId {
    type Error = CoreError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl From<ProjectId> for String {
    fn from(id: ProjectId) -> Self {
        id.0
    }
}

impl ProjectId {
    /// Parses and validates a project identifier.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidId`] if the ID is empty, too long, or contains
    /// characters outside ASCII alphanumerics, `-`, and `_`.
    pub fn parse(raw: impl Into<String>) -> Result<Self, CoreError> {
        let value = raw.into();
        if value.is_empty() {
            return Err(CoreError::InvalidId("identifier cannot be empty".into()));
        }
        if value.len() > MAX_ID_LEN {
            return Err(CoreError::InvalidId(format!(
                "identifier length {} exceeds max {MAX_ID_LEN}",
                value.len()
            )));
        }
        if !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(CoreError::InvalidId(
                "identifier may only contain ASCII letters, digits, '-', or '_'".into(),
            ));
        }
        Ok(Self(value))
    }

    /// Returns the identifier as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_project_id() {
        let id = ProjectId::parse("proj_01-abc").unwrap();
        assert_eq!(id.as_str(), "proj_01-abc");
        assert_eq!(id.to_string(), "proj_01-abc");
    }

    #[test]
    fn rejects_empty_or_invalid_chars() {
        assert!(matches!(ProjectId::parse(""), Err(CoreError::InvalidId(_))));
        assert!(matches!(
            ProjectId::parse("bad id!"),
            Err(CoreError::InvalidId(_))
        ));
        assert!(matches!(
            ProjectId::parse("a".repeat(MAX_ID_LEN + 1)),
            Err(CoreError::InvalidId(_))
        ));
        assert!(serde_json::from_str::<ProjectId>(r#""""#).is_err());
        assert!(serde_json::from_str::<ProjectId>(r#""bad id!""#).is_err());
    }
}
