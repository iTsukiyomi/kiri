//! Media discovery, probing (including VFR detection), image sequences,
//! thumbnail extraction, and size-limited thumbnail caching for Kiri.
//!
//! All FFmpeg/FFprobe calls are isolated behind [`MediaBackend`] inside this crate.

pub mod decoder;
pub mod discovery;
pub mod error;
pub mod jobs;
pub mod probe;
pub mod thumb_cache;

pub use decoder::{
    DEFAULT_FRAME_CACHE_BYTES, DecodeRequest, DecodedFrame, DecodedPixelFormat, FfmpegCliDecoder,
    FrameCache, FrameCacheKey, FrameCacheStats, FrameDecoder, FrameIndex, VideoStreamReader,
};
pub use discovery::{
    DiscoveryResult, ImportErrorEntry, ImportTarget, MAX_DISCOVERED_FILES, MAX_SCAN_DEPTH,
    SUPPORTED_AUDIO_EXTS, SUPPORTED_IMAGE_EXTS, SUPPORTED_VIDEO_EXTS, SequenceTarget,
    classify_extension, discover_import_targets, normalized_extension,
};
pub use error::MediaError;
pub use jobs::{
    ImportJobEvent, ImportJobHandle, ProbedImportItem, ThumbnailEvent, ThumbnailJob,
    ThumbnailWorker, probe_target, spawn_import_job,
};
pub use probe::{
    FfmpegCliBackend, MAX_THUMB_DIMENSION, MediaBackend, ProbeOutcome, ThumbnailRequest,
    classify_color_matrix, classify_color_range, detect_vfr_from_pts_deltas, parse_frame_rate,
    parse_ppm_p6, parse_seconds_to_tick, rates_indicate_vfr, resolve_media_tool,
};
pub use thumb_cache::{CacheStats, ThumbnailCache, ThumbnailImage};
