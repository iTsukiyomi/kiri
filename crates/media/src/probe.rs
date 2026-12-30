//! FFmpeg/FFprobe media probing (including VFR detection) and thumbnail extraction.
//!
//! All FFmpeg subprocess calls live strictly inside `crates/media` behind [`MediaBackend`]
//! so an in-process `rsmpeg` backend can replace this adapter later without changing
//! higher crates (`kiri-engine`, `kiri-ui`, `kiri-cli`).

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use kiri_core::{
    ColorMatrix, ColorRange, DEFAULT_STILL_DURATION_SECS, FrameRate, MediaKind, MediaMetadata,
    TICKS_PER_SECOND, Tick,
};
use serde::Deserialize;

use crate::discovery::{SUPPORTED_IMAGE_EXTS, normalized_extension};
use crate::error::MediaError;
use crate::thumb_cache::ThumbnailImage;

/// Maximum stdout bytes accepted from `ffprobe` (4 MiB).
const MAX_FFPROBE_STDOUT_BYTES: usize = 4 * 1024 * 1024;

/// Maximum stdout bytes accepted from `ffmpeg` thumbnail pipe (4 MiB).
const MAX_THUMB_STDOUT_BYTES: usize = 4 * 1024 * 1024;

/// Maximum stderr bytes captured for diagnostics (64 KiB).
const MAX_STDERR_BYTES: usize = 64 * 1024;

/// Timeout for a single `ffprobe` or thumbnail command in seconds.
const COMMAND_TIMEOUT_SECS: u64 = 15;

/// Maximum allowed thumbnail dimension requested in either axis.
pub const MAX_THUMB_DIMENSION: u32 = 512;

/// Number of initial video packets sampled for PTS-delta VFR detection.
const VFR_SAMPLE_PACKETS: usize = 120;

/// Result of probing a single media path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeOutcome {
    pub kind: MediaKind,
    pub metadata: MediaMetadata,
}

/// Request parameters for extracting a single thumbnail frame.
#[derive(Debug, Clone)]
pub struct ThumbnailRequest {
    pub path: PathBuf,
    pub kind: MediaKind,
    pub duration: Tick,
    pub max_width: u32,
    pub max_height: u32,
}

/// Abstraction over probing and thumbnail generation inside `kiri-media`.
pub trait MediaBackend: Send + Sync {
    /// Probes container, streams, duration, and VFR timing for `path`.
    ///
    /// # Errors
    /// Returns [`MediaError`] if the file is missing, corrupt, unsupported, or probing fails.
    fn probe_file(&self, path: &Path) -> Result<ProbeOutcome, MediaError>;

    /// Extracts an aspect-preserving RGBA8 thumbnail image for `request`.
    ///
    /// Returns `Ok(None)` for audio-only media that has no visual frame.
    ///
    /// # Errors
    /// Returns [`MediaError`] if extraction fails or the media tool is unavailable.
    fn extract_thumbnail(
        &self,
        request: &ThumbnailRequest,
    ) -> Result<Option<ThumbnailImage>, MediaError>;
}

/// Default backend invoking `ffprobe` and `ffmpeg` CLI tools safely with timeouts and byte caps.
#[derive(Debug, Clone)]
pub struct FfmpegCliBackend {
    ffprobe_bin: PathBuf,
    ffmpeg_bin: PathBuf,
}

impl Default for FfmpegCliBackend {
    fn default() -> Self {
        Self {
            ffprobe_bin: resolve_media_tool("ffprobe"),
            ffmpeg_bin: resolve_media_tool("ffmpeg"),
        }
    }
}

