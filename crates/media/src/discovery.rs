//! Media file/folder expansion and numbered image-sequence detection.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use kiri_core::MediaKind;
use serde::{Deserialize, Serialize};

/// Maximum number of files collected in a single import operation.
pub const MAX_DISCOVERED_FILES: usize = 10_000;

/// Maximum directory recursion depth when importing folders.
pub const MAX_SCAN_DEPTH: usize = 16;

/// Supported video container extensions (lowercase, without leading dot).
pub const SUPPORTED_VIDEO_EXTS: &[&str] = &[
    "mp4", "mov", "mkv", "avi", "webm", "m4v", "mpg", "mpeg", "mxf", "mts", "m2ts", "ts", "flv",
    "wmv", "ogv", "3gp", "vob", "dv", "y4m",
];

/// Supported audio container extensions (lowercase, without leading dot).
pub const SUPPORTED_AUDIO_EXTS: &[&str] = &[
    "wav", "mp3", "aac", "m4a", "flac", "ogg", "opus", "wma", "aiff", "aif", "ac3", "eac3", "pcm",
];

/// Supported still image and image-sequence frame extensions (lowercase, without leading dot).
pub const SUPPORTED_IMAGE_EXTS: &[&str] = &[
    "png", "jpg", "jpeg", "bmp", "webp", "tif", "tiff", "tga", "exr", "dpx", "gif",
];

/// Classifies a file extension into a broad [`MediaKind`] (single image vs audio vs video).
#[must_use]
pub fn classify_extension(path: &Path) -> Option<MediaKind> {
    let ext = normalized_extension(path)?;
    if SUPPORTED_VIDEO_EXTS.contains(&ext.as_str()) {
        Some(MediaKind::Video)
    } else if SUPPORTED_AUDIO_EXTS.contains(&ext.as_str()) {
        Some(MediaKind::Audio)
    } else if SUPPORTED_IMAGE_EXTS.contains(&ext.as_str()) {
        Some(MediaKind::Image)
    } else {
        None
    }
}

/// Returns the lowercase file extension without leading dot, if present.
#[must_use]
pub fn normalized_extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
}

/// Returns `true` for OS metadata files that should be skipped during folder imports.
fn is_ignored_file_name(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        ".ds_store" | "thumbs.db" | "desktop.ini" | "ehthumbs.db"
    ) || name.starts_with("._")
}

/// A detected numbered image sequence sharing a directory, prefix, suffix, and extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SequenceTarget {
    /// Display name (e.g. `shot_[0001-0048].png`).
    pub display_name: String,
    /// First existing frame path (used for probing and offline checks).
    pub first_frame_path: PathBuf,
    /// FFmpeg-compatible printf pattern (e.g. `D:\seq\shot_%04d.png`).
    pub pattern: String,
    /// Lowest frame index found.
    pub start_frame: u32,
    /// Highest frame index found.
    pub end_frame: u32,
    /// Number of frame files actually present on disk.
    pub frame_count: u32,
    /// Number of missing frame indices between `start_frame` and `end_frame`.
    pub missing_frames: u32,
    /// Ordered list of present frame paths (for offline checking if needed).
    pub frame_paths: Vec<PathBuf>,
}

/// One discovered import target ready for probing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportTarget {
    SingleFile(PathBuf),
    ImageSequence(SequenceTarget),
}

impl ImportTarget {
    /// Primary path used for duplicate detection and error reporting.
    #[must_use]
    pub fn primary_path(&self) -> &Path {
        match self {
            Self::SingleFile(path) => path,
            Self::ImageSequence(seq) => &seq.first_frame_path,
        }
    }
}

/// Error encountered while expanding a supplied file or folder path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportErrorEntry {
    pub path: String,
    pub code: String,
    pub message: String,
}

/// Output of expanding user-provided paths into concrete files and image sequences.
#[derive(Debug, Clone, Default)]
pub struct DiscoveryResult {
    pub targets: Vec<ImportTarget>,
    pub errors: Vec<ImportErrorEntry>,
    pub truncated: bool,
}

