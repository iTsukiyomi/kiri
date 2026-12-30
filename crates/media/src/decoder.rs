//! Frame decoding trait, FFmpeg planar YUV420p decoder, exact CFR/VFR frame index,
//! and bounded LRU frame cache.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use kiri_core::{ColorMatrix, ColorRange, FrameRate, MediaKind, TICKS_PER_SECOND, Tick};
use serde::{Deserialize, Serialize};

use crate::error::MediaError;
use crate::probe::resolve_media_tool;

/// Default frame cache memory budget (256 MiB, respecting the 1.5 GB editing RAM cap).
pub const DEFAULT_FRAME_CACHE_BYTES: usize = 256 * 1024 * 1024;

/// Hard memory cap for a single decoded frame (64 MiB).
const MAX_SINGLE_FRAME_BYTES: usize = 64 * 1024 * 1024;

/// Maximum number of frame timestamps indexed for a VFR clip.
const MAX_VFR_INDEX_FRAMES: usize = 50_000;

/// Timeout for a single frame decode subprocess in seconds.
const DECODE_TIMEOUT_SECS: u64 = 10;

/// Pixel layout of a decoded frame returned by [`FrameDecoder`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodedPixelFormat {
    /// Planar 4:2:0 YCbCr (`Y`: `w*h`, `U`: `(w/2)*(h/2)`, `V`: `(w/2)*(h/2)`).
    Yuv420p { y: Vec<u8>, u: Vec<u8>, v: Vec<u8> },
    /// Straight RGBA8 pixels (`w*h*4`).
    Rgba8(Vec<u8>),
}

/// One decoded frame tagged with exact integer tick PTS and colour metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedFrame {
    pub width: u32,
    pub height: u32,
    pub pts: Tick,
    pub duration: Tick,
    pub frame_index: i64,
    pub pixels: DecodedPixelFormat,
    pub color_matrix: ColorMatrix,
    pub color_range: ColorRange,
}

impl DecodedFrame {
    /// Total pixel buffer size in bytes.
    #[must_use]
    pub fn byte_len(&self) -> usize {
        match &self.pixels {
            DecodedPixelFormat::Yuv420p { y, u, v } => y.len() + u.len() + v.len(),
            DecodedPixelFormat::Rgba8(rgba) => rgba.len(),
        }
    }
}

/// Frame-exact timestamp mapping supporting both constant (23.976, 29.97, 60) and VFR clips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameIndex {
    /// Constant frame rate computed with exact rational integer math.
    Constant {
        frame_rate: FrameRate,
        frame_count: i64,
        duration: Tick,
    },
    /// Variable frame rate backed by sorted real presentation timestamps.
    Variable {
        timestamps: Vec<Tick>,
        duration: Tick,
    },
}

impl FrameIndex {
    /// Constructs a CFR index clamped to at least 1 frame.
    #[must_use]
    pub fn constant(frame_rate: FrameRate, duration: Tick) -> Self {
        let count = if duration.raw() <= 0 {
            1
        } else {
            duration.to_frame_floor(frame_rate).map_or(1, |f| f.max(1))
        };
        Self::Constant {
            frame_rate,
            frame_count: count,
            duration: if duration.raw() > 0 {
                duration
            } else {
                Tick::from_frames(1, frame_rate).unwrap_or(Tick::ZERO)
            },
        }
    }

    /// Constructs a VFR index from raw unsorted timestamps (deduplicated & sorted).
    #[must_use]
    pub fn from_vfr_timestamps(mut timestamps: Vec<Tick>, duration: Tick) -> Self {
        timestamps.retain(|t| !t.is_negative());
        timestamps.sort_unstable();
        timestamps.dedup();
        if timestamps.is_empty() {
            timestamps.push(Tick::ZERO);
        }
        let dur = timestamps
            .last()
            .copied()
            .unwrap_or(Tick::ZERO)
            .max(duration);
        Self::Variable {
            timestamps,
            duration: dur,
        }
    }

