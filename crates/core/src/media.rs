//! Non-destructive media library model: items, bins, colour labels, metadata, and sorting.

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::id::{BinId, MediaId};
use crate::time::{FrameRate, Tick};

/// Maximum number of media items allowed in a single project.
pub const MAX_MEDIA_ITEMS_PER_PROJECT: usize = 50_000;

/// Maximum number of bins (folders) allowed in a single project.
pub const MAX_BINS_PER_PROJECT: usize = 1_000;

/// Maximum allowed UTF-8 byte length for a media item path or sequence pattern.
pub const MAX_MEDIA_PATH_LEN: usize = 4_096;

/// Maximum allowed UTF-8 byte length for a media or bin display name.
pub const MAX_MEDIA_NAME_LEN: usize = 256;

/// Default duration for imported still images in seconds (`5 s`).
pub const DEFAULT_STILL_DURATION_SECS: i64 = 5;

/// Broad media asset type stored in the project library.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Audio,
    Image,
    ImageSequence,
}

impl MediaKind {
    /// Human-readable short label for UI badges and lists.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Audio => "Audio",
            Self::Image => "Image",
            Self::ImageSequence => "Sequence",
        }
    }
}

/// Curated Kiri studio colour labels matching Kiri's original accent palette.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum MediaLabel {
    #[default]
    None,
    Teal,
    Cobalt,
    Amber,
    Rose,
    Iris,
    Sage,
}

impl MediaLabel {
    /// All labels in display order.
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::Teal,
        Self::Cobalt,
        Self::Amber,
        Self::Rose,
        Self::Iris,
        Self::Sage,
    ];

    /// Human-readable label name.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Teal => "Teal",
            Self::Cobalt => "Cobalt",
            Self::Amber => "Amber",
            Self::Rose => "Rose",
            Self::Iris => "Iris",
            Self::Sage => "Sage",
        }
    }

    /// Optional RGB colour swatch used consistently in UI and filtering.
    #[must_use]
    pub const fn rgb(self) -> Option<(u8, u8, u8)> {
        match self {
            Self::None => None,
            Self::Teal => Some((53, 181, 176)),
            Self::Cobalt => Some((90, 146, 232)),
            Self::Amber => Some((224, 166, 72)),
            Self::Rose => Some((218, 108, 128)),
            Self::Iris => Some((148, 126, 224)),
            Self::Sage => Some((114, 184, 134)),
        }
    }
}

/// Sort key for media library listings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaSortField {
    #[default]
    Name,
    DateAdded,
    Duration,
    Kind,
    Label,
    Resolution,
    FrameRate,
    FileSize,
}

impl MediaSortField {
    /// All sort fields in menu display order.
    pub const ALL: [Self; 8] = [
        Self::Name,
        Self::DateAdded,
        Self::Duration,
        Self::Kind,
        Self::Label,
        Self::Resolution,
        Self::FrameRate,
        Self::FileSize,
    ];

    /// Human-readable label for sort dropdowns.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::DateAdded => "Date added",
            Self::Duration => "Duration",
            Self::Kind => "Type",
            Self::Label => "Label",
            Self::Resolution => "Resolution",
            Self::FrameRate => "Frame rate",
            Self::FileSize => "File size",
        }
    }
}

/// Sort direction for library listings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    #[default]
    Asc,
    Desc,
}

/// Display layout mode for the Media library panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaViewMode {
    List,
    #[default]
    Grid,
}

/// Video YCbCr colour matrix standard used for accurate RGB conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorMatrix {
    /// ITU-R BT.601 (standard definition).
    Bt601,
    /// ITU-R BT.709 (high definition default).
    #[default]
    Bt709,
    /// ITU-R BT.2020 (UHD / HDR).
    Bt2020,
}

impl ColorMatrix {
    /// Concise display badge label.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Bt601 => "BT.601",
            Self::Bt709 => "BT.709",
            Self::Bt2020 => "BT.2020",
        }
    }

    /// Shader uniform ID (`0` = BT.601, `1` = BT.709, `2` = BT.2020).
    #[must_use]
    pub const fn uniform_id(self) -> u32 {
        match self {
            Self::Bt601 => 0,
            Self::Bt709 => 1,
            Self::Bt2020 => 2,
        }
    }
}