/// Resolves an external media binary (`ffprobe` or `ffmpeg`), tolerating stray quotes
/// in Windows `PATH` entries that break `std::process::Command`'s default lookup.
#[must_use]
pub fn resolve_media_tool(name: &str) -> PathBuf {
    let exe_name = if cfg!(windows) && !name.to_ascii_lowercase().ends_with(".exe") {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };

    if let Some(path_var) = std::env::var_os("PATH") {
        let sep = if cfg!(windows) { ';' } else { ':' };
        let path_lossy = path_var.to_string_lossy();
        for raw_entry in path_lossy.split(sep) {
            let cleaned = raw_entry.trim().trim_matches('"').trim();
            if cleaned.is_empty() {
                continue;
            }
            let candidate = Path::new(cleaned).join(&exe_name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }

    PathBuf::from(name)
}

impl FfmpegCliBackend {
    /// Creates a backend with explicit `ffprobe` and `ffmpeg` executable paths.
    #[must_use]
    pub fn with_bins(ffprobe_bin: PathBuf, ffmpeg_bin: PathBuf) -> Self {
        Self {
            ffprobe_bin,
            ffmpeg_bin,
        }
    }

    fn detect_vfr_from_packets(
        &self,
        path: &Path,
        time_base: Option<(i64, i64)>,
    ) -> Option<String> {
        let mut cmd = Command::new(&self.ffprobe_bin);
        hide_console_window(&mut cmd);
        cmd.arg("-v")
            .arg("error")
            .arg("-select_streams")
            .arg("v:0")
            .arg("-read_intervals")
            .arg(format!("%+#{VFR_SAMPLE_PACKETS}"))
            .arg("-show_entries")
            .arg("packet=pts")
            .arg("-of")
            .arg("json")
            .arg("--")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let (status_ok, stdout, _stderr) =
            run_command_capped(cmd, path, MAX_FFPROBE_STDOUT_BYTES).ok()?;
        if !status_ok {
            return None;
        }
        let parsed: FfprobePackets = serde_json::from_slice(&stdout).ok()?;
        let mut pts_list: Vec<i64> = parsed.packets.into_iter().filter_map(|p| p.pts).collect();
        if pts_list.len() < 6 {
            return None;
        }
        // Sort to handle B-frame presentation reordering.
        pts_list.sort_unstable();
        let deltas: Vec<i64> = pts_list
            .windows(2)
            .filter_map(|w| {
                let d = w[1].checked_sub(w[0])?;
                (d > 0).then_some(d)
            })
            .collect();
        detect_vfr_from_pts_deltas(&deltas, time_base)
    }
}

impl MediaBackend for FfmpegCliBackend {
    fn probe_file(&self, path: &Path) -> Result<ProbeOutcome, MediaError> {
        let file_meta = std::fs::metadata(path).map_err(|err| {
            if err.kind() == io::ErrorKind::NotFound {
                MediaError::NotFound(path.display().to_string())
            } else {
                MediaError::Io(format!("failed to stat {}: {err}", path.display()))
            }
        })?;
        if !file_meta.is_file() {
            return Err(MediaError::InvalidInput(format!(
                "path is not a regular file: {}",
                path.display()
            )));
        }
        let file_size_bytes = file_meta.len();
        if file_size_bytes == 0 {
            return Err(MediaError::ProbeFailed {
                path: path.display().to_string(),
                reason: "file is empty (0 bytes)".into(),
            });
        }

        let mut cmd = Command::new(&self.ffprobe_bin);
        hide_console_window(&mut cmd);
        cmd.arg("-v")
            .arg("error")
            .arg("-show_format")
            .arg("-show_streams")
            .arg("-of")
            .arg("json")
            .arg("--")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let (ok, stdout, stderr) = run_command_capped(cmd, path, MAX_FFPROBE_STDOUT_BYTES)?;
        if !ok {
            let reason = summarize_stderr(&stderr);
            return Err(MediaError::ProbeFailed {
                path: path.display().to_string(),
                reason,
            });
        }

        let report: FfprobeReport =
            serde_json::from_slice(&stdout).map_err(|err| MediaError::ProbeFailed {
                path: path.display().to_string(),
                reason: format!("invalid ffprobe metadata: {err}"),
            })?;

        let parsed = parse_ffprobe_report(path, file_size_bytes, &report)?;
        let mut outcome = parsed.outcome;

        if parsed.should_sample_vfr
            && !outcome.metadata.is_vfr
            && let Some(reason) = self.detect_vfr_from_packets(path, parsed.time_base)
        {
            outcome.metadata.is_vfr = true;
            outcome.metadata.vfr_reason = Some(reason);
        }

        Ok(outcome)
    }

    fn extract_thumbnail(
        &self,
        request: &ThumbnailRequest,
    ) -> Result<Option<ThumbnailImage>, MediaError> {
        if request.kind == MediaKind::Audio {
            return Ok(None);
        }
        let max_w = request.max_width.clamp(16, MAX_THUMB_DIMENSION);
        let max_h = request.max_height.clamp(16, MAX_THUMB_DIMENSION);
        if !request.path.exists() {
            return Err(MediaError::NotFound(request.path.display().to_string()));
        }

        let seek_secs = if request.kind == MediaKind::Video && request.duration.raw() > 0 {
            let dur_s = request.duration.raw() as f64 / TICKS_PER_SECOND as f64;
            if dur_s > 1.0 {
                (dur_s * 0.1).min(2.0)
            } else {
                0.0
            }
        } else {
            0.0
        };

        let first_attempt =
            run_ffmpeg_ppm(&self.ffmpeg_bin, &request.path, seek_secs, max_w, max_h);
        if let Ok(img) = first_attempt {
            return Ok(Some(img));
        }
        // Retry at frame 0 if seeking past a short/sparse keyframe produced no output.
        if seek_secs > 0.0 {
            let fallback = run_ffmpeg_ppm(&self.ffmpeg_bin, &request.path, 0.0, max_w, max_h)?;
            return Ok(Some(fallback));
        }
        first_attempt.map(Some)
    }
}

fn run_ffmpeg_ppm(
    ffmpeg_bin: &Path,
    path: &Path,
    seek_secs: f64,
    max_w: u32,
    max_h: u32,
) -> Result<ThumbnailImage, MediaError> {
    let mut cmd = Command::new(ffmpeg_bin);
    hide_console_window(&mut cmd);
    cmd.arg("-nostdin").arg("-v").arg("error");
    if seek_secs > 0.0 {
        cmd.arg("-ss").arg(format!("{seek_secs:.3}"));
    }
    let filter = format!("scale={max_w}:{max_h}:force_original_aspect_ratio=decrease");
    cmd.arg("-i")
        .arg(path)
        .arg("-frames:v")
        .arg("1")
        .arg("-vf")
        .arg(filter)
        .arg("-f")
        .arg("image2pipe")
        .arg("-vcodec")
        .arg("ppm")
        .arg("pipe:1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let (ok, stdout, stderr) = run_command_capped(cmd, path, MAX_THUMB_STDOUT_BYTES)?;
    if !ok || stdout.is_empty() {
        return Err(MediaError::ThumbnailFailed {
            path: path.display().to_string(),
            reason: summarize_stderr(&stderr),
        });
    }
    parse_ppm_p6(&stdout).map_err(|reason| MediaError::ThumbnailFailed {
        path: path.display().to_string(),
        reason,
    })
}

/// Parses a binary PPM (`P6`) image into an RGBA8 [`ThumbnailImage`].
pub fn parse_ppm_p6(bytes: &[u8]) -> Result<ThumbnailImage, String> {
    let mut idx = 0_usize;
    let magic = next_ppm_token(bytes, &mut idx)?;
    if magic != b"P6" {
        return Err("expected PPM P6 header".into());
    }
    let width_tok = next_ppm_token(bytes, &mut idx)?;
    let height_tok = next_ppm_token(bytes, &mut idx)?;
    let maxval_tok = next_ppm_token(bytes, &mut idx)?;

    let width: u32 = std::str::from_utf8(width_tok)
        .map_err(|_| "invalid PPM width".to_owned())?
        .parse()
        .map_err(|_| "invalid PPM width integer".to_owned())?;
    let height: u32 = std::str::from_utf8(height_tok)
        .map_err(|_| "invalid PPM height".to_owned())?
        .parse()
        .map_err(|_| "invalid PPM height integer".to_owned())?;
    let maxval: u32 = std::str::from_utf8(maxval_tok)
        .map_err(|_| "invalid PPM maxval".to_owned())?
        .parse()
        .map_err(|_| "invalid PPM maxval integer".to_owned())?;

    if width == 0 || height == 0 || width > MAX_THUMB_DIMENSION || height > MAX_THUMB_DIMENSION {
        return Err(format!("PPM dimensions {width}x{height} out of bounds"));
    }
    if maxval != 255 {
        return Err(format!("unsupported PPM maxval {maxval}"));
    }
    if idx >= bytes.len() {
        return Err("truncated PPM pixel data".into());
    }
    // Single whitespace separator after maxval.
    idx += 1;

    let pixel_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "PPM pixel count overflow".to_owned())?;
    let rgb_len = pixel_count
        .checked_mul(3)
        .ok_or_else(|| "PPM RGB byte length overflow".to_owned())?;
    let Some(rgb) = bytes.get(idx..idx.saturating_add(rgb_len)) else {
        return Err("PPM pixel buffer is truncated".into());
    };

    let rgba_len = pixel_count
        .checked_mul(4)
        .ok_or_else(|| "RGBA buffer length overflow".to_owned())?;
    let mut rgba = Vec::with_capacity(rgba_len);
    for chunk in rgb.as_chunks::<3>().0 {
        rgba.push(chunk[0]);
        rgba.push(chunk[1]);
        rgba.push(chunk[2]);
        rgba.push(255);
    }

    Ok(ThumbnailImage {
        width,
        height,
        rgba,
    })
}

fn next_ppm_token<'a>(bytes: &'a [u8], idx: &mut usize) -> Result<&'a [u8], String> {
    while *idx < bytes.len() {
        let b = bytes[*idx];
        if b.is_ascii_whitespace() {
            *idx += 1;
        } else if b == b'#' {
            while *idx < bytes.len() && bytes[*idx] != b'\n' {
                *idx += 1;
            }
        } else {
            break;
        }
    }
    let start = *idx;
    while *idx < bytes.len() && !bytes[*idx].is_ascii_whitespace() && bytes[*idx] != b'#' {
        *idx += 1;
    }
    if *idx == start {
        return Err("unexpected end of PPM header".into());
    }
    Ok(&bytes[start..*idx])
}