    /// Total addressable frame count (`>= 1`).
    #[must_use]
    pub fn frame_count(&self) -> i64 {
        match self {
            Self::Constant { frame_count, .. } => (*frame_count).max(1),
            Self::Variable { timestamps, .. } => {
                i64::try_from(timestamps.len()).unwrap_or(i64::MAX).max(1)
            }
        }
    }

    /// Returns the total duration in integer ticks.
    #[must_use]
    pub const fn duration(&self) -> Tick {
        match self {
            Self::Constant { duration, .. } | Self::Variable { duration, .. } => *duration,
        }
    }

    /// Converts a frame index (clamped to `[0, frame_count - 1]`) to its exact [`Tick`].
    #[must_use]
    pub fn tick_for_frame(&self, index: i64) -> Tick {
        let max_idx = (self.frame_count() - 1).max(0);
        let clamped = index.clamp(0, max_idx);
        match self {
            Self::Constant { frame_rate, .. } => {
                Tick::from_frames(clamped, *frame_rate).unwrap_or(Tick::ZERO)
            }
            Self::Variable { timestamps, .. } => {
                let idx = usize::try_from(clamped).unwrap_or(0);
                timestamps.get(idx).copied().unwrap_or(Tick::ZERO)
            }
        }
    }

    /// Converts an arbitrary tick timestamp to the nearest valid frame index (floored).
    #[must_use]
    pub fn frame_for_tick(&self, tick: Tick) -> i64 {
        if tick.raw() <= 0 {
            return 0;
        }
        let max_idx = (self.frame_count() - 1).max(0);
        match self {
            Self::Constant { frame_rate, .. } => tick
                .to_frame_floor(*frame_rate)
                .map_or(0, |f| f.clamp(0, max_idx)),
            Self::Variable { timestamps, .. } => {
                let pos = timestamps.partition_point(|t| *t <= tick);
                let idx = pos.saturating_sub(1);
                i64::try_from(idx).unwrap_or(0).clamp(0, max_idx)
            }
        }
    }

    /// Steps by `delta` frames from `current_frame`, clamping cleanly at endpoints.
    #[must_use]
    pub fn step_frame(&self, current_frame: i64, delta: i64) -> (i64, Tick) {
        let max_idx = (self.frame_count() - 1).max(0);
        let next_idx = current_frame.saturating_add(delta).clamp(0, max_idx);
        (next_idx, self.tick_for_frame(next_idx))
    }

    /// Returns true if backed by real variable-frame-rate timestamps.
    #[must_use]
    pub const fn is_vfr(&self) -> bool {
        matches!(self, Self::Variable { .. })
    }
}

/// Request describing a single frame decode.
#[derive(Debug, Clone)]
pub struct DecodeRequest {
    pub path: PathBuf,
    pub kind: MediaKind,
    pub target_tick: Tick,
    pub frame_index: i64,
    pub target_width: u32,
    pub target_height: u32,
    pub color_matrix: ColorMatrix,
    pub color_range: ColorRange,
}

/// Backend abstraction for video/still frame decoding inside `kiri-media`.
///
/// An in-process `rsmpeg` decoder can replace [`FfmpegCliDecoder`] later without
/// changing `kiri-engine`, `kiri-ui`, or `kiri-cli`.
pub trait FrameDecoder: Send + Sync {
    /// Decodes a single frame matching `request`.
    ///
    /// # Errors
    /// Returns [`MediaError`] if the source is missing, corrupt, unsupported, or times out.
    fn decode_frame(&self, request: &DecodeRequest) -> Result<DecodedFrame, MediaError>;

    /// Builds a [`FrameIndex`] for `path` (probing packet PTS table when `is_vfr` is true).
    fn build_frame_index(
        &self,
        path: &Path,
        frame_rate: FrameRate,
        duration: Tick,
        is_vfr: bool,
    ) -> FrameIndex;
}

/// Default FFmpeg CLI frame decoder outputting exact planar `yuv420p` (or `rgba` for stills).
#[derive(Debug, Clone)]
pub struct FfmpegCliDecoder {
    ffmpeg_bin: PathBuf,
    ffprobe_bin: PathBuf,
}