/// Video sample value range (limited/TV studio swing vs full/PC swing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorRange {
    /// Studio / TV range (`Y: 16..235`, `Cb/Cr: 16..240`).
    #[default]
    Limited,
    /// Full / PC range (`0..255`).
    Full,
}

impl ColorRange {
    /// Concise badge suffix.
    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Limited => "TV",
            Self::Full => "PC",
        }
    }

    /// Shader uniform ID (`0` = Limited/TV, `1` = Full/PC).
    #[must_use]
    pub const fn uniform_id(self) -> u32 {
        match self {
            Self::Limited => 0,
            Self::Full => 1,
        }
    }
}

/// Playback decode resolution divisor setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaybackResolution {
    #[default]
    Full,
    Half,
    Quarter,
}

impl PlaybackResolution {
    /// All supported resolutions in display order.
    pub const ALL: [Self; 3] = [Self::Full, Self::Half, Self::Quarter];

    /// Integer scale divisor (`1`, `2`, or `4`).
    #[must_use]
    pub const fn divisor(self) -> u32 {
        match self {
            Self::Full => 1,
            Self::Half => 2,
            Self::Quarter => 4,
        }
    }

    /// Human-readable label for Settings and viewer controls.
    #[must_use]
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Full => "Full",
            Self::Half => "Half",
            Self::Quarter => "Quarter",
        }
    }

    /// Scales source dimensions cleanly to positive even integers (suitable for `yuv420p`).
    #[must_use]
    pub fn scaled_dimensions(self, width: u32, height: u32) -> (u32, u32) {
        let div = self.divisor();
        let sw = (width / div).max(2);
        let sh = (height / div).max(2);
        let even_w = if sw % 2 == 0 {
            sw
        } else {
            sw.saturating_add(1)
        };
        let even_h = if sh % 2 == 0 {
            sh
        } else {
            sh.saturating_add(1)
        };
        (even_w, even_h)
    }
}

/// Viewer zoom framing mode.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ViewerZoomMode {
    #[default]
    Fit,
    Zoom {
        factor: f32,
    },
}

impl ViewerZoomMode {
    /// Clamps explicit zoom factors to `[0.1, 8.0]`.
    #[must_use]
    pub fn zoom(factor: f32) -> Self {
        let safe = if factor.is_finite() {
            factor.clamp(0.1, 8.0)
        } else {
            1.0
        };
        Self::Zoom { factor: safe }
    }
}

/// Probed technical metadata attached to a [`MediaItem`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MediaMetadata {
    #[serde(default)]
    pub container: Option<String>,
    #[serde(default)]
    pub video_codec: Option<String>,
    #[serde(default)]
    pub audio_codec: Option<String>,
    #[serde(default)]
    pub pixel_format: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// Effective rational frame rate (average or nominal).
    #[serde(default)]
    pub frame_rate: Option<FrameRate>,
    /// Stream real base frame rate reported by demuxer (`r_frame_rate`).
    #[serde(default)]
    pub r_frame_rate: Option<FrameRate>,
    /// Stream average frame rate reported by demuxer (`avg_frame_rate`).
    #[serde(default)]
    pub avg_frame_rate: Option<FrameRate>,
    /// True when the video stream exhibits variable frame rate timing.
    #[serde(default)]
    pub is_vfr: bool,
    /// Human-readable explanation when `is_vfr` is true.
    #[serde(default)]
    pub vfr_reason: Option<String>,
    #[serde(default)]
    pub audio_channels: Option<u32>,
    #[serde(default)]
    pub audio_sample_rate: Option<u32>,
    /// Exact integer tick duration (`0` when unknown).
    #[serde(default)]
    pub duration: Tick,
    #[serde(default)]
    pub file_size_bytes: u64,
    #[serde(default)]
    pub rotation_deg: i32,
    #[serde(default)]
    pub bitrate_bps: Option<u64>,
    #[serde(default)]
    pub has_video: bool,
    #[serde(default)]
    pub has_audio: bool,
    /// Format pattern for image sequences (e.g. `shot_%04d.png`).
    #[serde(default)]
    pub sequence_pattern: Option<String>,
    #[serde(default)]
    pub sequence_start: Option<u32>,
    #[serde(default)]
    pub sequence_end: Option<u32>,
    #[serde(default)]
    pub sequence_frame_count: Option<u32>,
    #[serde(default)]
    pub sequence_missing_frames: u32,
    #[serde(default)]
    pub color_matrix: Option<ColorMatrix>,
    #[serde(default)]
    pub color_range: Option<ColorRange>,
}