#[derive(Debug, Deserialize)]
struct FfprobeReport {
    #[serde(default)]
    streams: Vec<FfprobeStream>,
    #[serde(default)]
    format: Option<FfprobeFormat>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    #[serde(default)]
    format_name: Option<String>,
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    bit_rate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    #[serde(default)]
    codec_type: Option<String>,
    #[serde(default)]
    codec_name: Option<String>,
    #[serde(default)]
    pix_fmt: Option<String>,
    #[serde(default)]
    color_space: Option<String>,
    #[serde(default)]
    color_range: Option<String>,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    #[serde(default)]
    r_frame_rate: Option<String>,
    #[serde(default)]
    avg_frame_rate: Option<String>,
    #[serde(default)]
    time_base: Option<String>,
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    nb_frames: Option<String>,
    #[serde(default)]
    channels: Option<u32>,
    #[serde(default)]
    sample_rate: Option<String>,
    #[serde(default)]
    bit_rate: Option<String>,
    #[serde(default)]
    tags: Option<FfprobeTags>,
    #[serde(default)]
    side_data_list: Vec<FfprobeSideData>,
}

#[derive(Debug, Deserialize)]
struct FfprobeTags {
    #[serde(default)]
    rotate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeSideData {
    #[serde(default)]
    rotation: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct FfprobePackets {
    #[serde(default)]
    packets: Vec<FfprobePacket>,
}

#[derive(Debug, Deserialize)]
struct FfprobePacket {
    #[serde(default)]
    pts: Option<i64>,
}

struct ParsedFfprobe {
    outcome: ProbeOutcome,
    time_base: Option<(i64, i64)>,
    should_sample_vfr: bool,
}

fn parse_ffprobe_report(
    path: &Path,
    file_size_bytes: u64,
    report: &FfprobeReport,
) -> Result<ParsedFfprobe, MediaError> {
    let video = report
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("video"));
    let audio = report
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("audio"));

