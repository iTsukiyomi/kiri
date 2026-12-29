//! Stable typed identifiers for Kiri objects.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

/// Maximum allowed length (in bytes) of an identifier.
pub const MAX_ID_LEN: usize = 64;

fn validate_id_value(raw: impl Into<String>) -> Result<String, CoreError> {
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
    Ok(value)
}

macro_rules! define_id {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(String);

        impl TryFrom<String> for $name {
            type Error = CoreError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::parse(value)
            }
        }

        impl From<$name> for String {
            fn from(id: $name) -> Self {
                id.0
            }
        }

        impl $name {
            /// Parses and validates an identifier.
            ///
            /// # Errors
            /// Returns [`CoreError::InvalidId`] if the ID is empty, too long, or contains
            /// characters outside ASCII alphanumerics, `-`, and `_`.
            pub fn parse(raw: impl Into<String>) -> Result<Self, CoreError> {
                validate_id_value(raw).map(Self)
            }

            /// Returns the identifier as a string slice.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_id!(ProjectId, "Stable identifier for a Kiri project.");
define_id!(SequenceId, "Stable identifier for a Kiri sequence.");
define_id!(TrackId, "Stable identifier for a Kiri track.");
define_id!(ClipId, "Stable identifier for a Kiri timeline clip.");
define_id!(MediaId, "Stable identifier for a Kiri media item.");
define_id!(BinId, "Stable identifier for a Kiri media bin.");

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_ids() {
        let id = ProjectId::parse("proj_01-abc").unwrap();
        assert_eq!(id.as_str(), "proj_01-abc");
        assert_eq!(id.to_string(), "proj_01-abc");
        assert_eq!(SequenceId::parse("seq-1").unwrap().as_str(), "seq-1");
        assert_eq!(TrackId::parse("trk-v1").unwrap().as_str(), "trk-v1");
        assert_eq!(ClipId::parse("clip-1").unwrap().as_str(), "clip-1");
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