impl MediaMetadata {
    /// Validates metadata invariants (non-negative duration and valid rational frame rates).
    ///
    /// # Errors
    /// Returns [`CoreError`] if any field is invalid.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.duration.is_negative() {
            return Err(CoreError::NegativeTick(self.duration.raw()));
        }
        if let Some(rate) = self.frame_rate {
            rate.validate()?;
        }
        if let Some(rate) = self.r_frame_rate {
            rate.validate()?;
        }
        if let Some(rate) = self.avg_frame_rate {
            rate.validate()?;
        }
        Ok(())
    }

    /// Formats the frame rate concisely (e.g. `29.97`, `30`, `24`).
    #[must_use]
    pub fn frame_rate_label(&self) -> Option<String> {
        let rate = self.frame_rate?;
        if rate.den() == 1 {
            Some(format!("{} fps", rate.num()))
        } else {
            let fps = f64::from(rate.num()) / f64::from(rate.den());
            Some(format!("{fps:.2} fps"))
        }
    }

    /// Formats dimensions concisely (e.g. `1920×1080`).
    #[must_use]
    pub fn resolution_label(&self) -> Option<String> {
        match (self.width, self.height) {
            (Some(w), Some(h)) if w > 0 && h > 0 => Some(format!("{w}×{h}")),
            _ => None,
        }
    }
}

/// A non-destructive media item referenced by a project library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: MediaId,
    pub name: String,
    /// Filesystem path to the source file (or first frame for an image sequence).
    pub path: String,
    pub kind: MediaKind,
    #[serde(default)]
    pub bin_id: Option<BinId>,
    #[serde(default)]
    pub label: MediaLabel,
    #[serde(default)]
    pub metadata: MediaMetadata,
    #[serde(default)]
    pub offline: bool,
    #[serde(default)]
    pub added_at_ms: u64,
}

impl MediaItem {
    /// Creates and validates a new media item.
    ///
    /// # Errors
    /// Returns [`CoreError`] if name, path, ID, or metadata are invalid.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: MediaId,
        name: &str,
        path: &str,
        kind: MediaKind,
        bin_id: Option<BinId>,
        label: MediaLabel,
        metadata: MediaMetadata,
        offline: bool,
        added_at_ms: u64,
    ) -> Result<Self, CoreError> {
        let item = Self {
            id,
            name: validate_media_name(name, "media")?,
            path: validate_media_path(path)?,
            kind,
            bin_id,
            label,
            metadata,
            offline,
            added_at_ms,
        };
        item.validate()?;
        Ok(item)
    }

    /// Validates media item invariants.
    ///
    /// # Errors
    /// Returns [`CoreError`] if any field is invalid.
    pub fn validate(&self) -> Result<(), CoreError> {
        MediaId::parse(self.id.as_str())?;
        let _ = validate_media_name(&self.name, "media")?;
        let _ = validate_media_path(&self.path)?;
        if let Some(bin_id) = &self.bin_id {
            BinId::parse(bin_id.as_str())?;
        }
        self.metadata.validate()?;
        Ok(())
    }
}

/// Hierarchical folder (bin) inside a project's media library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaBin {
    pub id: BinId,
    pub name: String,
    #[serde(default)]
    pub parent_id: Option<BinId>,
    #[serde(default)]
    pub label: MediaLabel,
}