    if video.is_none() && audio.is_none() {
        return Err(MediaError::ProbeFailed {
            path: path.display().to_string(),
            reason: "no video or audio streams found".into(),
        });
    }

    let ext = normalized_extension(path).unwrap_or_default();
    let format_name = report.format.as_ref().and_then(|f| f.format_name.clone());
    let is_still_ext = SUPPORTED_IMAGE_EXTS.contains(&ext.as_str());
    let is_single_frame_image = video.is_some()
        && audio.is_none()
        && (is_still_ext
            || format_name
                .as_deref()
                .is_some_and(|f| f.contains("image2") || f.ends_with("_pipe"))
            || video
                .and_then(|v| v.nb_frames.as_deref())
                .is_some_and(|n| n == "1"));

    let kind = if is_single_frame_image && ext != "gif" {
        MediaKind::Image
    } else if video.is_some() {
        MediaKind::Video
    } else {
        MediaKind::Audio
    };

    let mut meta = MediaMetadata {
        container: format_name,
        file_size_bytes,
        has_video: video.is_some(),
        has_audio: audio.is_some(),
        ..MediaMetadata::default()
    };

    if let Some(a) = audio {
        meta.audio_codec = a.codec_name.clone();
        meta.audio_channels = a.channels;
        meta.audio_sample_rate = a.sample_rate.as_deref().and_then(|s| s.parse::<u32>().ok());
    }