impl Default for FfmpegCliDecoder {
    fn default() -> Self {
        Self {
            ffmpeg_bin: resolve_media_tool("ffmpeg"),
            ffprobe_bin: resolve_media_tool("ffprobe"),
        }
    }
}

impl FfmpegCliDecoder {
    /// Creates a decoder using explicit `ffmpeg` and `ffprobe` executable paths.
    #[must_use]
    pub fn with_bins(ffmpeg_bin: PathBuf, ffprobe_bin: PathBuf) -> Self {
        Self {
            ffmpeg_bin,
            ffprobe_bin,
        }
    }

    fn probe_vfr_timestamps(&self, path: &Path) -> Option<Vec<Tick>> {
        let mut cmd = Command::new(&self.ffprobe_bin);
        hide_console_window(&mut cmd);
        cmd.arg("-v")
            .arg("error")
            .arg("-select_streams")
            .arg("v:0")
            .arg("-show_entries")
            .arg("stream=time_base:packet=pts")
            .arg("-of")
            .arg("json")
            .arg("--")
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let (ok, stdout) = run_decode_capped(cmd, path, 8 * 1024 * 1024).ok()?;
        if !ok {
            return None;
        }
        #[derive(Deserialize)]
        struct Resp {
            #[serde(default)]
            streams: Vec<StreamTb>,
            #[serde(default)]
            packets: Vec<PktPts>,
        }
        #[derive(Deserialize)]
        struct StreamTb {
            #[serde(default)]
            time_base: Option<String>,
        }
        #[derive(Deserialize)]
        struct PktPts {
            #[serde(default)]
            pts: Option<i64>,
        }

        let resp: Resp = serde_json::from_slice(&stdout).ok()?;
        let tb = resp.streams.first()?.time_base.as_deref()?;
        let (num_s, den_s) = tb.split_once('/')?;
        let tb_num = i128::from(num_s.trim().parse::<i64>().ok()?);
        let tb_den = i128::from(den_s.trim().parse::<i64>().ok()?);
        if tb_num <= 0 || tb_den <= 0 {
            return None;
        }

        let mut ticks = Vec::with_capacity(resp.packets.len().min(MAX_VFR_INDEX_FRAMES));
        for pkt in resp.packets.into_iter().take(MAX_VFR_INDEX_FRAMES) {
            if let Some(pts) = pkt.pts
                && pts >= 0
                && let Some(raw_tick) = i128::from(pts)
                    .checked_mul(tb_num)
                    .and_then(|v| v.checked_mul(i128::from(TICKS_PER_SECOND)))
                    .and_then(|v| v.checked_div(tb_den))
                && let Ok(narrow) = i64::try_from(raw_tick)
            {
                ticks.push(Tick::from_raw(narrow));
            }
        }
        (!ticks.is_empty()).then_some(ticks)
    }
}

