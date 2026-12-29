//! Non-destructive Kiri project model: project, sequences, tracks, clips, and schema migrations.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::id::{BinId, ClipId, MediaId, ProjectId, SequenceId, TrackId};
use crate::media::{
    MAX_BINS_PER_PROJECT, MAX_MEDIA_ITEMS_PER_PROJECT, MediaBin, MediaItem, MediaLabel,
    MediaMetadata, validate_media_name, validate_media_path,
};
use crate::time::{FrameRate, Tick};

/// Current serialized project schema version.
pub const PROJECT_SCHEMA_VERSION: u32 = 3;

/// Minimum legacy project schema version supported for automatic migration.
pub const MIN_PROJECT_SCHEMA_VERSION: u32 = 1;

/// Default project width in pixels.
pub const DEFAULT_WIDTH: u32 = 1920;

/// Default project height in pixels.
pub const DEFAULT_HEIGHT: u32 = 1080;

/// Maximum supported frame dimension in either axis.
pub const MAX_DIMENSION: u32 = 16_384;

/// Maximum allowed display name length in UTF-8 bytes.
pub const MAX_PROJECT_NAME_LEN: usize = 128;

/// Maximum allowed source reference string length in UTF-8 bytes.
pub const MAX_SOURCE_ID_LEN: usize = 512;

/// Maximum allowed sequences per project.
pub const MAX_SEQUENCES_PER_PROJECT: usize = 64;

/// Maximum allowed tracks per sequence.
pub const MAX_TRACKS_PER_SEQUENCE: usize = 256;

/// Maximum allowed clips per track.
pub const MAX_CLIPS_PER_TRACK: usize = 100_000;

/// Track media kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    Video,
    Audio,
}

/// Non-destructive reference to a segment placed on a timeline track.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub name: String,
    pub source_id: String,
    pub start: Tick,
    pub duration: Tick,
    pub source_in: Tick,
}

impl Clip {
    /// Creates and validates a timeline clip.
    ///
    /// # Errors
    /// Returns [`CoreError`] if name, source reference, or tick bounds are invalid.
    pub fn new(
        id: ClipId,
        name: &str,
        source_id: &str,
        start: Tick,
        duration: Tick,
        source_in: Tick,
    ) -> Result<Self, CoreError> {
        let clip = Self {
            id,
            name: validate_name(name, "clip")?,
            source_id: validate_source_id(source_id)?,
            start,
            duration,
            source_in,
        };
        clip.validate()?;
        Ok(clip)
    }

    /// Computes the exclusive timeline end tick using checked arithmetic.
    ///
    /// # Errors
    /// Returns [`CoreError::TimeOverflow`] if `start + duration` overflows `i64`.
    pub fn end(&self) -> Result<Tick, CoreError> {
        self.start.checked_add(self.duration)
    }

    /// Validates clip invariants.
    ///
    /// # Errors
    /// Returns [`CoreError`] on invalid ID, name, source, negative ticks, or zero duration.
    pub fn validate(&self) -> Result<(), CoreError> {
        ClipId::parse(self.id.as_str())?;
        let _ = validate_name(&self.name, "clip")?;
        let _ = validate_source_id(&self.source_id)?;
        if self.start.is_negative() {
            return Err(CoreError::NegativeTick(self.start.raw()));
        }
        if self.duration.raw() <= 0 {
            return Err(CoreError::InvalidProjectModel(
                "clip duration must be greater than zero ticks".into(),
            ));
        }
        if self.source_in.is_negative() {
            return Err(CoreError::NegativeTick(self.source_in.raw()));
        }
        let _ = self.end()?;
        Ok(())
    }
}

/// Ordered non-overlapping collection of clips sharing one media kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub name: String,
    pub kind: TrackKind,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub clips: Vec<Clip>,
}

impl Track {
    /// Creates an empty validated track.
    ///
    /// # Errors
    /// Returns [`CoreError`] if the track name or ID is invalid.
    pub fn new(id: TrackId, name: &str, kind: TrackKind) -> Result<Self, CoreError> {
        let track = Self {
            id,
            name: validate_name(name, "track")?,
            kind,
            muted: false,
            locked: false,
            clips: Vec::new(),
        };
        track.validate()?;
        Ok(track)
    }