    let mut time_base = None;
    let mut should_sample_vfr = false;

    if let Some(v) = video {
        meta.video_codec = v.codec_name.clone();
        meta.pixel_format = v.pix_fmt.clone();
        meta.width = v.width.filter(|&w| w > 0);
        meta.height = v.height.filter(|&h| h > 0);
        let height_val = meta.height.unwrap_or(1080);
        meta.color_matrix = Some(classify_color_matrix(v.color_space.as_deref(), height_val));
        meta.color_range = Some(classify_color_range(
            v.color_range.as_deref(),
            v.pix_fmt.as_deref(),
        ));
        meta.rotation_deg = v
            .side_data_list
            .iter()
            .find_map(|sd| sd.rotation)
            .or_else(|| {
                v.tags
                    .as_ref()
                    .and_then(|t| t.rotate.as_deref())
                    .and_then(|r| r.parse::<i32>().ok())
            })
            .unwrap_or(0);
        time_base = v.time_base.as_deref().and_then(parse_rational_i64);

        if kind == MediaKind::Video {
            let r_rate = v.r_frame_rate.as_deref().and_then(parse_frame_rate);
            let avg_rate = v.avg_frame_rate.as_deref().and_then(parse_frame_rate);
            meta.r_frame_rate = r_rate;
            meta.avg_frame_rate = avg_rate;
            meta.frame_rate = avg_rate.or(r_rate);

            if let (Some(r), Some(avg)) = (r_rate, avg_rate)
                && rates_indicate_vfr(r, avg)
            {
                meta.is_vfr = true;
                meta.vfr_reason = Some(format!("nominal {} differs from average {}", r, avg));
            }
            should_sample_vfr = true;
        }
    }

    let raw_duration_str = report
        .format
        .as_ref()
        .and_then(|f| f.duration.as_deref())
        .or_else(|| video.and_then(|v| v.duration.as_deref()))
        .or_else(|| audio.and_then(|a| a.duration.as_deref()));

    meta.duration = if kind == MediaKind::Image {
        Tick::from_seconds_i64(DEFAULT_STILL_DURATION_SECS).unwrap_or(Tick::ZERO)
    } else if let Some(ds) = raw_duration_str {
        parse_seconds_to_tick(ds).unwrap_or(Tick::ZERO)
    } else {
        Tick::ZERO
    };

    meta.bitrate_bps = report
        .format
        .as_ref()
        .and_then(|f| f.bit_rate.as_deref())
        .or_else(|| video.and_then(|v| v.bit_rate.as_deref()))
        .or_else(|| audio.and_then(|a| a.bit_rate.as_deref()))
        .and_then(|s| s.parse::<u64>().ok());

    Ok(ParsedFfprobe {
        outcome: ProbeOutcome {
            kind,
            metadata: meta,
        },
        time_base,
        should_sample_vfr,
    })
}

/// Maps an FFprobe `color_space` tag (or height fallback) to Kiri's [`ColorMatrix`].
#[must_use]
pub fn classify_color_matrix(raw: Option<&str>, height: u32) -> ColorMatrix {
    if let Some(tag) = raw.map(|s| s.trim().to_ascii_lowercase()) {
        if tag.contains("2020") {
            return ColorMatrix::Bt2020;
        }
        if tag.contains("709") {
            return ColorMatrix::Bt709;
        }
        if tag.contains("601")
            || tag.contains("470")
            || tag.contains("smpte170m")
            || tag.contains("fcc")
        {
            return ColorMatrix::Bt601;
        }
    }
    if height < 720 {
        ColorMatrix::Bt601
    } else if height > 2160 {
        ColorMatrix::Bt2020
    } else {
        ColorMatrix::Bt709
    }
}

/// Maps an FFprobe `color_range` tag (or `yuvj*` pixel format) to Kiri's [`ColorRange`].
#[must_use]
pub fn classify_color_range(raw: Option<&str>, pix_fmt: Option<&str>) -> ColorRange {
    if let Some(tag) = raw.map(|s| s.trim().to_ascii_lowercase()) {
        if tag == "pc" || tag == "jpeg" || tag == "full" {
            return ColorRange::Full;
        }
        if tag == "tv" || tag == "mpeg" || tag == "limited" {
            return ColorRange::Limited;
        }
    }
    if pix_fmt.is_some_and(|p| p.starts_with("yuvj")) {
        ColorRange::Full
    } else {
        ColorRange::Limited
    }
}