impl FrameDecoder for FfmpegCliDecoder {
    fn decode_frame(&self, request: &DecodeRequest) -> Result<DecodedFrame, MediaError> {
        if !request.path.exists() {
            return Err(MediaError::NotFound(request.path.display().to_string()));
        }
        let width = make_even(request.target_width.clamp(2, 4096));
        let height = make_even(request.target_height.clamp(2, 4096));

        let use_rgba = matches!(request.kind, MediaKind::Image | MediaKind::ImageSequence);
        let expected_bytes = if use_rgba {
            (width as usize)
                .checked_mul(height as usize)
                .and_then(|p| p.checked_mul(4))
        } else {
            let y_len = (width as usize).checked_mul(height as usize);
            let uv_len = ((width / 2) as usize).checked_mul((height / 2) as usize);
            y_len.and_then(|y| uv_len.and_then(|uv| y.checked_add(uv.saturating_mul(2))))
        }
        .ok_or_else(|| MediaError::InvalidInput("frame dimensions overflowed".into()))?;

        if expected_bytes > MAX_SINGLE_FRAME_BYTES {
            return Err(MediaError::InvalidInput(format!(
                "decoded frame size {expected_bytes} exceeds cap"
            )));
        }

        let seek_secs = if request.kind == MediaKind::Video && request.target_tick.raw() > 0 {
            request.target_tick.raw() as f64 / TICKS_PER_SECOND as f64
        } else {
            0.0
        };

        let run_once = |ss: f64| -> Result<Vec<u8>, MediaError> {
            let mut cmd = Command::new(&self.ffmpeg_bin);
            hide_console_window(&mut cmd);
            cmd.arg("-nostdin").arg("-v").arg("error");
            if ss > 0.0 {
                cmd.arg("-ss").arg(format!("{ss:.6}"));
            }
            let filter = format!("scale={width}:{height}:flags=bilinear");
            cmd.arg("-i")
                .arg(&request.path)
                .arg("-frames:v")
                .arg("1")
                .arg("-vf")
                .arg(filter)
                .arg("-f")
                .arg("rawvideo")
                .arg("-pix_fmt")
                .arg(if use_rgba { "rgba" } else { "yuv420p" })
                .arg("pipe:1")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            let (ok, stdout) = run_decode_capped(cmd, &request.path, expected_bytes + 4096)?;
            if !ok || stdout.len() < expected_bytes {
                return Err(MediaError::ProbeFailed {
                    path: request.path.display().to_string(),
                    reason: "ffmpeg returned incomplete frame data".into(),
                });
            }
            Ok(stdout)
        };

        let raw = match run_once(seek_secs) {
            Ok(buf) => buf,
            Err(_) if seek_secs > 0.0 => run_once(0.0)?,
            Err(err) => return Err(err),
        };

        let pixels = if use_rgba {
            DecodedPixelFormat::Rgba8(raw[..expected_bytes].to_vec())
        } else {
            let y_len = (width as usize) * (height as usize);
            let uv_len = ((width / 2) as usize) * ((height / 2) as usize);
            let y = raw[..y_len].to_vec();
            let u = raw[y_len..y_len + uv_len].to_vec();
            let v = raw[y_len + uv_len..y_len + uv_len * 2].to_vec();
            DecodedPixelFormat::Yuv420p { y, u, v }
        };

        Ok(DecodedFrame {
            width,
            height,
            pts: request.target_tick,
            duration: Tick::ZERO,
            frame_index: request.frame_index,
            pixels,
            color_matrix: request.color_matrix,
            color_range: request.color_range,
        })
    }

    fn build_frame_index(
        &self,
        path: &Path,
        frame_rate: FrameRate,
        duration: Tick,
        is_vfr: bool,
    ) -> FrameIndex {
        if is_vfr && let Some(timestamps) = self.probe_vfr_timestamps(path) {
            return FrameIndex::from_vfr_timestamps(timestamps, duration);
        }
        FrameIndex::constant(frame_rate, duration)
    }
}

const fn make_even(v: u32) -> u32 {
    if v % 2 == 0 { v } else { v.saturating_add(1) }
}

/// Persistent single-subprocess FFmpeg pipe streaming sequential planar `yuv420p` frames
/// with zero per-frame process startup overhead (10x–30x faster smooth playback).
pub struct VideoStreamReader {
    child: Child,
    stdout: ChildStdout,
    width: u32,
    height: u32,
    y_len: usize,
    uv_len: usize,
    frame_bytes: usize,
    next_frame_index: i64,
    color_matrix: ColorMatrix,
    color_range: ColorRange,
    pub path: String,
    pub resolution_divisor: u32,
}

