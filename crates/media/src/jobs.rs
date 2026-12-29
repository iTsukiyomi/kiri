//! Cancellable background workers for media import probing and thumbnail extraction.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

use kiri_core::{FrameRate, MediaKind, MediaMetadata, Tick};

use crate::discovery::{ImportErrorEntry, ImportTarget, SequenceTarget, discover_import_targets};
use crate::probe::{FfmpegCliBackend, MediaBackend, ThumbnailRequest};
use crate::thumb_cache::{ThumbnailCache, ThumbnailImage};

/// Probed import entry emitted by background discovery/probing workers.
#[derive(Debug, Clone)]
pub struct ProbedImportItem {
    pub name: String,
    pub path: String,
    pub kind: MediaKind,
    pub metadata: MediaMetadata,
}

/// Progress and completion events streamed from a background media import job.
#[derive(Debug, Clone)]
pub enum ImportJobEvent {
    Started {
        total: usize,
        truncated: bool,
    },
    ItemProbed {
        done: usize,
        total: usize,
        item: Box<ProbedImportItem>,
    },
    ItemFailed {
        done: usize,
        total: usize,
        error: ImportErrorEntry,
    },
    Finished {
        total: usize,
        cancelled: bool,
    },
}

/// Handle to a running background media import job.
pub struct ImportJobHandle {
    pub rx: mpsc::Receiver<ImportJobEvent>,
    cancel: Arc<AtomicBool>,
}

impl ImportJobHandle {
    /// Signals worker threads to stop after finishing their current file.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// Spawns a bounded, cancellable multi-threaded import probe job under `catch_unwind`.
pub fn spawn_import_job(
    paths: Vec<PathBuf>,
    recursive: bool,
    detect_sequences: bool,
    default_seq_fps: FrameRate,
    on_progress: Option<Arc<dyn Fn() + Send + Sync>>,
) -> Result<ImportJobHandle, std::io::Error> {
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_clone = Arc::clone(&cancel);

    thread::Builder::new()
        .name("kiri-media-import".into())
        .spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let discovery = discover_import_targets(&paths, recursive, detect_sequences);
                let total = discovery.targets.len() + discovery.errors.len();
                let _ = tx.send(ImportJobEvent::Started {
                    total,
                    truncated: discovery.truncated,
                });
                if let Some(cb) = &on_progress {
                    cb();
                }

                let done = Arc::new(AtomicUsize::new(0));
                for err in discovery.errors {
                    let cur = done.fetch_add(1, Ordering::Relaxed) + 1;
                    let _ = tx.send(ImportJobEvent::ItemFailed {
                        done: cur,
                        total,
                        error: err,
                    });
                }

                let worker_count = discovery.targets.len().clamp(1, 4);
                let queue = Arc::new(Mutex::new(discovery.targets.into_iter()));
                let backend = Arc::new(FfmpegCliBackend::default());

                let mut handles = Vec::with_capacity(worker_count);
                for _ in 0..worker_count {
                    let queue = Arc::clone(&queue);
                    let backend = Arc::clone(&backend);
                    let tx = tx.clone();
                    let cancel = Arc::clone(&cancel_clone);
                    let done = Arc::clone(&done);
                    let on_progress = on_progress.clone();
                    handles.push(thread::spawn(move || {
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            loop {
                                if cancel.load(Ordering::Relaxed) {
                                    break;
                                }
                                let next = {
                                    let Ok(mut guard) = queue.lock() else {
                                        break;
                                    };
                                    guard.next()
                                };
                                let Some(target) = next else {
                                    break;
                                };
                                let event = probe_target(backend.as_ref(), target, default_seq_fps);
                                let cur = done.fetch_add(1, Ordering::Relaxed) + 1;
                                let wrapped = match event {
                                    Ok(item) => ImportJobEvent::ItemProbed {
                                        done: cur,
                                        total,
                                        item: Box::new(item),
                                    },
                                    Err(error) => ImportJobEvent::ItemFailed {
                                        done: cur,
                                        total,
                                        error,
                                    },
                                };
                                if tx.send(wrapped).is_err() {
                                    break;
                                }
                                if let Some(cb) = &on_progress {
                                    cb();
                                }
                            }
                        }));
                    }));
                }

                for h in handles {
                    let _ = h.join();
                }

                let cancelled = cancel_clone.load(Ordering::Relaxed);
                let _ = tx.send(ImportJobEvent::Finished { total, cancelled });
                if let Some(cb) = &on_progress {
                    cb();
                }
            }));
            if outcome.is_err() {
                tracing::error!("background media import job panicked");
                let _ = tx.send(ImportJobEvent::Finished {
                    total: 0,
                    cancelled: true,
                });
            }
        })?;

    Ok(ImportJobHandle { rx, cancel })
}