/// Exact integer comparison between `r_frame_rate` and `avg_frame_rate` (> 1% mismatch => VFR).
#[must_use]
pub fn rates_indicate_vfr(r: FrameRate, avg: FrameRate) -> bool {
    let lhs = u128::from(r.num()) * u128::from(avg.den());
    let rhs = u128::from(avg.num()) * u128::from(r.den());
    let max_val = lhs.max(rhs);
    if max_val == 0 {
        return false;
    }
    let diff = lhs.abs_diff(rhs);
    diff.saturating_mul(100) > max_val
}

/// Detects variable frame rate from sorted presentation-timestamp deltas.
///
/// Requires at least 5 positive deltas and >= 2 outliers deviating > 12% from the median
/// so a single trailing/rounding packet never causes a false positive.
#[must_use]
pub fn detect_vfr_from_pts_deltas(deltas: &[i64], time_base: Option<(i64, i64)>) -> Option<String> {
    if deltas.len() < 5 {
        return None;
    }
    let mut sorted = deltas.to_vec();
    sorted.sort_unstable();
    let median = sorted[sorted.len() / 2];
    if median <= 0 {
        return None;
    }
    let threshold_low = (i128::from(median) * 88) / 100;
    let threshold_high = (i128::from(median) * 112) / 100;
    let outliers = deltas
        .iter()
        .filter(|&&d| {
            let di = i128::from(d);
            di < threshold_low || di > threshold_high
        })
        .count();

    if outliers >= 2 {
        let min_d = sorted[0];
        let max_d = sorted[sorted.len() - 1];
        if let Some((tb_num, tb_den)) = time_base
            && tb_num > 0
            && tb_den > 0
        {
            let min_ms = (f64::from(min_d as i32) * tb_num as f64 * 1000.0) / tb_den as f64;
            let max_ms = (f64::from(max_d as i32) * tb_num as f64 * 1000.0) / tb_den as f64;
            return Some(format!(
                "frame spacing varies ({min_ms:.1}–{max_ms:.1} ms across {} packets)",
                deltas.len()
            ));
        }
        return Some(format!(
            "frame spacing varies ({min_d}–{max_d} ticks across {} packets)",
            deltas.len()
        ));
    }
    None
}

/// Parses a rational string like `"30000/1001"` or `"25"` into a reduced [`FrameRate`].
#[must_use]
pub fn parse_frame_rate(raw: &str) -> Option<FrameRate> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "0/0" || trimmed.eq_ignore_ascii_case("N/A") {
        return None;
    }
    let (num_s, den_s) = match trimmed.split_once('/') {
        Some((n, d)) => (n.trim(), d.trim()),
        None => (trimmed, "1"),
    };
    let num: u64 = num_s.parse().ok()?;
    let den: u64 = den_s.parse().ok()?;
    if num == 0 || den == 0 {
        return None;
    }
    let g = gcd_u64(num, den);
    let rnum = u32::try_from(num / g).ok()?;
    let rden = u32::try_from(den / g).ok()?;
    FrameRate::new(rnum, rden).ok()
}

fn parse_rational_i64(raw: &str) -> Option<(i64, i64)> {
    let (n, d) = raw.trim().split_once('/')?;
    let num = n.trim().parse::<i64>().ok()?;
    let den = d.trim().parse::<i64>().ok()?;
    (num > 0 && den > 0).then_some((num, den))
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

/// Parses a decimal seconds string (e.g. `"12.500000"`) into an exact integer [`Tick`].
/// Uses integer string parsing (zero float rounding error for exact decimals).
#[must_use]
pub fn parse_seconds_to_tick(raw: &str) -> Option<Tick> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("N/A") || trimmed.starts_with('-') {
        return None;
    }
    let (whole_s, frac_s) = trimmed.split_once('.').unwrap_or((trimmed, ""));
    let whole = whole_s.parse::<i128>().ok()?;
    let mut frac_ticks = 0_i128;
    if !frac_s.is_empty() {
        let take_digits = frac_s.len().min(12);
        let digits = &frac_s[..take_digits];
        if !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let frac_val = digits.parse::<i128>().ok()?;
        let scale = 10_i128.checked_pow(u32::try_from(take_digits).ok()?)?;
        frac_ticks = frac_val
            .checked_mul(i128::from(TICKS_PER_SECOND))?
            .checked_div(scale)?;
    }
    let total = whole
        .checked_mul(i128::from(TICKS_PER_SECOND))?
        .checked_add(frac_ticks)?;
    i64::try_from(total).ok().map(Tick::from_raw)
}