impl VideoStreamReader {
    /// Starts streaming `path` continuously starting at `start_frame` / `start_tick`.
    ///
    /// # Errors
    /// Returns [`MediaError`] if `ffmpeg` cannot be started or dimensions are invalid.
    #[allow(clippy::too_many_arguments)]
    pub fn spawn(
        path: &Path,
        start_frame: i64,
        start_tick: Tick,
        target_width: u32,
        target_height: u32,
        color_matrix: ColorMatrix,
        color_range: ColorRange,
        resolution_divisor: u32,
    ) -> Result<Self, MediaError> {
        let width = make_even(target_width.clamp(2, 4096));
        let height = make_even(target_height.clamp(2, 4096));
        let y_len = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| MediaError::InvalidInput("stream width*height overflow".into()))?;
        let uv_len = ((width / 2) as usize)
            .checked_mul((height / 2) as usize)
            .ok_or_else(|| MediaError::InvalidInput("stream uv overflow".into()))?;
        let frame_bytes = y_len
            .checked_add(uv_len.saturating_mul(2))
            .ok_or_else(|| MediaError::InvalidInput("stream frame bytes overflow".into()))?;
        if frame_bytes > MAX_SINGLE_FRAME_BYTES {
            return Err(MediaError::InvalidInput("stream frame exceeds cap".into()));
        }

        let ffmpeg_bin = resolve_media_tool("ffmpeg");
        let mut cmd = Command::new(&ffmpeg_bin);
        hide_console_window(&mut cmd);
        cmd.arg("-nostdin").arg("-v").arg("error");
        if start_tick.raw() > 0 {
            let ss = start_tick.raw() as f64 / TICKS_PER_SECOND as f64;
            cmd.arg("-ss").arg(format!("{ss:.6}"));
        }
        let filter = format!("scale={width}:{height}:flags=bilinear");
        cmd.arg("-i")
            .arg(path)
            .arg("-vf")
            .arg(filter)
            .arg("-f")
            .arg("rawvideo")
            .arg("-pix_fmt")
            .arg("yuv420p")
            .arg("pipe:1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());

        let mut child = cmd.spawn().map_err(|err| MediaError::ToolUnavailable {
            tool: ffmpeg_bin.display().to_string(),
            reason: err.to_string(),
        })?;
        let Some(stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(MediaError::Io("failed to capture ffmpeg stdout".into()));
        };

        Ok(Self {
            child,
            stdout,
            width,
            height,
            y_len,
            uv_len,
            frame_bytes,
            next_frame_index: start_frame,
            color_matrix,
            color_range,
            path: path.display().to_string(),
            resolution_divisor,
        })
    }

    /// Reads the next sequential frame from the open pipe.
    /// Returns `Ok(None)` cleanly at EOF.
    pub fn read_next_frame(&mut self) -> Result<Option<DecodedFrame>, MediaError> {
        let mut buf = vec![0_u8; self.frame_bytes];
        let mut offset = 0_usize;
        while offset < self.frame_bytes {
            match self.stdout.read(&mut buf[offset..]) {
                Ok(0) => return Ok(None),
                Ok(n) => offset += n,
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(err) => {
                    return Err(MediaError::Io(format!("stream read failed: {err}")));
                }
            }
        }
        let y = buf[..self.y_len].to_vec();
        let u = buf[self.y_len..self.y_len + self.uv_len].to_vec();
        let v = buf[self.y_len + self.uv_len..self.frame_bytes].to_vec();
        let idx = self.next_frame_index;
        self.next_frame_index = self.next_frame_index.saturating_add(1);
        Ok(Some(DecodedFrame {
            width: self.width,
            height: self.height,
            pts: Tick::ZERO,
            duration: Tick::ZERO,
            frame_index: idx,
            pixels: DecodedPixelFormat::Yuv420p { y, u, v },
            color_matrix: self.color_matrix,
            color_range: self.color_range,
        }))
    }

    /// Index of the next frame that will be emitted by [`Self::read_next_frame`].
    #[must_use]
    pub const fn next_frame_index(&self) -> i64 {
        self.next_frame_index
    }
}

