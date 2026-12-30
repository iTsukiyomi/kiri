//! Headless viewer playback state, JKL shuttle control, exact CFR/VFR frame stepping,
//! zoom/fullscreen state, and bounded decoded frame caching.

use std::path::{Path, PathBuf};

use kiri_core::{
    ColorMatrix, ColorRange, FrameRate, MediaId, MediaKind, PlaybackResolution, Tick,
    ViewerZoomMode,
};
use kiri_media::{
    DecodeRequest, DecodedPixelFormat, FfmpegCliBackend, FfmpegCliDecoder, FrameCacheKey,
    FrameDecoder, FrameIndex, MediaBackend,
};
use kiri_render::{FrameBuffer, yuv420p_to_rgba8};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::engine::{Engine, ensure_no_extra_keys, parse_params, to_json_value};
use crate::error::EngineError;

/// Serialized viewer state exposed by `viewer.status` and playback commands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewerState {
    pub loaded: bool,
    pub source_media_id: Option<String>,
    pub source_path: Option<String>,
    pub source_name: String,
    pub source_kind: Option<MediaKind>,
    pub source_width: u32,
    pub source_height: u32,
    pub frame_rate: FrameRate,
    pub is_vfr: bool,
    pub duration_ticks: i64,
    pub color_matrix: ColorMatrix,
    pub color_range: ColorRange,
    pub current_tick: i64,
    pub current_frame_index: i64,
    pub frame_count: i64,
    pub playing: bool,
    /// JKL shuttle multiplier (`-4`, `-2`, `-1`, `0`, `1`, `2`, `4`).
    pub shuttle_rate: i32,
    pub zoom_mode: ViewerZoomMode,
    pub fullscreen: bool,
}

impl Default for ViewerState {
    fn default() -> Self {
        Self {
            loaded: false,
            source_media_id: None,
            source_path: None,
            source_name: String::new(),
            source_kind: None,
            source_width: 0,
            source_height: 0,
            frame_rate: FrameRate::FPS_30,
            is_vfr: false,
            duration_ticks: 0,
            color_matrix: ColorMatrix::Bt709,
            color_range: ColorRange::Limited,
            current_tick: 0,
            current_frame_index: 0,
            frame_count: 0,
            playing: false,
            shuttle_rate: 0,
            zoom_mode: ViewerZoomMode::Fit,
            fullscreen: false,
        }
    }
}

/// Shuttle action accepted by `viewer.shuttle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShuttleAction {
    Reverse,
    Stop,
    Forward,
}

/// Next JKL shuttle rate after applying `action` to `current`.
#[must_use]
pub const fn next_shuttle_rate(current: i32, action: ShuttleAction) -> i32 {
    match action {
        ShuttleAction::Stop => 0,
        ShuttleAction::Forward => match current {
            1 => 2,
            2 | 4 => 4,
            _ => 1,
        },
        ShuttleAction::Reverse => match current {
            -1 => -2,
            -2 | -4 => -4,
            _ => -1,
        },
    }
}

impl Engine {
    /// Returns the current viewer playback state.
    #[must_use]
    pub const fn viewer_state(&self) -> &ViewerState {
        &self.viewer
    }

    /// Returns the active frame index (if media is loaded in the viewer).
    #[must_use]
    pub const fn viewer_frame_index(&self) -> Option<&FrameIndex> {
        self.frame_index.as_ref()
    }

    /// Clears the active viewer source (e.g. when closing a project).
    pub fn clear_viewer(&mut self) {
        self.viewer = ViewerState {
            fullscreen: self.viewer.fullscreen,
            ..ViewerState::default()
        };
        self.frame_index = None;
    }