    /// Validates track bounds, unique clip IDs, and non-overlapping clip intervals.
    ///
    /// # Errors
    /// Returns [`CoreError`] if any invariant is violated.
    pub fn validate(&self) -> Result<(), CoreError> {
        TrackId::parse(self.id.as_str())?;
        let _ = validate_name(&self.name, "track")?;
        if self.clips.len() > MAX_CLIPS_PER_TRACK {
            return Err(CoreError::InvalidProjectModel(format!(
                "track '{}' exceeds max of {MAX_CLIPS_PER_TRACK} clips",
                self.name
            )));
        }
        let mut seen = BTreeSet::new();
        let mut intervals: Vec<(Tick, Tick, &str)> = Vec::with_capacity(self.clips.len());
        for clip in &self.clips {
            clip.validate()?;
            if !seen.insert(clip.id.as_str()) {
                return Err(CoreError::InvalidProjectModel(format!(
                    "duplicate clip id '{}' on track '{}'",
                    clip.id, self.name
                )));
            }
            intervals.push((clip.start, clip.end()?, clip.id.as_str()));
        }
        intervals.sort_by_key(|(start, end, _)| (*start, *end));
        for pair in intervals.windows(2) {
            let prev = pair[0];
            let next = pair[1];
            if next.0 < prev.1 {
                return Err(CoreError::InvalidProjectModel(format!(
                    "clip '{}' overlaps '{}' on track '{}'",
                    next.2, prev.2, self.name
                )));
            }
        }
        Ok(())
    }

    /// Returns the track's total duration (latest clip end tick, or `0`).
    ///
    /// # Errors
    /// Returns [`CoreError::TimeOverflow`] if any clip end overflows.
    pub fn duration(&self) -> Result<Tick, CoreError> {
        let mut max_end = Tick::ZERO;
        for clip in &self.clips {
            let end = clip.end()?;
            if end > max_end {
                max_end = end;
            }
        }
        Ok(max_end)
    }
}

/// Independent editable timeline sequence within a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sequence {
    pub id: SequenceId,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub frame_rate: FrameRate,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

impl Sequence {
    /// Creates a new sequence containing one default video track (`V1`) and one audio track (`A1`).
    ///
    /// # Errors
    /// Returns [`CoreError`] if name, dimensions, or frame rate are invalid.
    pub fn new(
        id: SequenceId,
        name: &str,
        width: u32,
        height: u32,
        frame_rate: FrameRate,
    ) -> Result<Self, CoreError> {
        let video_id = TrackId::parse(format!("{}-v1", id.as_str()))?;
        let audio_id = TrackId::parse(format!("{}-a1", id.as_str()))?;
        let seq = Self {
            id,
            name: validate_name(name, "sequence")?,
            width,
            height,
            frame_rate,
            tracks: vec![
                Track::new(video_id, "V1", TrackKind::Video)?,
                Track::new(audio_id, "A1", TrackKind::Audio)?,
            ],
        };
        seq.validate()?;
        Ok(seq)
    }

    /// Validates sequence settings, unique track IDs, and all nested tracks/clips.
    ///
    /// # Errors
    /// Returns [`CoreError`] if any invariant is violated.
    pub fn validate(&self) -> Result<(), CoreError> {
        SequenceId::parse(self.id.as_str())?;
        let _ = validate_name(&self.name, "sequence")?;
        validate_dimensions(self.width, self.height)?;
        self.frame_rate.validate()?;
        if self.tracks.len() > MAX_TRACKS_PER_SEQUENCE {
            return Err(CoreError::InvalidProjectModel(format!(
                "sequence '{}' exceeds max of {MAX_TRACKS_PER_SEQUENCE} tracks",
                self.name
            )));
        }
        let mut seen = BTreeSet::new();
        for track in &self.tracks {
            track.validate()?;
            if !seen.insert(track.id.as_str()) {
                return Err(CoreError::InvalidProjectModel(format!(
                    "duplicate track id '{}' in sequence '{}'",
                    track.id, self.name
                )));
            }
        }
        Ok(())
    }

    /// Returns the total duration across all tracks in this sequence.
    ///
    /// # Errors
    /// Returns [`CoreError::TimeOverflow`] if any clip end overflows.
    pub fn duration(&self) -> Result<Tick, CoreError> {
        let mut max_end = Tick::ZERO;
        for track in &self.tracks {
            let d = track.duration()?;
            if d > max_end {
                max_end = d;
            }
        }
        Ok(max_end)
    }
}

/// Immutable-friendly Kiri project model (schema v3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Schema version for forward-compatible loading and migrations.
    pub schema_version: u32,
    /// Stable project identifier.
    pub id: ProjectId,
    /// Display name of the project.
    pub name: String,
    /// Primary sequence width in pixels (kept synced with active sequence).
    pub width: u32,
    /// Primary sequence height in pixels (kept synced with active sequence).
    pub height: u32,
    /// Primary sequence frame rate (rational, kept synced with active sequence).
    pub frame_rate: FrameRate,
    /// Monotonically increasing edit revision counter.
    pub revision: u64,
    /// Active sequence identifier, if the project contains sequences.
    #[serde(default)]
    pub active_sequence_id: Option<SequenceId>,
    /// Sequences belonging to this project.
    #[serde(default)]
    pub sequences: Vec<Sequence>,
    /// Media library bins (folders).
    #[serde(default)]
    pub bins: Vec<MediaBin>,
    /// Imported non-destructive media assets.
    #[serde(default)]
    pub media: Vec<MediaItem>,
}