impl Drop for VideoStreamReader {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn run_decode_capped(
    mut cmd: Command,
    path: &Path,
    max_stdout_bytes: usize,
) -> Result<(bool, Vec<u8>), MediaError> {
    let mut child = cmd.spawn().map_err(|err| MediaError::ToolUnavailable {
        tool: cmd.get_program().to_string_lossy().into_owned(),
        reason: err.to_string(),
    })?;
    let stdout_pipe = child.stdout.take();
    let stdout_handle = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(reader) = stdout_pipe {
            let _ = reader.take(max_stdout_bytes as u64).read_to_end(&mut buf);
        }
        buf
    });

    let deadline = Instant::now() + Duration::from_secs(DECODE_TIMEOUT_SECS);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(MediaError::Timeout {
                        path: path.display().to_string(),
                        secs: DECODE_TIMEOUT_SECS,
                    });
                }
                thread::sleep(Duration::from_millis(4));
            }
            Err(err) => {
                let _ = child.kill();
                return Err(MediaError::Io(format!("wait decode failed: {err}")));
            }
        }
    };
    let stdout = stdout_handle.join().unwrap_or_default();
    Ok((status.success(), stdout))
}

#[cfg(windows)]
fn hide_console_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn hide_console_window(_cmd: &mut Command) {}

/// Cache key uniquely identifying a decoded frame at a given resolution divisor.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FrameCacheKey {
    pub path: String,
    pub frame_index: i64,
    pub resolution_divisor: u32,
}

/// Statistics reported by `viewer.cache_stats`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameCacheStats {
    pub entry_count: usize,
    pub used_bytes: usize,
    pub max_bytes: usize,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
}

struct CachedFrameEntry {
    frame: DecodedFrame,
    byte_len: usize,
    last_used: u64,
}

/// Bounded in-memory LRU cache for decoded video frames.
pub struct FrameCache {
    max_bytes: usize,
    used_bytes: usize,
    entries: HashMap<FrameCacheKey, CachedFrameEntry>,
    clock: u64,
    hits: u64,
    misses: u64,
    evictions: u64,
}

impl std::fmt::Debug for FrameCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameCache")
            .field("entry_count", &self.entries.len())
            .field("used_bytes", &self.used_bytes)
            .field("max_bytes", &self.max_bytes)
            .finish()
    }
}

impl Default for FrameCache {
    fn default() -> Self {
        Self::new(DEFAULT_FRAME_CACHE_BYTES)
    }
}

impl FrameCache {
    /// Creates a bounded frame cache with `max_bytes` capacity.
    #[must_use]
    pub fn new(max_bytes: usize) -> Self {
        Self {
            max_bytes: max_bytes.max(1024 * 1024),
            used_bytes: 0,
            entries: HashMap::new(),
            clock: 0,
            hits: 0,
            misses: 0,
            evictions: 0,
        }
    }

    /// Looks up a frame and updates its LRU recency stamp.
    pub fn get(&mut self, key: &FrameCacheKey) -> Option<DecodedFrame> {
        if let Some(entry) = self.entries.get_mut(key) {
            self.clock = self.clock.wrapping_add(1);
            entry.last_used = self.clock;
            self.hits = self.hits.saturating_add(1);
            Some(entry.frame.clone())
        } else {
            self.misses = self.misses.saturating_add(1);
            None
        }
    }

    /// Inserts a decoded frame, evicting least-recently-used entries until within `max_bytes`.
    pub fn insert(&mut self, key: FrameCacheKey, frame: DecodedFrame) {
        let size = frame.byte_len();
        if size > self.max_bytes {
            return;
        }
        if let Some(old) = self.entries.remove(&key) {
            self.used_bytes = self.used_bytes.saturating_sub(old.byte_len);
        }
        self.evict_until(self.max_bytes.saturating_sub(size));
        self.clock = self.clock.wrapping_add(1);
        self.used_bytes = self.used_bytes.saturating_add(size);
        self.entries.insert(
            key,
            CachedFrameEntry {
                frame,
                byte_len: size,
                last_used: self.clock,
            },
        );
    }