    /// Loads a media item or direct path into the viewer and indexes its frames (incl. VFR).
    pub fn load_viewer_source(
        &mut self,
        media_id: Option<&str>,
        raw_path: Option<&str>,
    ) -> Result<ViewerState, EngineError> {
        let (mid_str, path_str, name, kind, width, height, rate, is_vfr, duration, matrix, range) =
            if let Some(mid) = media_id {
                let id = MediaId::parse(mid)?;
                let proj = self.project().ok_or(EngineError::NoProjectOpen)?;
                let item = proj.media.iter().find(|m| m.id == id).ok_or_else(|| {
                    EngineError::InvalidParams(format!("media item '{id}' not found"))
                })?;
                if item.offline || !Path::new(&item.path).is_file() {
                    return Err(EngineError::Media(kiri_media::MediaError::NotFound(
                        item.path.clone(),
                    )));
                }
                let w = item.metadata.width.unwrap_or(proj.width);
                let h = item.metadata.height.unwrap_or(proj.height);
                let fps = item.metadata.frame_rate.unwrap_or(proj.frame_rate);
                let cm = item.metadata.color_matrix.unwrap_or(if h < 720 {
                    ColorMatrix::Bt601
                } else {
                    ColorMatrix::Bt709
                });
                let cr = item.metadata.color_range.unwrap_or(ColorRange::Limited);
                (
                    Some(id.as_str().to_owned()),
                    item.path.clone(),
                    item.name.clone(),
                    item.kind,
                    w,
                    h,
                    fps,
                    item.metadata.is_vfr,
                    item.metadata.duration,
                    cm,
                    cr,
                )
            } else if let Some(p) = raw_path {
                let path = Path::new(p);
                let backend = FfmpegCliBackend::default();
                let probed = backend.probe_file(path)?;
                let name = path
                    .file_name()
                    .map_or_else(|| p.to_owned(), |n| n.to_string_lossy().into_owned());
                let w = probed.metadata.width.unwrap_or(1920);
                let h = probed.metadata.height.unwrap_or(1080);
                let fps = probed.metadata.frame_rate.unwrap_or(FrameRate::FPS_30);
                let cm = probed.metadata.color_matrix.unwrap_or(if h < 720 {
                    ColorMatrix::Bt601
                } else {
                    ColorMatrix::Bt709
                });
                let cr = probed.metadata.color_range.unwrap_or(ColorRange::Limited);
                (
                    None,
                    p.to_owned(),
                    name,
                    probed.kind,
                    w,
                    h,
                    fps,
                    probed.metadata.is_vfr,
                    probed.metadata.duration,
                    cm,
                    cr,
                )
            } else {
                return Err(EngineError::InvalidParams(
                    "provide either 'media_id' or 'path'".to_owned(),
                ));
            };

        let decoder = FfmpegCliDecoder::default();
        let index = if kind == MediaKind::Video {
            decoder.build_frame_index(Path::new(&path_str), rate, duration, is_vfr)
        } else {
            FrameIndex::constant(rate, duration)
        };
        let frame_count = index.frame_count();
        let effective_duration = index.duration().raw();

        self.viewer = ViewerState {
            loaded: true,
            source_media_id: mid_str,
            source_path: Some(path_str),
            source_name: name,
            source_kind: Some(kind),
            source_width: width,
            source_height: height,
            frame_rate: rate,
            is_vfr: index.is_vfr(),
            duration_ticks: effective_duration,
            color_matrix: matrix,
            color_range: range,
            current_tick: 0,
            current_frame_index: 0,
            frame_count,
            playing: false,
            shuttle_rate: 0,
            zoom_mode: ViewerZoomMode::Fit,
            fullscreen: self.viewer.fullscreen,
        };
        self.frame_index = Some(index);
        Ok(self.viewer.clone())
    }

    /// Updates viewer playhead position when advancing during playback in the UI.
    pub fn set_viewer_position_ticks(&mut self, tick: Tick) -> (i64, Tick) {
        let Some(index) = &self.frame_index else {
            return (0, Tick::ZERO);
        };
        let max_tick = index.duration();
        let clamped = Tick::from_raw(tick.raw().clamp(0, max_tick.raw()));
        let frame_idx = index.frame_for_tick(clamped);
        let exact_tick = index.tick_for_frame(frame_idx);
        self.viewer.current_frame_index = frame_idx;
        self.viewer.current_tick = exact_tick.raw();
        (frame_idx, exact_tick)
    }