/// Expands files and folders into importable targets, optionally collapsing image sequences.
#[must_use]
pub fn discover_import_targets(
    paths: &[PathBuf],
    recursive: bool,
    detect_sequences: bool,
) -> DiscoveryResult {
    let mut result = DiscoveryResult::default();
    let mut collected_files: Vec<PathBuf> = Vec::new();

    for raw in paths {
        if collected_files.len() >= MAX_DISCOVERED_FILES {
            result.truncated = true;
            break;
        }
        if !raw.exists() {
            result.errors.push(ImportErrorEntry {
                path: raw.display().to_string(),
                code: "NOT_FOUND".into(),
                message: "File or folder does not exist.".into(),
            });
            continue;
        }
        let meta = match fs::metadata(raw) {
            Ok(m) => m,
            Err(err) => {
                result.errors.push(ImportErrorEntry {
                    path: raw.display().to_string(),
                    code: "IO_ERROR".into(),
                    message: format!("Could not read path metadata: {err}"),
                });
                continue;
            }
        };
        if meta.is_dir() {
            scan_dir(raw, recursive, 0, &mut collected_files, &mut result);
        } else if meta.is_file() {
            collected_files.push(raw.clone());
        } else {
            result.errors.push(ImportErrorEntry {
                path: raw.display().to_string(),
                code: "UNSUPPORTED_TYPE".into(),
                message: "Path is neither a regular file nor a folder.".into(),
            });
        }
    }

    if !detect_sequences {
        result.targets = collected_files
            .into_iter()
            .map(ImportTarget::SingleFile)
            .collect();
        return result;
    }

    collapse_image_sequences(collected_files, &mut result.targets);
    result
}