    /// Removes all cached frames.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.used_bytes = 0;
    }

    /// Updates the cache cap and evicts oldest frames if needed.
    pub fn set_max_bytes(&mut self, max_bytes: usize) {
        self.max_bytes = max_bytes.max(1024 * 1024);
        self.evict_until(self.max_bytes);
    }

    /// Returns current frame cache usage and hit/miss metrics.
    #[must_use]
    pub fn stats(&self) -> FrameCacheStats {
        FrameCacheStats {
            entry_count: self.entries.len(),
            used_bytes: self.used_bytes,
            max_bytes: self.max_bytes,
            hits: self.hits,
            misses: self.misses,
            evictions: self.evictions,
        }
    }

    fn evict_until(&mut self, target_bytes: usize) {
        while self.used_bytes > target_bytes {
            let oldest = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.last_used)
                .map(|(k, _)| k.clone());
            let Some(evict_key) = oldest else {
                break;
            };
            if let Some(removed) = self.entries.remove(&evict_key) {
                self.used_bytes = self.used_bytes.saturating_sub(removed.byte_len);
                self.evictions = self.evictions.saturating_add(1);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn frame_index_steps_accurately_for_ntsc_60_and_vfr() {
        for rate in [
            FrameRate::FPS_23_976,
            FrameRate::FPS_29_97,
            FrameRate::FPS_60,
        ] {
            let dur = Tick::from_frames(100, rate).unwrap();
            let index = FrameIndex::constant(rate, dur);
            assert_eq!(index.frame_count(), 100);
            let (f1, t1) = index.step_frame(0, 1);
            assert_eq!(f1, 1);
            assert_eq!(index.frame_for_tick(t1), 1);
            let (f_end, _) = index.step_frame(99, 5);
            assert_eq!(f_end, 99);
            let (f_start, _) = index.step_frame(0, -3);
            assert_eq!(f_start, 0);
        }

        // VFR clip with uneven real packet timestamps (0ms, 33ms, 83ms, 100ms).
        let base = TICKS_PER_SECOND / 1000;
        let vfr = FrameIndex::from_vfr_timestamps(
            vec![
                Tick::from_raw(83 * base),
                Tick::ZERO,
                Tick::from_raw(100 * base),
                Tick::from_raw(33 * base),
            ],
            Tick::from_raw(120 * base),
        );
        assert!(vfr.is_vfr());
        assert_eq!(vfr.frame_count(), 4);
        let (idx, t) = vfr.step_frame(1, 1);
        assert_eq!(idx, 2);
        assert_eq!(t.raw(), 83 * base);
        assert_eq!(vfr.frame_for_tick(Tick::from_raw(90 * base)), 2);
    }

    #[test]
    fn frame_cache_evicts_lru_entries_when_over_budget() {
        let mut cache = FrameCache::new(1024 * 1024 + 500);
        let make_frame = |idx: i64, fill: usize| DecodedFrame {
            width: 16,
            height: 16,
            pts: Tick::from_raw(idx),
            duration: Tick::ZERO,
            frame_index: idx,
            pixels: DecodedPixelFormat::Rgba8(vec![0; fill]),
            color_matrix: ColorMatrix::Bt709,
            color_range: ColorRange::Limited,
        };
        let k1 = FrameCacheKey {
            path: "a.mp4".into(),
            frame_index: 1,
            resolution_divisor: 1,
        };
        let k2 = FrameCacheKey {
            path: "a.mp4".into(),
            frame_index: 2,
            resolution_divisor: 1,
        };
        let k3 = FrameCacheKey {
            path: "a.mp4".into(),
            frame_index: 3,
            resolution_divisor: 1,
        };
        cache.insert(k1.clone(), make_frame(1, 600_000));
        cache.insert(k2.clone(), make_frame(2, 400_000));
        // Touch k1 so k2 becomes least-recently used.
        assert!(cache.get(&k1).is_some());
        cache.insert(k3.clone(), make_frame(3, 400_000));
        assert!(cache.get(&k1).is_some());
        assert!(cache.get(&k2).is_none());
        assert_eq!(cache.stats().evictions, 1);
    }
}