    pub(crate) fn dispatch_viewer_load(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            #[serde(default)]
            media_id: Option<String>,
            #[serde(default)]
            path: Option<String>,
        }
        let parsed: Params = parse_params(params)?;
        let state = self.load_viewer_source(parsed.media_id.as_deref(), parsed.path.as_deref())?;
        to_json_value(&state)
    }

    pub(crate) fn dispatch_viewer_status(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        let cache_stats = self
            .frame_cache()
            .lock()
            .map_err(|_| EngineError::Internal("frame cache lock poisoned".into()))?
            .stats();
        Ok(json!({
            "viewer": self.viewer,
            "playback_resolution": self.settings().playback_resolution,
            "frame_cache": cache_stats,
        }))
    }

    pub(crate) fn dispatch_viewer_play(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        if self.viewer.loaded {
            self.viewer.playing = true;
            if self.viewer.shuttle_rate == 0 {
                self.viewer.shuttle_rate = 1;
            }
        }
        to_json_value(&self.viewer)
    }

    pub(crate) fn dispatch_viewer_pause(&mut self, params: &Value) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        self.viewer.playing = false;
        self.viewer.shuttle_rate = 0;
        to_json_value(&self.viewer)
    }

    pub(crate) fn dispatch_viewer_play_pause(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        if !self.viewer.loaded {
            return to_json_value(&self.viewer);
        }
        if self.viewer.playing {
            self.viewer.playing = false;
            self.viewer.shuttle_rate = 0;
        } else {
            self.viewer.playing = true;
            self.viewer.shuttle_rate = 1;
        }
        to_json_value(&self.viewer)
    }

    pub(crate) fn dispatch_viewer_shuttle(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            action: ShuttleAction,
        }
        let parsed: Params = parse_params(params)?;
        if !self.viewer.loaded {
            return to_json_value(&self.viewer);
        }
        let rate = next_shuttle_rate(self.viewer.shuttle_rate, parsed.action);
        self.viewer.shuttle_rate = rate;
        self.viewer.playing = rate != 0;
        to_json_value(&self.viewer)
    }

    pub(crate) fn dispatch_viewer_seek(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            #[serde(default)]
            tick: Option<i64>,
            #[serde(default)]
            frame: Option<i64>,
        }
        let parsed: Params = parse_params(params)?;
        let Some(index) = &self.frame_index else {
            return Err(EngineError::InvalidParams(
                "no media loaded in viewer".to_owned(),
            ));
        };
        let (frame_idx, tick) = match (parsed.frame, parsed.tick) {
            (Some(f), _) => {
                let clamped = f.clamp(0, (index.frame_count() - 1).max(0));
                (clamped, index.tick_for_frame(clamped))
            }
            (None, Some(t)) => {
                let clamped_t = Tick::from_raw(t.max(0));
                let idx = index.frame_for_tick(clamped_t);
                (idx, index.tick_for_frame(idx))
            }
            (None, None) => {
                return Err(EngineError::InvalidParams(
                    "provide either 'frame' or 'tick'".to_owned(),
                ));
            }
        };
        self.viewer.current_frame_index = frame_idx;
        self.viewer.current_tick = tick.raw();
        to_json_value(&self.viewer)
    }

    pub(crate) fn dispatch_viewer_step(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            frames: i64,
        }
        let parsed: Params = parse_params(params)?;
        let Some(index) = &self.frame_index else {
            return Err(EngineError::InvalidParams(
                "no media loaded in viewer".to_owned(),
            ));
        };
        let (next_idx, next_tick) =
            index.step_frame(self.viewer.current_frame_index, parsed.frames);
        self.viewer.playing = false;
        self.viewer.shuttle_rate = 0;
        self.viewer.current_frame_index = next_idx;
        self.viewer.current_tick = next_tick.raw();
        to_json_value(&self.viewer)
    }

    pub(crate) fn dispatch_viewer_set_zoom(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            mode: String,
            #[serde(default)]
            factor: Option<f32>,
        }
        let parsed: Params = parse_params(params)?;
        self.viewer.zoom_mode = match parsed.mode.as_str() {
            "fit" => ViewerZoomMode::Fit,
            "zoom" => ViewerZoomMode::zoom(parsed.factor.unwrap_or(1.0)),
            other => {
                return Err(EngineError::InvalidParams(format!(
                    "unsupported zoom mode '{other}'; expected 'fit' or 'zoom'"
                )));
            }
        };
        to_json_value(&self.viewer)
    }

    pub(crate) fn dispatch_viewer_toggle_fullscreen(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        self.viewer.fullscreen = !self.viewer.fullscreen;
        to_json_value(&self.viewer)
    }

    pub(crate) fn dispatch_viewer_frame(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            #[serde(default)]
            tick: Option<i64>,
            #[serde(default)]
            frame: Option<i64>,
            #[serde(default)]
            resolution: Option<PlaybackResolution>,
        }
        let parsed: Params = parse_params(params)?;
        if !self.viewer.loaded {
            return Err(EngineError::InvalidParams(
                "no media loaded in viewer".to_owned(),
            ));
        }
        let Some(path_str) = self.viewer.source_path.clone() else {
            return Err(EngineError::InvalidParams(
                "viewer has no source path".into(),
            ));
        };
        let Some(kind) = self.viewer.source_kind else {
            return Err(EngineError::InvalidParams(
                "viewer has no media kind".into(),
            ));
        };
        let Some(index) = &self.frame_index else {
            return Err(EngineError::InvalidParams(
                "viewer frame index missing".into(),
            ));
        };
        let (frame_idx, target_tick) = match (parsed.frame, parsed.tick) {
            (Some(f), _) => {
                let c = f.clamp(0, (index.frame_count() - 1).max(0));
                (c, index.tick_for_frame(c))
            }
            (None, Some(t)) => {
                let c = index.frame_for_tick(Tick::from_raw(t.max(0)));
                (c, index.tick_for_frame(c))
            }
            (None, None) => (
                self.viewer.current_frame_index,
                Tick::from_raw(self.viewer.current_tick),
            ),
        };
        let res = parsed
            .resolution
            .unwrap_or(self.settings().playback_resolution);
        let (tw, th) = res.scaled_dimensions(self.viewer.source_width, self.viewer.source_height);
        let key = FrameCacheKey {
            path: path_str.clone(),
            frame_index: frame_idx,
            resolution_divisor: res.divisor(),
        };

        let cache = self.frame_cache();
        let (decoded, cached) = if let Ok(mut guard) = cache.lock()
            && let Some(hit) = guard.get(&key)
        {
            (hit, true)
        } else {
            let decoder = FfmpegCliDecoder::default();
            let frame = decoder.decode_frame(&DecodeRequest {
                path: PathBuf::from(&path_str),
                kind,
                target_tick,
                frame_index: frame_idx,
                target_width: tw,
                target_height: th,
                color_matrix: self.viewer.color_matrix,
                color_range: self.viewer.color_range,
            })?;
            if let Ok(mut guard) = cache.lock() {
                guard.insert(key, frame.clone());
            }
            (frame, false)
        };

        // Shared CPU colour conversion path (matches wgpu WGSL shader pixel math).
        let rgba = match &decoded.pixels {
            DecodedPixelFormat::Rgba8(bytes) => bytes.clone(),
            DecodedPixelFormat::Yuv420p { y, u, v } => yuv420p_to_rgba8(
                y,
                u,
                v,
                decoded.width,
                decoded.height,
                decoded.color_matrix,
                decoded.color_range,
            ),
        };
        let buffer = FrameBuffer {
            width: decoded.width,
            height: decoded.height,
            tick: target_tick,
            layer_count: 1,
            pixels: rgba,
        };
        Ok(json!({
            "frame_index": frame_idx,
            "pts_ticks": target_tick.raw(),
            "width": buffer.width,
            "height": buffer.height,
            "color_matrix": decoded.color_matrix,
            "color_range": decoded.color_range,
            "resolution": res,
            "cached": cached,
            "byte_len": buffer.byte_len(),
            "checksum_fnv1a": format!("{:016x}", buffer.checksum_fnv1a()),
        }))
    }

    pub(crate) fn dispatch_viewer_cache_stats(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        let stats = self
            .frame_cache()
            .lock()
            .map_err(|_| EngineError::Internal("frame cache lock poisoned".into()))?
            .stats();
        to_json_value(&stats)
    }

    pub(crate) fn dispatch_viewer_cache_clear(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        let cache = self.frame_cache();
        let mut guard = cache
            .lock()
            .map_err(|_| EngineError::Internal("frame cache lock poisoned".into()))?;
        guard.clear();
        to_json_value(&guard.stats())
    }
}