fn summarize_stderr(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return "unreadable or unsupported media file".into();
    }
    trimmed
        .lines()
        .find(|line| !line.trim().is_empty())
        .map_or_else(
            || "unreadable media file".into(),
            |line| line.trim().to_owned(),
        )
}

fn run_command_capped(
    mut cmd: Command,
    path: &Path,
    max_stdout_bytes: usize,
) -> Result<(bool, Vec<u8>, Vec<u8>), MediaError> {
    let mut child = cmd.spawn().map_err(|err| MediaError::ToolUnavailable {
        tool: cmd.get_program().to_string_lossy().into_owned(),
        reason: err.to_string(),
    })?;

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    let stdout_handle = thread::spawn(move || read_capped_stream(stdout_pipe, max_stdout_bytes));
    let stderr_handle = thread::spawn(move || read_capped_stream(stderr_pipe, MAX_STDERR_BYTES));

    let deadline = Instant::now() + Duration::from_secs(COMMAND_TIMEOUT_SECS);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(MediaError::Timeout {
                        path: path.display().to_string(),
                        secs: COMMAND_TIMEOUT_SECS,
                    });
                }
                thread::sleep(Duration::from_millis(8));
            }
            Err(err) => {
                let _ = child.kill();
                return Err(MediaError::Io(format!(
                    "failed waiting on media tool: {err}"
                )));
            }
        }
    };

    let stdout = stdout_handle.join().unwrap_or_default();
    let stderr = stderr_handle.join().unwrap_or_default();
    Ok((status.success(), stdout, stderr))
}

fn read_capped_stream(pipe: Option<impl Read>, max_bytes: usize) -> Vec<u8> {
    let Some(reader) = pipe else {
        return Vec::new();
    };
    let mut buf = Vec::new();
    let _ = reader.take(max_bytes as u64).read_to_end(&mut buf);
    buf
}

#[cfg(windows)]
fn hide_console_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console_window(_cmd: &mut Command) {}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn parses_seconds_rationals_and_detects_vfr() {
        assert_eq!(parse_frame_rate("30000/1001"), Some(FrameRate::FPS_29_97));
        assert_eq!(parse_frame_rate("60/2"), Some(FrameRate::FPS_30));
        assert_eq!(parse_frame_rate("0/0"), None);

        let t = parse_seconds_to_tick("2.5").unwrap();
        assert_eq!(t.raw(), TICKS_PER_SECOND * 2 + TICKS_PER_SECOND / 2);

        assert!(rates_indicate_vfr(
            FrameRate::FPS_30,
            FrameRate::new(245, 10).unwrap()
        ));
        assert!(!rates_indicate_vfr(FrameRate::FPS_30, FrameRate::FPS_29_97));

        let cfr = [3000, 3000, 3000, 3000, 3000, 3000, 3000];
        assert!(detect_vfr_from_pts_deltas(&cfr, Some((1, 90_000))).is_none());

        let vfr = [3000, 3000, 1500, 6000, 3000, 3000, 4500];
        assert!(detect_vfr_from_pts_deltas(&vfr, Some((1, 90_000))).is_some());
    }

    #[test]
    fn parses_valid_ppm_p6_and_rejects_bad() {
        let mut bytes = b"P6\n2 1\n255\n".to_vec();
        bytes.extend_from_slice(&[255, 0, 0, 0, 255, 0]);
        let img = parse_ppm_p6(&bytes).unwrap();
        assert_eq!(img.width, 2);
        assert_eq!(img.height, 1);
        assert_eq!(img.rgba, vec![255, 0, 0, 255, 0, 255, 0, 255]);
        assert!(parse_ppm_p6(b"P5\n1 1\n255\n\x00").is_err());
        assert!(parse_ppm_p6(b"P6\n2 2\n255\n\x01\x02").is_err());
    }
}