/// Legacy v1 project format from Steps 01-03, migrated transparently to v3 on load.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectV1 {
    schema_version: u32,
    id: ProjectId,
    name: String,
    width: u32,
    height: u32,
    frame_rate: FrameRate,
    revision: u64,
}

/// Legacy v2 project format from Step 04, migrated transparently to v3 on load.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectV2 {
    schema_version: u32,
    id: ProjectId,
    name: String,
    width: u32,
    height: u32,
    frame_rate: FrameRate,
    revision: u64,
    #[serde(default)]
    active_sequence_id: Option<SequenceId>,
    #[serde(default)]
    sequences: Vec<Sequence>,
}

impl Project {
    /// Creates a new validated project containing one default sequence (`Main Sequence`, `V1` + `A1`).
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
        let seq_id = SequenceId::parse("seq-1")?;
        let main_seq = Sequence::new(seq_id.clone(), "Main Sequence", width, height, frame_rate)?;
        let project = Self {
            schema_version: PROJECT_SCHEMA_VERSION,
            id,
            name: validate_name(name, "project")?,
            width,
            height,
            frame_rate,
            revision: 0,
            active_sequence_id: Some(seq_id),
            sequences: vec![main_seq],
            bins: Vec::new(),
            media: Vec::new(),
        };
        project.validate()?;
        Ok(project)
    }

    /// Parses a versioned project JSON payload, automatically migrating supported legacy schemas.
    ///
    /// Returns `(project, migrated_from_version)`.
    ///
    /// # Errors
    /// Returns [`CoreError`] on invalid JSON, unsupported schema version, or failed invariants.
    pub fn from_json_bytes(bytes: &[u8]) -> Result<(Self, Option<u32>), CoreError> {
        #[derive(Deserialize)]
        struct VersionProbe {
            schema_version: u32,
        }
        let probe: VersionProbe = serde_json::from_slice(bytes).map_err(|err| {
            CoreError::InvalidProjectModel(format!("invalid project JSON: {err}"))
        })?;

        match probe.schema_version {
            1 => {
                let v1: ProjectV1 = serde_json::from_slice(bytes).map_err(|err| {
                    CoreError::InvalidProjectModel(format!("invalid v1 project JSON: {err}"))
                })?;
                let seq_id = SequenceId::parse("seq-1")?;
                let main_seq = Sequence::new(
                    seq_id.clone(),
                    "Main Sequence",
                    v1.width,
                    v1.height,
                    v1.frame_rate,
                )?;
                let migrated = Self {
                    schema_version: PROJECT_SCHEMA_VERSION,
                    id: v1.id,
                    name: v1.name,
                    width: v1.width,
                    height: v1.height,
                    frame_rate: v1.frame_rate,
                    revision: v1.revision,
                    active_sequence_id: Some(seq_id),
                    sequences: vec![main_seq],
                    bins: Vec::new(),
                    media: Vec::new(),
                };
                migrated.validate()?;
                Ok((migrated, Some(v1.schema_version)))
            }
            2 => {
                let v2: ProjectV2 = serde_json::from_slice(bytes).map_err(|err| {
                    CoreError::InvalidProjectModel(format!("invalid v2 project JSON: {err}"))
                })?;
                let migrated = Self {
                    schema_version: PROJECT_SCHEMA_VERSION,
                    id: v2.id,
                    name: v2.name,
                    width: v2.width,
                    height: v2.height,
                    frame_rate: v2.frame_rate,
                    revision: v2.revision,
                    active_sequence_id: v2.active_sequence_id,
                    sequences: v2.sequences,
                    bins: Vec::new(),
                    media: Vec::new(),
                };
                migrated.validate()?;
                Ok((migrated, Some(v2.schema_version)))
            }
            PROJECT_SCHEMA_VERSION => {
                let project: Self = serde_json::from_slice(bytes).map_err(|err| {
                    CoreError::InvalidProjectModel(format!("invalid v3 project JSON: {err}"))
                })?;
                project.validate()?;
                Ok((project, None))
            }
            other => Err(CoreError::UnsupportedSchemaVersion {
                found: other,
                supported: PROJECT_SCHEMA_VERSION,
            }),
        }
    }

    /// Validates all invariants on a project (including sequences, tracks, and clips).
    ///
    /// # Errors
    /// Returns [`CoreError`] if any field violates safety or model invariants.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.schema_version < MIN_PROJECT_SCHEMA_VERSION
            || self.schema_version > PROJECT_SCHEMA_VERSION
        {
            return Err(CoreError::UnsupportedSchemaVersion {
                found: self.schema_version,
                supported: PROJECT_SCHEMA_VERSION,
            });
        }
        ProjectId::parse(self.id.as_str())?;
        let _ = validate_name(&self.name, "project")?;
        validate_dimensions(self.width, self.height)?;
        self.frame_rate.validate()?;

        if self.sequences.len() > MAX_SEQUENCES_PER_PROJECT {
            return Err(CoreError::InvalidProjectModel(format!(
                "project exceeds max of {MAX_SEQUENCES_PER_PROJECT} sequences"
            )));
        }
        let mut seen = BTreeSet::new();
        for seq in &self.sequences {
            seq.validate()?;
            if !seen.insert(seq.id.as_str()) {
                return Err(CoreError::InvalidProjectModel(format!(
                    "duplicate sequence id '{}'",
                    seq.id
                )));
            }
        }
        if let Some(active) = &self.active_sequence_id
            && !seen.contains(active.as_str())
        {
            return Err(CoreError::InvalidProjectModel(format!(
                "active sequence id '{}' does not exist",
                active
            )));
        }

        // Validate bins: bounds, uniqueness, parent existence, and acyclicity.
        if self.bins.len() > MAX_BINS_PER_PROJECT {
            return Err(CoreError::InvalidProjectModel(format!(
                "project exceeds max of {MAX_BINS_PER_PROJECT} bins"
            )));
        }
        let mut bin_parents = std::collections::BTreeMap::new();
        for bin in &self.bins {
            bin.validate()?;
            if bin_parents
                .insert(bin.id.as_str(), bin.parent_id.as_deref_str())
                .is_some()
            {
                return Err(CoreError::InvalidProjectModel(format!(
                    "duplicate bin id '{}'",
                    bin.id
                )));
            }
        }
        for bin in &self.bins {
            let mut visited = BTreeSet::new();
            visited.insert(bin.id.as_str());
            let mut curr = bin.parent_id.as_deref_str();
            while let Some(parent_id) = curr {
                if !bin_parents.contains_key(parent_id) {
                    return Err(CoreError::InvalidProjectModel(format!(
                        "bin '{}' references missing parent '{}'",
                        bin.id, parent_id
                    )));
                }
                if !visited.insert(parent_id) {
                    return Err(CoreError::InvalidProjectModel(format!(
                        "bin hierarchy contains a cycle at '{}'",
                        parent_id
                    )));
                }
                curr = bin_parents.get(parent_id).copied().flatten();
            }
        }

        // Validate media items: bounds, uniqueness, and valid bin references.
        if self.media.len() > MAX_MEDIA_ITEMS_PER_PROJECT {
            return Err(CoreError::InvalidProjectModel(format!(
                "project exceeds max of {MAX_MEDIA_ITEMS_PER_PROJECT} media items"
            )));
        }
        let mut seen_media = BTreeSet::new();
        for item in &self.media {
            item.validate()?;
            if !seen_media.insert(item.id.as_str()) {
                return Err(CoreError::InvalidProjectModel(format!(
                    "duplicate media id '{}'",
                    item.id
                )));
            }
            if let Some(bin_id) = &item.bin_id
                && !bin_parents.contains_key(bin_id.as_str())
            {
                return Err(CoreError::InvalidProjectModel(format!(
                    "media item '{}' references missing bin '{}'",
                    item.id, bin_id
                )));
            }
        }
        Ok(())
    }

    /// Returns a new copy of this project with an updated name and incremented revision.
    ///
    /// # Errors
    /// Returns [`CoreError::InvalidProjectName`] or [`CoreError::RevisionOverflow`].
    pub fn with_name(&self, name: &str) -> Result<Self, CoreError> {
        let validated = validate_name(name, "project")?;
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        let mut next = self.clone();
        next.name = validated;
        next.revision = next_revision;
        Ok(next)
    }

    /// Returns a new copy with `sequence` appended and revision incremented.
    ///
    /// # Errors
    /// Returns [`CoreError`] if validation or revision increment fails.
    pub fn with_added_sequence(&self, sequence: Sequence) -> Result<Self, CoreError> {
        let mut next = self.clone();
        if next.active_sequence_id.is_none() {
            next.active_sequence_id = Some(sequence.id.clone());
            next.width = sequence.width;
            next.height = sequence.height;
            next.frame_rate = sequence.frame_rate;
        }
        next.sequences.push(sequence);
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok(next)
    }

    /// Returns a new copy with `track` appended to `sequence_id` (or active sequence).
    ///
    /// # Errors
    /// Returns [`CoreError`] if the sequence is missing, validation fails, or revision overflows.
    pub fn with_added_track(
        &self,
        sequence_id: Option<&SequenceId>,
        track: Track,
    ) -> Result<Self, CoreError> {
        let mut next = self.clone();
        let target_id = sequence_id
            .cloned()
            .or_else(|| next.active_sequence_id.clone())
            .ok_or_else(|| {
                CoreError::InvalidProjectModel("project has no active sequence".into())
            })?;
        let seq = next
            .sequences
            .iter_mut()
            .find(|s| s.id == target_id)
            .ok_or_else(|| {
                CoreError::InvalidProjectModel(format!("sequence '{target_id}' not found"))
            })?;
        seq.tracks.push(track);
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok(next)
    }

    /// Returns a new copy with `clip` inserted into `(sequence_id, track_id)`.
    ///
    /// # Errors
    /// Returns [`CoreError`] if target is missing, clips overlap, or revision overflows.
    pub fn with_added_clip(
        &self,
        sequence_id: Option<&SequenceId>,
        track_id: &TrackId,
        clip: Clip,
    ) -> Result<Self, CoreError> {
        let mut next = self.clone();
        let target_seq = sequence_id
            .cloned()
            .or_else(|| next.active_sequence_id.clone())
            .ok_or_else(|| {
                CoreError::InvalidProjectModel("project has no active sequence".into())
            })?;
        let seq = next
            .sequences
            .iter_mut()
            .find(|s| s.id == target_seq)
            .ok_or_else(|| {
                CoreError::InvalidProjectModel(format!("sequence '{target_seq}' not found"))
            })?;
        let track = seq
            .tracks
            .iter_mut()
            .find(|t| &t.id == track_id)
            .ok_or_else(|| {
                CoreError::InvalidProjectModel(format!("track '{track_id}' not found"))
            })?;
        track.clips.push(clip);
        track.clips.sort_by_key(|c| c.start);
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok(next)
    }

    /// Returns a new copy with `clip_id` removed from `(sequence_id, track_id)`.
    ///
    /// # Errors
    /// Returns [`CoreError`] if target sequence, track, or clip is missing.
    pub fn with_removed_clip(
        &self,
        sequence_id: Option<&SequenceId>,
        track_id: &TrackId,
        clip_id: &ClipId,
    ) -> Result<Self, CoreError> {
        let mut next = self.clone();
        let target_seq = sequence_id
            .cloned()
            .or_else(|| next.active_sequence_id.clone())
            .ok_or_else(|| {
                CoreError::InvalidProjectModel("project has no active sequence".into())
            })?;
        let seq = next
            .sequences
            .iter_mut()
            .find(|s| s.id == target_seq)
            .ok_or_else(|| {
                CoreError::InvalidProjectModel(format!("sequence '{target_seq}' not found"))
            })?;
        let track = seq
            .tracks
            .iter_mut()
            .find(|t| &t.id == track_id)
            .ok_or_else(|| {
                CoreError::InvalidProjectModel(format!("track '{track_id}' not found"))
            })?;
        let before_len = track.clips.len();
        track.clips.retain(|c| &c.id != clip_id);
        if track.clips.len() == before_len {
            return Err(CoreError::InvalidProjectModel(format!(
                "clip '{clip_id}' not found on track '{track_id}'"
            )));
        }
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok(next)
    }

    /// Total number of tracks across all sequences.
    #[must_use]
    pub fn track_count(&self) -> usize {
        self.sequences.iter().map(|s| s.tracks.len()).sum()
    }

    /// Total number of clips across all sequences and tracks.
    #[must_use]
    pub fn clip_count(&self) -> usize {
        self.sequences
            .iter()
            .flat_map(|s| &s.tracks)
            .map(|t| t.clips.len())
            .sum()
    }

    /// Returns a new copy with a media bin added and revision incremented.
    ///
    /// # Errors
    /// Returns [`CoreError`] if validation fails or revision overflows.
    pub fn with_added_bin(&self, bin: MediaBin) -> Result<Self, CoreError> {
        let mut next = self.clone();
        next.bins.push(bin);
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok(next)
    }

    /// Returns a new copy with a bin renamed and revision incremented.
    ///
    /// # Errors
    /// Returns [`CoreError`] if the bin is missing, name is invalid, or revision overflows.
    pub fn with_renamed_bin(&self, bin_id: &BinId, name: &str) -> Result<Self, CoreError> {
        let validated = validate_media_name(name, "bin")?;
        let mut next = self.clone();
        let bin = next
            .bins
            .iter_mut()
            .find(|b| &b.id == bin_id)
            .ok_or_else(|| CoreError::InvalidProjectModel(format!("bin '{bin_id}' not found")))?;
        bin.name = validated;
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok(next)
    }

    /// Returns a new copy with a bin's label updated and revision incremented.
    ///
    /// # Errors
    /// Returns [`CoreError`] if the bin is missing or revision overflows.
    pub fn with_bin_label(&self, bin_id: &BinId, label: MediaLabel) -> Result<Self, CoreError> {
        let mut next = self.clone();
        let bin = next
            .bins
            .iter_mut()
            .find(|b| &b.id == bin_id)
            .ok_or_else(|| CoreError::InvalidProjectModel(format!("bin '{bin_id}' not found")))?;
        bin.label = label;
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        Ok(next)
    }

    /// Returns a new copy with `bin_id` removed. Nested bins and media items are safely
    /// re-parented to the removed bin's parent (or root) so nothing is lost.
    ///
    /// # Errors
    /// Returns [`CoreError`] if the bin is missing or revision overflows.
    pub fn with_removed_bin(&self, bin_id: &BinId) -> Result<Self, CoreError> {
        let mut next = self.clone();
        let Some(pos) = next.bins.iter().position(|b| &b.id == bin_id) else {
            return Err(CoreError::InvalidProjectModel(format!(
                "bin '{bin_id}' not found"
            )));
        };
        let parent_id = next.bins.remove(pos).parent_id;
        for child in &mut next.bins {
            if child.parent_id.as_ref() == Some(bin_id) {
                child.parent_id = parent_id.clone();
            }
        }
        for item in &mut next.media {
            if item.bin_id.as_ref() == Some(bin_id) {
                item.bin_id = parent_id.clone();
            }
        }
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok(next)
    }

    /// Returns a new copy with one or more media items appended and revision incremented.
    ///
    /// # Errors
    /// Returns [`CoreError`] if validation fails or revision overflows.
    pub fn with_added_media_batch(&self, items: Vec<MediaItem>) -> Result<Self, CoreError> {
        let mut next = self.clone();
        next.media.extend(items);
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok(next)
    }

    /// Returns a new copy with the specified media IDs removed and revision incremented.
    ///
    /// # Errors
    /// Returns [`CoreError`] if no matching media item existed or revision overflows.
    pub fn with_removed_media(&self, media_ids: &[MediaId]) -> Result<(Self, usize), CoreError> {
        let id_set: BTreeSet<&str> = media_ids.iter().map(MediaId::as_str).collect();
        let mut next = self.clone();
        let before = next.media.len();
        next.media.retain(|m| !id_set.contains(m.id.as_str()));
        let removed = before - next.media.len();
        if removed == 0 {
            return Err(CoreError::InvalidProjectModel(
                "no matching media items found to remove".into(),
            ));
        }
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok((next, removed))
    }

    /// Returns a new copy with matching media items moved to `bin_id` (`None` = root).
    ///
    /// # Errors
    /// Returns [`CoreError`] if the target bin does not exist, no items matched, or revision overflows.
    pub fn with_media_moved_to_bin(
        &self,
        media_ids: &[MediaId],
        bin_id: Option<&BinId>,
    ) -> Result<(Self, usize), CoreError> {
        if let Some(target) = bin_id
            && !self.bins.iter().any(|b| &b.id == target)
        {
            return Err(CoreError::InvalidProjectModel(format!(
                "bin '{target}' not found"
            )));
        }
        let id_set: BTreeSet<&str> = media_ids.iter().map(MediaId::as_str).collect();
        let mut next = self.clone();
        let mut moved = 0_usize;
        for item in &mut next.media {
            if id_set.contains(item.id.as_str()) {
                item.bin_id = bin_id.cloned();
                moved += 1;
            }
        }
        if moved == 0 {
            return Err(CoreError::InvalidProjectModel(
                "no matching media items found to move".into(),
            ));
        }
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok((next, moved))
    }

    /// Returns a new copy with matching media items assigned `label`.
    ///
    /// # Errors
    /// Returns [`CoreError`] if no items matched or revision overflows.
    pub fn with_media_label(
        &self,
        media_ids: &[MediaId],
        label: MediaLabel,
    ) -> Result<(Self, usize), CoreError> {
        let id_set: BTreeSet<&str> = media_ids.iter().map(MediaId::as_str).collect();
        let mut next = self.clone();
        let mut updated = 0_usize;
        for item in &mut next.media {
            if id_set.contains(item.id.as_str()) {
                item.label = label;
                updated += 1;
            }
        }
        if updated == 0 {
            return Err(CoreError::InvalidProjectModel(
                "no matching media items found to label".into(),
            ));
        }
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        Ok((next, updated))
    }

    /// Returns a new copy with `media_id` relinked to a new path and metadata.
    ///
    /// # Errors
    /// Returns [`CoreError`] if the item is missing, path/metadata invalid, or revision overflows.
    pub fn with_media_relinked(
        &self,
        media_id: &MediaId,
        new_path: &str,
        new_name: &str,
        metadata: MediaMetadata,
    ) -> Result<Self, CoreError> {
        let validated_path = validate_media_path(new_path)?;
        let validated_name = validate_media_name(new_name, "media")?;
        metadata.validate()?;
        let mut next = self.clone();
        let item = next
            .media
            .iter_mut()
            .find(|m| &m.id == media_id)
            .ok_or_else(|| {
                CoreError::InvalidProjectModel(format!("media item '{media_id}' not found"))
            })?;
        item.path = validated_path;
        item.name = validated_name;
        item.metadata = metadata;
        item.offline = false;
        next.revision = next
            .revision
            .checked_add(1)
            .ok_or(CoreError::RevisionOverflow)?;
        next.validate()?;
        Ok(next)
    }

    /// Updates offline flags for media items without bumping undo history when unchanged.
    /// Returns `true` if any item's offline status changed.
    pub fn apply_offline_statuses(&mut self, statuses: &[(MediaId, bool)]) -> bool {
        let mut changed = false;
        for (id, is_offline) in statuses {
            if let Some(item) = self.media.iter_mut().find(|m| &m.id == id)
                && item.offline != *is_offline
            {
                item.offline = *is_offline;
                changed = true;
            }
        }
        changed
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
            sequence_count: self.sequences.len(),
            track_count: self.track_count(),
            clip_count: self.clip_count(),
            media_count: self.media.len(),
            bin_count: self.bins.len(),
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
    #[serde(default)]
    pub sequence_count: usize,
    #[serde(default)]
    pub track_count: usize,
    #[serde(default)]
    pub clip_count: usize,
    #[serde(default)]
    pub media_count: usize,
    #[serde(default)]
    pub bin_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
}