/// Probes a single discovered target (file or image sequence) synchronously.
pub fn probe_target(
    backend: &dyn MediaBackend,
    target: ImportTarget,
    default_seq_fps: FrameRate,
) -> Result<ProbedImportItem, ImportErrorEntry> {
    match target {
        ImportTarget::SingleFile(path) => {
            let outcome = backend.probe_file(&path).map_err(|err| ImportErrorEntry {
                path: path.display().to_string(),
                code: "PROBE_FAILED".into(),
                message: err.to_string(),
            })?;
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            Ok(ProbedImportItem {
                name,
                path: path.display().to_string(),
                kind: outcome.kind,
                metadata: outcome.metadata,
            })
        }
        ImportTarget::ImageSequence(seq) => probe_sequence_target(backend, seq, default_seq_fps),
    }
}

fn probe_sequence_target(
    backend: &dyn MediaBackend,
    seq: SequenceTarget,
    default_seq_fps: FrameRate,
) -> Result<ProbedImportItem, ImportErrorEntry> {
    let outcome = backend
        .probe_file(&seq.first_frame_path)
        .map_err(|err| ImportErrorEntry {
            path: seq.first_frame_path.display().to_string(),
            code: "PROBE_FAILED".into(),
            message: err.to_string(),
        })?;
    let mut meta = outcome.metadata;
    meta.frame_rate = Some(default_seq_fps);
    meta.r_frame_rate = Some(default_seq_fps);
    meta.avg_frame_rate = Some(default_seq_fps);
    meta.is_vfr = false;
    meta.vfr_reason = None;
    meta.sequence_pattern = Some(seq.pattern);
    meta.sequence_start = Some(seq.start_frame);
    meta.sequence_end = Some(seq.end_frame);
    meta.sequence_frame_count = Some(seq.frame_count);
    meta.sequence_missing_frames = seq.missing_frames;
    meta.duration =
        Tick::from_frames(i64::from(seq.frame_count), default_seq_fps).unwrap_or(Tick::ZERO);
    Ok(ProbedImportItem {
        name: seq.display_name,
        path: seq.first_frame_path.display().to_string(),
        kind: MediaKind::ImageSequence,
        metadata: meta,
    })
}

/// Result emitted by the background thumbnail generator.
#[derive(Debug, Clone)]
pub enum ThumbnailEvent {
    Ready { id: String, image: ThumbnailImage },
    Unavailable { id: String, reason: String },
}

/// Request pushed into [`ThumbnailWorker`].
#[derive(Debug, Clone)]
pub struct ThumbnailJob {
    pub id: String,
    pub request: ThumbnailRequest,
}

/// Lightweight background thumbnail queue backed by [`ThumbnailCache`].
pub struct ThumbnailWorker {
    tx: mpsc::Sender<ThumbnailJob>,
    pub rx: mpsc::Receiver<ThumbnailEvent>,
    cache: Arc<Mutex<ThumbnailCache>>,
}

impl ThumbnailWorker {
    /// Creates and starts a background thumbnail worker sharing `cache`.
    pub fn spawn(
        cache: Arc<Mutex<ThumbnailCache>>,
        on_ready: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Result<Self, std::io::Error> {
        let (job_tx, job_rx) = mpsc::channel::<ThumbnailJob>();
        let (evt_tx, evt_rx) = mpsc::channel::<ThumbnailEvent>();
        let cache_for_thread = Arc::clone(&cache);
        let backend = FfmpegCliBackend::default();

        thread::Builder::new()
            .name("kiri-thumb-worker".into())
            .spawn(move || {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    while let Ok(job) = job_rx.recv() {
                        let key = ThumbnailCache::cache_key(
                            &job.request.path,
                            job.request.max_width,
                            job.request.max_height,
                        );
                        let cached = cache_for_thread.lock().ok().and_then(|mut c| c.get(&key));
                        let event = if let Some(image) = cached {
                            ThumbnailEvent::Ready { id: job.id, image }
                        } else {
                            match backend.extract_thumbnail(&job.request) {
                                Ok(Some(image)) => {
                                    if let Ok(mut c) = cache_for_thread.lock() {
                                        let _ = c.put(&key, &image);
                                    }
                                    ThumbnailEvent::Ready { id: job.id, image }
                                }
                                Ok(None) => ThumbnailEvent::Unavailable {
                                    id: job.id,
                                    reason: "no visual frame".into(),
                                },
                                Err(err) => ThumbnailEvent::Unavailable {
                                    id: job.id,
                                    reason: err.to_string(),
                                },
                            }
                        };
                        if evt_tx.send(event).is_err() {
                            break;
                        }
                        if let Some(cb) = &on_ready {
                            cb();
                        }
                    }
                }));
            })?;

        Ok(Self {
            tx: job_tx,
            rx: evt_rx,
            cache,
        })
    }

    /// Enqueues a thumbnail request without blocking.
    pub fn enqueue(&self, job: ThumbnailJob) {
        let _ = self.tx.send(job);
    }

    /// Returns a reference to the shared thumbnail cache.
    #[must_use]
    pub const fn cache(&self) -> &Arc<Mutex<ThumbnailCache>> {
        &self.cache
    }
}
