//! Error types for `kiri-core`.

use thiserror::Error;

/// Errors produced when validating or manipulating core model types.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    /// A rational frame rate has a zero numerator or denominator.
    #[error("invalid frame rate {num}/{den}: numerator and denominator must be greater than zero")]
    InvalidFrameRate { num: u32, den: u32 },

    /// Integer tick arithmetic overflowed or underflowed.
    #[error("time calculation overflowed")]
    TimeOverflow,

    /// Negative ticks are not allowed where a non-negative position is required.
    #[error("negative tick {0} is not allowed")]
    NegativeTick(i64),

    /// A project or object identifier is invalid.
    #[error("invalid identifier: {0}")]
    InvalidId(String),

    /// A project name is empty or exceeds the maximum allowed length.
    #[error("invalid project name: {0}")]
    InvalidProjectName(String),

    /// A video frame dimension is zero or exceeds the maximum allowed bound.
    #[error("invalid dimensions {width}x{height}: each side must be in 1..={max}")]
    InvalidDimensions { width: u32, height: u32, max: u32 },

    /// The project schema version is not supported by this build.
    #[error("unsupported project schema version {found} (max supported: {supported})")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },

    /// The project revision counter overflowed.
    #[error("project revision overflowed")]
    RevisionOverflow,

    /// An accent colour string is not a valid `#RRGGBB` hex value.
    #[error("invalid accent colour '{0}': expected #RRGGBB hex format")]
    InvalidAccentColor(String),

    /// Application settings failed validation.
    #[error("invalid settings: {0}")]
    InvalidSettings(String),

    /// A workspace panel layout failed validation.
    #[error("invalid layout: {0}")]
    InvalidLayout(String),

    /// A keyboard shortcut string or override map failed validation.
    #[error("invalid shortcut: {0}")]
    InvalidShortcut(String),

    /// A sequence, track, or clip violated model invariants.
    #[error("invalid project model: {0}")]
    InvalidProjectModel(String),
}