impl MediaBin {
    /// Creates and validates a new media bin.
    ///
    /// # Errors
    /// Returns [`CoreError`] if name or IDs are invalid.
    pub fn new(
        id: BinId,
        name: &str,
        parent_id: Option<BinId>,
        label: MediaLabel,
    ) -> Result<Self, CoreError> {
        let bin = Self {
            id,
            name: validate_media_name(name, "bin")?,
            parent_id,
            label,
        };
        bin.validate()?;
        Ok(bin)
    }

    /// Validates bin invariants.
    ///
    /// # Errors
    /// Returns [`CoreError`] if any field is invalid or the bin references itself as parent.
    pub fn validate(&self) -> Result<(), CoreError> {
        BinId::parse(self.id.as_str())?;
        let _ = validate_media_name(&self.name, "bin")?;
        if let Some(parent_id) = &self.parent_id {
            BinId::parse(parent_id.as_str())?;
            if parent_id == &self.id {
                return Err(CoreError::InvalidProjectModel(format!(
                    "bin '{}' cannot be its own parent",
                    self.id
                )));
            }
        }
        Ok(())
    }
}

pub(crate) fn validate_media_name(raw: &str, kind: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidProjectModel(format!(
            "{kind} name cannot be empty"
        )));
    }
    if trimmed.len() > MAX_MEDIA_NAME_LEN {
        return Err(CoreError::InvalidProjectModel(format!(
            "{kind} name length {} exceeds max {MAX_MEDIA_NAME_LEN}",
            trimmed.len()
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CoreError::InvalidProjectModel(format!(
            "{kind} name cannot contain control characters"
        )));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn validate_media_path(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidProjectModel(
            "media path cannot be empty".into(),
        ));
    }
    if trimmed.len() > MAX_MEDIA_PATH_LEN {
        return Err(CoreError::InvalidProjectModel(format!(
            "media path length {} exceeds max {MAX_MEDIA_PATH_LEN}",
            trimmed.len()
        )));
    }
    if trimmed.chars().any(|c| c == '\0') {
        return Err(CoreError::InvalidProjectModel(
            "media path cannot contain NUL bytes".into(),
        ));
    }
    Ok(trimmed.to_owned())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn validates_media_item_and_bin() {
        let bin = MediaBin::new(
            BinId::parse("bin-1").unwrap(),
            "  B-Roll  ",
            None,
            MediaLabel::Cobalt,
        )
        .unwrap();
        assert_eq!(bin.name, "B-Roll");

        let self_parent = MediaBin {
            id: BinId::parse("bin-1").unwrap(),
            name: "Bad".into(),
            parent_id: Some(BinId::parse("bin-1").unwrap()),
            label: MediaLabel::None,
        };
        assert!(self_parent.validate().is_err());

        let meta = MediaMetadata {
            width: Some(1920),
            height: Some(1080),
            frame_rate: Some(FrameRate::FPS_29_97),
            is_vfr: true,
            vfr_reason: Some("r != avg".into()),
            duration: Tick::from_seconds_i64(4).unwrap(),
            has_video: true,
            ..MediaMetadata::default()
        };
        let item = MediaItem::new(
            MediaId::parse("med-1").unwrap(),
            "clip.mp4",
            "C:\\videos\\clip.mp4",
            MediaKind::Video,
            Some(bin.id.clone()),
            MediaLabel::Teal,
            meta,
            false,
            1000,
        )
        .unwrap();
        assert_eq!(
            item.metadata.resolution_label().as_deref(),
            Some("1920×1080")
        );
        assert_eq!(
            item.metadata.frame_rate_label().as_deref(),
            Some("29.97 fps")
        );
    }

    #[test]
    fn rejects_negative_duration_and_nul_path() {
        let bad_meta = MediaMetadata {
            duration: Tick::from_raw(-1),
            ..MediaMetadata::default()
        };
        assert!(bad_meta.validate().is_err());
        assert!(validate_media_path("bad\0path.mp4").is_err());
        assert!(validate_media_name("   ", "bin").is_err());
    }
}