trait OptionBinIdExt {
    fn as_deref_str(&self) -> Option<&str>;
}

impl OptionBinIdExt for Option<BinId> {
    fn as_deref_str(&self) -> Option<&str> {
        self.as_ref().map(BinId::as_str)
    }
}

fn validate_dimensions(width: u32, height: u32) -> Result<(), CoreError> {
    if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
        return Err(CoreError::InvalidDimensions {
            width,
            height,
            max: MAX_DIMENSION,
        });
    }
    Ok(())
}

fn validate_name(raw: &str, kind: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidProjectName(format!(
            "{kind} name cannot be empty"
        )));
    }
    if trimmed.len() > MAX_PROJECT_NAME_LEN {
        return Err(CoreError::InvalidProjectName(format!(
            "{kind} name length {} exceeds max {MAX_PROJECT_NAME_LEN}",
            trimmed.len()
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CoreError::InvalidProjectName(format!(
            "{kind} name cannot contain control characters"
        )));
    }
    Ok(trimmed.to_owned())
}

fn validate_source_id(raw: &str) -> Result<String, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidProjectModel(
            "clip source_id cannot be empty".into(),
        ));
    }
    if trimmed.len() > MAX_SOURCE_ID_LEN {
        return Err(CoreError::InvalidProjectModel(format!(
            "clip source_id exceeds max length {MAX_SOURCE_ID_LEN}"
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(CoreError::InvalidProjectModel(
            "clip source_id cannot contain control characters".into(),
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
        assert_eq!(original.schema_version, PROJECT_SCHEMA_VERSION);
        assert_eq!(original.sequences.len(), 1);
        assert_eq!(original.track_count(), 2);
        assert_eq!(original.clip_count(), 0);

        let renamed = original.with_name("  My Edit  ").unwrap();
        assert_eq!(original.name, "Untitled");
        assert_eq!(original.revision, 0);
        assert_eq!(renamed.name, "My Edit");
        assert_eq!(renamed.revision, 1);
    }

    #[test]
    fn sequence_track_clip_roundtrip_and_overlap_rejection() {
        let proj = sample_project();
        let seq_id = proj.active_sequence_id.clone().unwrap();
        let v1_id = proj.sequences[0].tracks[0].id.clone();

        let clip1 = Clip::new(
            ClipId::parse("clip-1").unwrap(),
            "Intro",
            "media-001",
            Tick::ZERO,
            Tick::from_seconds_i64(5).unwrap(),
            Tick::ZERO,
        )
        .unwrap();
        let clip2 = Clip::new(
            ClipId::parse("clip-2").unwrap(),
            "Body",
            "media-002",
            Tick::from_seconds_i64(5).unwrap(),
            Tick::from_seconds_i64(10).unwrap(),
            Tick::ZERO,
        )
        .unwrap();
        let overlapping = Clip::new(
            ClipId::parse("clip-3").unwrap(),
            "Overlap",
            "media-003",
            Tick::from_seconds_i64(3).unwrap(),
            Tick::from_seconds_i64(4).unwrap(),
            Tick::ZERO,
        )
        .unwrap();

        let with_c1 = proj.with_added_clip(Some(&seq_id), &v1_id, clip1).unwrap();
        let with_c2 = with_c1
            .with_added_clip(Some(&seq_id), &v1_id, clip2)
            .unwrap();
        assert_eq!(with_c2.clip_count(), 2);
        assert!(
            with_c2
                .with_added_clip(Some(&seq_id), &v1_id, overlapping)
                .is_err()
        );

        let bytes = serde_json::to_vec(&with_c2).unwrap();
        let (decoded, migrated) = Project::from_json_bytes(&bytes).unwrap();
        assert!(migrated.is_none());
        assert_eq!(decoded, with_c2);

        let removed = with_c2
            .with_removed_clip(Some(&seq_id), &v1_id, &ClipId::parse("clip-1").unwrap())
            .unwrap();
        assert_eq!(removed.clip_count(), 1);
    }

    #[test]
    fn migrates_legacy_v1_project_to_v3() {
        let v1 = r#"{
            "schema_version": 1,
            "id": "proj-legacy",
            "name": "Legacy Cut",
            "width": 1280,
            "height": 720,
            "frame_rate": { "num": 24, "den": 1 },
            "revision": 7
        }"#;
        let (project, migrated_from) = Project::from_json_bytes(v1.as_bytes()).unwrap();
        assert_eq!(migrated_from, Some(1));
        assert_eq!(project.schema_version, PROJECT_SCHEMA_VERSION);
        assert_eq!(project.name, "Legacy Cut");
        assert_eq!(project.revision, 7);
        assert_eq!(project.sequences.len(), 1);
        assert_eq!(project.track_count(), 2);
        assert_eq!(project.sequences[0].width, 1280);
        assert!(project.bins.is_empty());
        assert!(project.media.is_empty());
    }

    #[test]
    fn migrates_legacy_v2_project_to_v3() {
        let v2 = r#"{
            "schema_version": 2,
            "id": "proj-v2",
            "name": "V2 Cut",
            "width": 1920,
            "height": 1080,
            "frame_rate": { "num": 30, "den": 1 },
            "revision": 2,
            "active_sequence_id": "seq-1",
            "sequences": [{
                "id": "seq-1",
                "name": "Main Sequence",
                "width": 1920,
                "height": 1080,
                "frame_rate": { "num": 30, "den": 1 },
                "tracks": []
            }]
        }"#;
        let (project, migrated_from) = Project::from_json_bytes(v2.as_bytes()).unwrap();
        assert_eq!(migrated_from, Some(2));
        assert_eq!(project.schema_version, PROJECT_SCHEMA_VERSION);
        assert_eq!(project.name, "V2 Cut");
        assert!(project.bins.is_empty());
        assert!(project.media.is_empty());
    }

    #[test]
    fn rejects_bin_cycles_and_orphan_media() {
        let mut p = sample_project();
        let a = BinId::parse("bin-a").unwrap();
        let b = BinId::parse("bin-b").unwrap();
        p.bins = vec![
            MediaBin::new(a.clone(), "A", Some(b.clone()), MediaLabel::None).unwrap(),
            MediaBin::new(b.clone(), "B", Some(a.clone()), MediaLabel::None).unwrap(),
        ];
        assert!(p.validate().is_err());

        let mut p2 = sample_project();
        let orphan = MediaItem::new(
            MediaId::parse("med-1").unwrap(),
            "clip.mp4",
            "clip.mp4",
            crate::media::MediaKind::Video,
            Some(BinId::parse("bin-missing").unwrap()),
            MediaLabel::None,
            MediaMetadata::default(),
            false,
            0,
        )
        .unwrap();
        p2.media.push(orphan);
        assert!(p2.validate().is_err());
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