fn scan_dir(
    dir: &Path,
    recursive: bool,
    depth: usize,
    out: &mut Vec<PathBuf>,
    result: &mut DiscoveryResult,
) {
    if depth > MAX_SCAN_DEPTH {
        result.errors.push(ImportErrorEntry {
            path: dir.display().to_string(),
            code: "MAX_DEPTH".into(),
            message: format!("Skipped folder deeper than {MAX_SCAN_DEPTH} levels."),
        });
        return;
    }
    let read_dir = match fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(err) => {
            result.errors.push(ImportErrorEntry {
                path: dir.display().to_string(),
                code: "IO_ERROR".into(),
                message: format!("Could not open folder: {err}"),
            });
            return;
        }
    };

    let mut entries: Vec<PathBuf> = Vec::new();
    for entry_res in read_dir {
        match entry_res {
            Ok(entry) => entries.push(entry.path()),
            Err(err) => result.errors.push(ImportErrorEntry {
                path: dir.display().to_string(),
                code: "IO_ERROR".into(),
                message: format!("Could not read folder entry: {err}"),
            }),
        }
    }
    entries.sort();

    for path in entries {
        if out.len() >= MAX_DISCOVERED_FILES {
            result.truncated = true;
            return;
        }
        if is_ignored_file_name(&path) {
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if meta.is_dir() {
            if recursive {
                scan_dir(&path, true, depth + 1, out, result);
            }
        } else if meta.is_file() && classify_extension(&path).is_some() {
            out.push(path);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SequenceKey {
    dir: PathBuf,
    prefix: String,
    ext: String,
    /// `Some(width)` when zero-padded fixed width, `None` when unpadded integer.
    pad_width: Option<usize>,
}

#[derive(Debug, Clone)]
struct ParsedFrame {
    key: SequenceKey,
    index: u32,
    path: PathBuf,
}

fn parse_sequence_frame(path: &Path) -> Option<ParsedFrame> {
    let ext = normalized_extension(path)?;
    if !SUPPORTED_IMAGE_EXTS.contains(&ext.as_str()) {
        return None;
    }
    let stem = path.file_stem()?.to_str()?;
    // Find trailing contiguous ASCII digits at the end of the file stem.
    let digit_start = stem
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |i| i + 1);
    let digits = &stem[digit_start..];
    if digits.is_empty() || digits.len() > 9 {
        return None;
    }
    let prefix = &stem[..digit_start];
    // Require either a separator (`_`, `-`, `.`) before digits, or at least 2 digits.
    let has_separator = prefix.ends_with(['_', '-', '.']);
    if !has_separator && digits.len() < 2 {
        return None;
    }
    let index = digits.parse::<u32>().ok()?;
    let pad_width = if (digits.starts_with('0') && digits.len() > 1) || digits.len() >= 3 {
        Some(digits.len())
    } else {
        None
    };
    let dir = path.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    Some(ParsedFrame {
        key: SequenceKey {
            dir,
            prefix: prefix.to_owned(),
            ext,
            pad_width,
        },
        index,
        path: path.to_path_buf(),
    })
}

fn collapse_image_sequences(files: Vec<PathBuf>, targets: &mut Vec<ImportTarget>) {
    let mut seq_groups: BTreeMap<SequenceKey, Vec<(u32, PathBuf)>> = BTreeMap::new();
    let mut non_seq: Vec<PathBuf> = Vec::new();
    // Preserve first-seen ordering by keying single files and sequences cleanly.
    for path in files {
        if let Some(parsed) = parse_sequence_frame(&path) {
            seq_groups
                .entry(parsed.key)
                .or_default()
                .push((parsed.index, parsed.path));
        } else {
            non_seq.push(path);
        }
    }

    for (key, mut frames) in seq_groups {
        frames.sort_by_key(|(idx, _)| *idx);
        frames.dedup_by_key(|(idx, _)| *idx);
        if frames.len() < 2 {
            for (_, path) in frames {
                targets.push(ImportTarget::SingleFile(path));
            }
            continue;
        }
        let Some(&(start_frame, _)) = frames.first() else {
            continue;
        };
        let Some(&(end_frame, _)) = frames.last() else {
            continue;
        };
        let first_frame_path = frames[0].1.clone();
        let frame_count = u32::try_from(frames.len()).unwrap_or(u32::MAX);
        let expected_span = end_frame.saturating_sub(start_frame).saturating_add(1);
        let missing_frames = expected_span.saturating_sub(frame_count);

        let fmt_spec = match key.pad_width {
            Some(width) => format!("%0{width}d"),
            None => "%d".to_owned(),
        };
        let pattern_file = format!("{}{fmt_spec}.{}", key.prefix, key.ext);
        let pattern = if key.dir.as_os_str().is_empty() {
            pattern_file
        } else {
            key.dir.join(pattern_file).display().to_string()
        };
        let display_name = match key.pad_width {
            Some(width) => format!(
                "{}[{start_frame:0width$}-{end_frame:0width$}].{}",
                key.prefix, key.ext
            ),
            None => format!("{}[{start_frame}-{end_frame}].{}", key.prefix, key.ext),
        };
        let frame_paths = frames.into_iter().map(|(_, p)| p).collect();

        targets.push(ImportTarget::ImageSequence(SequenceTarget {
            display_name,
            first_frame_path,
            pattern,
            start_frame,
            end_frame,
            frame_count,
            missing_frames,
            frame_paths,
        }));
    }

    for path in non_seq {
        targets.push(ImportTarget::SingleFile(path));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn classifies_supported_extensions() {
        assert_eq!(
            classify_extension(Path::new("a.MP4")),
            Some(MediaKind::Video)
        );
        assert_eq!(
            classify_extension(Path::new("b.wav")),
            Some(MediaKind::Audio)
        );
        assert_eq!(
            classify_extension(Path::new("c.Png")),
            Some(MediaKind::Image)
        );
        assert_eq!(classify_extension(Path::new("d.txt")), None);
    }

    #[test]
    fn collapses_numbered_image_sequence_and_counts_gaps() {
        let mut targets = Vec::new();
        let files = vec![
            PathBuf::from("renders/shot_0001.png"),
            PathBuf::from("renders/shot_0002.png"),
            PathBuf::from("renders/shot_0004.png"),
            PathBuf::from("renders/still.png"),
            PathBuf::from("renders/solo_0001.jpg"),
        ];
        collapse_image_sequences(files, &mut targets);

        let seq = targets.iter().find_map(|t| match t {
            ImportTarget::ImageSequence(s) => Some(s),
            ImportTarget::SingleFile(_) => None,
        });
        let seq = seq.unwrap();
        assert_eq!(seq.start_frame, 1);
        assert_eq!(seq.end_frame, 4);
        assert_eq!(seq.frame_count, 3);
        assert_eq!(seq.missing_frames, 1);
        assert_eq!(seq.display_name, "shot_[0001-0004].png");
        assert!(seq.pattern.ends_with("shot_%04d.png"));

        let singles = targets
            .iter()
            .filter(|t| matches!(t, ImportTarget::SingleFile(_)))
            .count();
        assert_eq!(singles, 2);
    }

    #[test]
    fn ignores_os_junk_and_reports_missing_paths() {
        let missing = PathBuf::from("d:/definitely_missing_kiri_test_file_12345.mp4");
        let res = discover_import_targets(&[missing], true, true);
        assert!(res.targets.is_empty());
        assert_eq!(res.errors.len(), 1);
        assert_eq!(res.errors[0].code, "NOT_FOUND");
        assert!(is_ignored_file_name(Path::new(".DS_Store")));
        assert!(is_ignored_file_name(Path::new("Thumbs.db")));
        assert!(!is_ignored_file_name(Path::new("clip.mp4")));
    }
}
