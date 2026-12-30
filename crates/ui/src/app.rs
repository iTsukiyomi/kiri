//! Main Kiri workspace shell implemented on top of `kiri-engine`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::{Duration, Instant};

use egui::{
    Area, CentralPanel, ColorImage, CornerRadius, Frame, Key, Margin, Modifiers, Order, Panel,
    RichText, Stroke, TextureOptions, Vec2, ViewportCommand,
};
use egui_tiles::{Behavior, Container, Tile, Tree};
use kiri_engine::{
    AppInfo, BinId, DecodeRequest, DecodedFrame, DecodedPixelFormat, Engine, FfmpegCliDecoder,
    FrameCacheKey, FrameDecoder, ImportJobEvent, ImportJobHandle, MediaId, MediaKind, PanelId,
    ProbedImportItem, ThemeMode, ThumbnailEvent, ThumbnailJob, ThumbnailRequest, ThumbnailWorker,
    Tick, VideoStreamReader, ViewerZoomMode, now_epoch_ms, spawn_import_job, yuv420p_to_rgba8,
};
use serde_json::json;

use crate::command_palette::{CommandPaletteState, build_palette_items, draw_command_palette};
use crate::dock::{KiriTileBehavior, layout_to_tree, paint_island_borders, tree_to_layout};
use crate::history_panel::HistoryPanelAction;
use crate::icons::{Icon, icon_widget};
use crate::media_panel::{MediaClipboardMode, MediaPanelAction, MediaPanelState};
use crate::project_dialogs::{NewProjectDialogState, draw_new_project_dialog};
use crate::settings_window::{SettingsCategory, SettingsWindowState, draw_settings_window};
use crate::shortcuts::{format_binding, match_and_consume_shortcut};
use crate::theme::{
    FONT_SIZE_BODY, FONT_SIZE_SMALL, MENU_BAR_HEIGHT, RADIUS_SMALL, SPACE_0_5, SPACE_1, SPACE_1_5,
    SPACE_2, ThemeTokens, WORKSPACE_GUTTER, apply_theme, center_dialog_pos, clamp_dialog_pos,
    dialog_frame, draw_dialog_header, menu_bar_pill, menu_divider, menu_popup_frame,
    menu_row_button_enabled, resolve_is_dark,
};
use crate::viewer_gpu::{GpuYuvFrame, init_viewer_gpu};
use crate::viewer_panel::{ViewerPanelAction, ViewerPanelState, draw_viewer_panel};
use crate::welcome::{WelcomeAction, draw_welcome_screen};

/// Top menu bar menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopMenu {
    File,
    Edit,
    View,
    Help,
}

/// Action for an in-flight native OS file picker dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
enum FilePickerKind {
    Open,
    SaveAs,
    ImportFiles,
    ImportFolder,
    RelinkMedia(MediaId),
}

/// Result received from the background native file picker thread.
enum FilePickerResult {
    Picked(FilePickerKind, Vec<PathBuf>),
    Failed(String),
}

/// Request delivered to the background frame decoder worker.
struct PendingDecode {
    request: DecodeRequest,
    resolution_divisor: u32,
}

/// Result returned from the background frame decoder worker.
struct DecodeWorkerResult {
    frame_index: i64,
    resolution_divisor: u32,
    outcome: Result<DecodedFrame, String>,
}

/// Native desktop shell state. All commands, settings, history, and layout go through [`Engine`].
pub struct KiriApp {
    engine: Engine,
    tokens: ThemeTokens,
    applied_is_dark: bool,
    dock_tree: Tree<PanelId>,
    layout_dirty: bool,
    open_menu: Option<TopMenu>,
    settings_window: SettingsWindowState,
    command_palette: CommandPaletteState,
    new_project_dialog: NewProjectDialogState,
    media_state: MediaPanelState,
    viewer_state: ViewerPanelState,
    decode_tx: Option<Sender<PendingDecode>>,
    decode_rx: Option<Receiver<DecodeWorkerResult>>,
    last_playback_tick_time: Option<Instant>,
    playback_tick_pos: f64,
    import_job: Option<ImportJobHandle>,
    import_target_bin: Option<BinId>,
    import_pending_commits: Vec<ProbedImportItem>,
    thumb_worker: Option<ThumbnailWorker>,
    file_picker_rx: Option<Receiver<FilePickerResult>>,
    status_error: Option<String>,
    about_open: bool,
    about_pos: Option<egui::Pos2>,
    about_info: Option<AppInfo>,
    about_error: Option<String>,
}

impl KiriApp {
    /// Creates a new Kiri UI shell attached to the given [`Engine`] (no wgpu shader setup).
    #[must_use]
    pub fn new(ctx: &egui::Context, engine: Engine) -> Self {
        Self::new_with_wgpu(ctx, None, engine)
    }

    /// Creates a new Kiri UI shell with optional `wgpu` render state for GPU YUV->RGB video display.
    #[must_use]
    pub fn new_with_wgpu(
        ctx: &egui::Context,
        wgpu_render_state: Option<&eframe::egui_wgpu::RenderState>,
        engine: Engine,
    ) -> Self {
        let has_wgpu = if let Some(rs) = wgpu_render_state {
            init_viewer_gpu(rs);
            true
        } else {
            false
        };
        let settings = engine.settings().clone();
        let is_dark = resolve_is_dark(settings.theme, ctx.system_theme());
        let tokens =
            ThemeTokens::for_editor(settings.editor_theme, is_dark, settings.accent_color.rgb());
        apply_theme(ctx, &tokens, settings.theme, settings.ui_scale);
        let dock_tree = layout_to_tree(&settings.layout);
        Self {
            engine,
            tokens,
            applied_is_dark: is_dark,
            dock_tree,
            layout_dirty: false,
            open_menu: None,
            settings_window: SettingsWindowState::default(),
            command_palette: CommandPaletteState::default(),
            new_project_dialog: NewProjectDialogState::default(),
            media_state: MediaPanelState::default(),
            viewer_state: ViewerPanelState {
                has_wgpu,
                ..ViewerPanelState::default()
            },
            decode_tx: None,
            decode_rx: None,
            last_playback_tick_time: None,
            playback_tick_pos: 0.0,
            import_job: None,
            import_target_bin: None,
            import_pending_commits: Vec::new(),
            thumb_worker: None,
            file_picker_rx: None,
            status_error: None,
            about_open: false,
            about_pos: None,
            about_info: None,
            about_error: None,
        }
    }

    /// Dispatches any registered Kiri command ID from menus, shortcuts, palette, or panels.
    pub fn dispatch_command(&mut self, ctx: &egui::Context, command_id: &str) {
        self.open_menu = None;
        match command_id {
            "app.quit" => {
                self.engine.mark_clean_close();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            "ui.new_project" => {
                self.new_project_dialog.open_fresh();
            }
            "ui.open_project" => {
                self.spawn_file_picker(ctx, FilePickerKind::Open);
            }
            "ui.save_project" => {
                if self.engine.project().is_none() {
                    return;
                }
                if self.engine.project_path().is_some() {
                    let resp = self.engine.execute_envelope("project.save", &json!({}));
                    if resp.ok {
                        self.status_error = None;
                    } else {
                        self.record_command_error("Could not save project", resp.error);
                    }
                } else {
                    self.spawn_file_picker(ctx, FilePickerKind::SaveAs);
                }
            }
            "ui.save_as" => {
                if self.engine.project().is_none() {
                    return;
                }
                self.spawn_file_picker(ctx, FilePickerKind::SaveAs);
            }
            "ui.welcome" | "project.close" => {
                self.cancel_import_job();
                self.media_state.reset_for_project();
                self.viewer_state.reset_frame();
                let _ = self.engine.execute_envelope("project.close", &json!({}));
                self.status_error = None;
            }
            "viewer.play_pause" | "viewer.play" | "viewer.pause" => {
                let resp = self.engine.execute_envelope(command_id, &json!({}));
                if resp.ok {
                    self.playback_tick_pos = self.engine.viewer_state().current_tick as f64;
                    self.last_playback_tick_time = if self.engine.viewer_state().playing {
                        Some(Instant::now())
                    } else {
                        None
                    };
                }
            }
            "viewer.shuttle_reverse" | "viewer.shuttle_stop" | "viewer.shuttle_forward" => {
                let action = match command_id {
                    "viewer.shuttle_reverse" => "reverse",
                    "viewer.shuttle_forward" => "forward",
                    _ => "stop",
                };
                let resp = self
                    .engine
                    .execute_envelope("viewer.shuttle", &json!({ "action": action }));
                if resp.ok {
                    self.playback_tick_pos = self.engine.viewer_state().current_tick as f64;
                    self.last_playback_tick_time = if self.engine.viewer_state().playing {
                        Some(Instant::now())
                    } else {
                        None
                    };
                }
            }
            "viewer.step_back" | "viewer.step_forward" => {
                let delta = if command_id == "viewer.step_forward" {
                    1
                } else {
                    -1
                };
                let resp = self
                    .engine
                    .execute_envelope("viewer.step", &json!({ "frames": delta }));
                if resp.ok {
                    self.last_playback_tick_time = None;
                    self.request_active_viewer_frame(ctx);
                }
            }
            "viewer.toggle_fullscreen" => {
                let resp = self
                    .engine
                    .execute_envelope("viewer.toggle_fullscreen", &json!({}));
                if resp.ok {
                    let fs = self.engine.viewer_state().fullscreen;
                    ctx.send_viewport_cmd(ViewportCommand::Fullscreen(fs));
                }
            }
            "viewer.zoom_fit" => {
                let _ = self
                    .engine
                    .execute_envelope("viewer.set_zoom", &json!({ "mode": "fit" }));
            }
            "ui.import_media" => {
                if self.engine.project().is_none() {
                    return;
                }
                self.spawn_file_picker(ctx, FilePickerKind::ImportFiles);
            }
            "ui.import_folder" => {
                if self.engine.project().is_none() {
                    return;
                }
                self.spawn_file_picker(ctx, FilePickerKind::ImportFolder);
            }
            "ui.select_all_media" => {
                if self.engine.project().is_none() {
                    return;
                }
                let visible = self.media_state.visible_media_ids.clone();
                self.media_state.select_all_visible(&visible);
                if !self.engine.viewer_state().loaded
                    && let Some(first) = self.media_state.selected_media_id.clone()
                {
                    self.load_media_in_viewer(ctx, &first);
                }
            }
            "ui.copy_media" => {
                if self.engine.project().is_none() {
                    return;
                }
                let _ = self.media_state.stage_clipboard(MediaClipboardMode::Copy);
            }
            "ui.cut_media" => {
                if self.engine.project().is_none() {
                    return;
                }
                let _ = self.media_state.stage_clipboard(MediaClipboardMode::Cut);
            }
            "ui.paste_media" => {
                if self.engine.project().is_none() {
                    return;
                }
                let target_bin = self.media_state.active_bin_id.clone();
                self.paste_media_into_bin(target_bin);
            }
            "ui.delete_media" => {
                if self.engine.project().is_none() {
                    return;
                }
                let selected = self
                    .media_state
                    .selected_ids_ordered(&self.media_state.visible_media_ids);
                if selected.is_empty() {
                    return;
                }
                let ids: Vec<&str> = selected.iter().map(MediaId::as_str).collect();
                let resp = self
                    .engine
                    .execute_envelope("media.remove", &json!({ "media_ids": ids }));
                if resp.ok {
                    for id in &selected {
                        self.media_state.invalidate_media(id);
                    }
                    self.status_error = None;
                } else {
                    self.record_command_error("Could not delete media", resp.error);
                }
            }
            "media.cache_clear" => {
                let resp = self
                    .engine
                    .execute_envelope("media.cache_clear", &json!({}));
                if resp.ok {
                    self.media_state.clear_textures();
                    self.status_error = None;
                } else {
                    self.record_command_error("Could not clear thumbnail cache", resp.error);
                }
            }
            "ui.settings" => {
                self.open_settings();
            }
            "ui.command_palette" => {
                self.open_command_palette();
            }
            "ui.history" => {
                self.focus_panel(PanelId::History);
            }
            "ui.about" => {
                self.open_about();
            }
            "layout.reset" => {
                self.reset_layout();
            }
            "settings.reset" => {
                let resp = self.engine.execute_envelope("settings.reset", &json!({}));
                if resp.ok {
                    self.settings_window.sync_from(self.engine.settings());
                    self.dock_tree = layout_to_tree(&self.engine.settings().layout);
                    self.reapply_theme(ctx);
                    self.status_error = None;
                } else {
                    self.record_command_error("Could not reset settings", resp.error);
                }
            }
            "shortcuts.reset" => {
                let resp = self.engine.execute_envelope("shortcuts.reset", &json!({}));
                if resp.ok {
                    self.settings_window.sync_from(self.engine.settings());
                    self.status_error = None;
                } else {
                    self.record_command_error("Could not reset shortcuts", resp.error);
                }
            }
            "project.undo" | "project.redo" => {
                let resp = self.engine.execute_envelope(command_id, &json!({}));
                if resp.ok {
                    self.status_error = None;
                } else {
                    let msg = resp
                        .error
                        .map_or_else(|| "unknown error".to_owned(), |e| e.message);
                    self.status_error = Some(msg);
                }
            }
            other => {
                let resp = self.engine.execute_envelope(other, &json!({}));
                if resp.ok {
                    self.status_error = None;
                } else {
                    self.record_command_error(&format!("Command '{other}' failed"), resp.error);
                }
            }
        }
    }

    fn spawn_file_picker(&mut self, ctx: &egui::Context, kind: FilePickerKind) {
        if self.file_picker_rx.is_some() {
            return;
        }
        let start_dir = self
            .engine
            .project_path()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .or_else(|| {
                self.engine
                    .settings()
                    .recent_projects
                    .first()
                    .and_then(|s| Path::new(s).parent().map(Path::to_path_buf))
            })
            .filter(|p| p.is_dir());

        let default_file_name = self.engine.project().map_or_else(
            || "Untitled Project.kiri".to_owned(),
            |p| suggested_project_filename(&p.name),
        );

        let (tx, rx) = mpsc::channel();
        self.file_picker_rx = Some(rx);
        let ctx_clone = ctx.clone();

        let spawned = std::thread::Builder::new()
            .name("kiri-file-picker".into())
            .spawn(move || {
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut dialog = rfd::FileDialog::new();
                    if let Some(dir) = start_dir {
                        dialog = dialog.set_directory(dir);
                    }
                    match &kind {
                        FilePickerKind::Open => dialog
                            .add_filter("Kiri project (*.kiri)", &["kiri"])
                            .set_title("Open Kiri Project")
                            .pick_file()
                            .into_iter()
                            .collect(),
                        FilePickerKind::SaveAs => dialog
                            .add_filter("Kiri project (*.kiri)", &["kiri"])
                            .set_title("Save Kiri Project")
                            .set_file_name(default_file_name)
                            .save_file()
                            .map(ensure_kiri_extension)
                            .into_iter()
                            .collect(),
                        FilePickerKind::ImportFiles => dialog
                            .add_filter(
                                "Media files",
                                &[
                                    "mp4", "mov", "mkv", "avi", "webm", "m4v", "mpg", "mpeg",
                                    "mxf", "mts", "m2ts", "ts", "wav", "mp3", "aac", "m4a", "flac",
                                    "ogg", "opus", "aiff", "png", "jpg", "jpeg", "bmp", "webp",
                                    "tif", "tiff", "tga", "exr", "dpx", "gif",
                                ],
                            )
                            .set_title("Import Media")
                            .pick_files()
                            .unwrap_or_default(),
                        FilePickerKind::ImportFolder => dialog
                            .set_title("Import Media Folder")
                            .pick_folder()
                            .into_iter()
                            .collect(),
                        FilePickerKind::RelinkMedia(_) => dialog
                            .set_title("Relink Media File")
                            .pick_file()
                            .into_iter()
                            .collect(),
                    }
                }));
                let msg = match outcome {
                    Ok(paths) => FilePickerResult::Picked(kind, paths),
                    Err(_) => FilePickerResult::Failed(
                        "The system file dialog stopped unexpectedly.".to_owned(),
                    ),
                };
                let _ = tx.send(msg);
                ctx_clone.request_repaint();
            });

        if let Err(err) = spawned {
            self.file_picker_rx = None;
            tracing::error!(error = %err, "failed to launch file picker thread");
            self.status_error = Some(format!("Could not open file picker: {err}"));
        }
    }

    fn poll_file_picker(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.file_picker_rx else {
            return;
        };
        let result = match rx.try_recv() {
            Ok(msg) => {
                self.file_picker_rx = None;
                Some(msg)
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.file_picker_rx = None;
                Some(FilePickerResult::Failed(
                    "The system file dialog closed unexpectedly.".to_owned(),
                ))
            }
        };
        let Some(result) = result else {
            return;
        };
        match result {
            FilePickerResult::Picked(_, paths) if paths.is_empty() => {}
            FilePickerResult::Picked(FilePickerKind::Open, paths) => {
                if let Some(path) = paths.first() {
                    let path_str = path.display().to_string();
                    let resp = self
                        .engine
                        .execute_envelope("project.open", &json!({ "path": path_str }));
                    if resp.ok {
                        self.cancel_import_job();
                        self.media_state.reset_for_project();
                        self.status_error = None;
                    } else {
                        self.record_command_error("Could not open project", resp.error);
                    }
                }
            }
            FilePickerResult::Picked(FilePickerKind::SaveAs, paths) => {
                if let Some(path) = paths.first() {
                    let path_str = path.display().to_string();
                    let resp = self
                        .engine
                        .execute_envelope("project.save_as", &json!({ "path": path_str }));
                    if resp.ok {
                        self.status_error = None;
                    } else {
                        self.record_command_error("Could not save project", resp.error);
                    }
                }
            }
            FilePickerResult::Picked(
                FilePickerKind::ImportFiles | FilePickerKind::ImportFolder,
                paths,
            ) => {
                self.start_background_import(ctx, paths);
            }
            FilePickerResult::Picked(FilePickerKind::RelinkMedia(media_id), paths) => {
                if let Some(path) = paths.first() {
                    let resp = self.engine.execute_envelope(
                        "media.relink",
                        &json!({
                            "media_id": media_id.as_str(),
                            "path": path.display().to_string(),
                        }),
                    );
                    if resp.ok {
                        self.media_state.invalidate_media(&media_id);
                        self.status_error = None;
                    } else {
                        self.record_command_error("Could not relink media", resp.error);
                    }
                }
            }
            FilePickerResult::Failed(msg) => {
                tracing::error!(error = %msg, "native file picker failed");
                self.status_error = Some(msg);
            }
        }
    }

    /// Starts a cancellable multi-threaded import job for files/folders without blocking the UI.
    pub fn start_background_import(&mut self, ctx: &egui::Context, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let Some(project) = self.engine.project() else {
            return;
        };
        let default_fps = project.frame_rate;
        self.cancel_import_job();
        self.import_target_bin = self.media_state.active_bin_id.clone();
        self.import_pending_commits.clear();
        self.media_state.import_errors.clear();
        self.media_state.show_error_details = false;
        self.media_state.import_progress = Some((0, paths.len()));
        self.focus_panel(PanelId::Media);

        let ctx_clone = ctx.clone();
        let on_progress = Arc::new(move || {
            ctx_clone.request_repaint();
        });
        match spawn_import_job(paths, true, true, default_fps, Some(on_progress)) {
            Ok(handle) => {
                self.import_job = Some(handle);
            }
            Err(err) => {
                self.media_state.import_progress = None;
                self.status_error = Some(format!("Could not start media import: {err}"));
            }
        }
    }

    fn cancel_import_job(&mut self) {
        if let Some(job) = self.import_job.take() {
            job.cancel();
        }
        self.media_state.import_progress = None;
        self.flush_pending_import_commits();
    }

    fn poll_import_job(&mut self, ctx: &egui::Context) {
        let mut finished = false;
        if let Some(job) = &self.import_job {
            for _ in 0..32 {
                match job.rx.try_recv() {
                    Ok(ImportJobEvent::Started { total, truncated }) => {
                        self.media_state.import_progress = Some((0, total));
                        if truncated {
                            self.status_error = Some(
                                "Folder scan capped at 10,000 files; some files were skipped."
                                    .to_owned(),
                            );
                        }
                    }
                    Ok(ImportJobEvent::ItemProbed { done, total, item }) => {
                        self.media_state.import_progress = Some((done, total));
                        self.import_pending_commits.push(*item);
                    }
                    Ok(ImportJobEvent::ItemFailed { done, total, error }) => {
                        self.media_state.import_progress = Some((done, total));
                        self.media_state.import_errors.push(error);
                    }
                    Ok(ImportJobEvent::Finished { .. }) => {
                        finished = true;
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                }
            }
            if !finished {
                ctx.request_repaint_after(std::time::Duration::from_millis(32));
            }
        }

        if finished || self.import_pending_commits.len() >= 16 {
            self.flush_pending_import_commits();
        }
        if finished {
            self.import_job = None;
            self.media_state.import_progress = None;
        }
    }

    fn flush_pending_import_commits(&mut self) {
        if self.import_pending_commits.is_empty() || self.engine.project().is_none() {
            self.import_pending_commits.clear();
            return;
        }
        let batch = std::mem::take(&mut self.import_pending_commits);
        let items_json: Vec<serde_json::Value> = batch
            .into_iter()
            .filter_map(|item| {
                Some(json!({
                    "name": item.name,
                    "path": item.path,
                    "kind": serde_json::to_value(item.kind).ok()?,
                    "metadata": serde_json::to_value(item.metadata).ok()?,
                }))
            })
            .collect();
        if items_json.is_empty() {
            return;
        }
        let bin_val = self
            .import_target_bin
            .as_ref()
            .map_or(serde_json::Value::Null, |id| json!(id.as_str()));
        let resp = self.engine.execute_envelope(
            "media.commit_import",
            &json!({ "items": items_json, "bin_id": bin_val }),
        );
        if !resp.ok {
            self.record_command_error("Could not add imported media", resp.error);
        }
    }

    fn ensure_thumb_worker(&mut self, ctx: &egui::Context) {
        if self.thumb_worker.is_some() {
            return;
        }
        let ctx_clone = ctx.clone();
        let on_ready = Arc::new(move || {
            ctx_clone.request_repaint();
        });
        if let Ok(worker) = ThumbnailWorker::spawn(self.engine.thumbnail_cache(), Some(on_ready)) {
            self.thumb_worker = Some(worker);
        }
    }

    fn enqueue_thumbnail_requests(&mut self, ctx: &egui::Context, ids: Vec<MediaId>) {
        if ids.is_empty() {
            return;
        }
        self.ensure_thumb_worker(ctx);
        let Some(project) = self.engine.project() else {
            return;
        };
        let Some(worker) = &self.thumb_worker else {
            return;
        };
        for id in ids {
            if let Some(item) = project.media.iter().find(|m| m.id == id) {
                worker.enqueue(ThumbnailJob {
                    id: id.as_str().to_owned(),
                    request: ThumbnailRequest {
                        path: PathBuf::from(&item.path),
                        kind: item.kind,
                        duration: item.metadata.duration,
                        max_width: 192,
                        max_height: 108,
                    },
                });
            }
        }
    }

    fn poll_thumbnails(&mut self, ctx: &egui::Context) {
        let Some(worker) = &self.thumb_worker else {
            return;
        };
        for _ in 0..16 {
            match worker.rx.try_recv() {
                Ok(ThumbnailEvent::Ready { id, image }) => {
                    if let Ok(media_id) = MediaId::parse(&id) {
                        self.media_state.pending_thumbs.remove(&media_id);
                        let color_img = ColorImage::from_rgba_unmultiplied(
                            [image.width as usize, image.height as usize],
                            &image.rgba,
                        );
                        let handle = ctx.load_texture(
                            format!("kiri-thumb-{id}"),
                            color_img,
                            TextureOptions::LINEAR,
                        );
                        self.media_state.textures.insert(media_id, handle);
                    }
                }
                Ok(ThumbnailEvent::Unavailable { id, .. }) => {
                    if let Ok(media_id) = MediaId::parse(&id) {
                        self.media_state.pending_thumbs.remove(&media_id);
                        self.media_state.unavailable_thumbs.insert(media_id);
                    }
                }
                Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
            }
        }
        if let Some(project) = self.engine.project() {
            let valid: HashSet<&MediaId> = project.media.iter().map(|m| &m.id).collect();
            self.media_state.prune_textures(&valid);
        }
    }

    fn handle_os_file_drops(&mut self, ctx: &egui::Context) {
        if self.engine.project().is_none() {
            self.media_state.drop_hovered = false;
            return;
        }
        let (hovering, dropped) = ctx.input(|i| {
            let hovering = !i.raw.hovered_files.is_empty();
            let dropped: Vec<PathBuf> = i
                .raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect();
            (hovering, dropped)
        });
        self.media_state.drop_hovered = hovering;
        if !dropped.is_empty() {
            self.start_background_import(ctx, dropped);
        }
    }

    fn record_command_error(&mut self, prefix: &str, err: Option<kiri_engine::CommandError>) {
        let msg = err.map_or_else(|| "unknown error".to_owned(), |e| e.message);
        tracing::error!(error = %msg, "{prefix}");
        self.status_error = Some(format!("{prefix}: {msg}"));
    }

    /// Triggers the `app.info` engine command and opens the About dialog centered.
    pub fn open_about(&mut self) {
        self.about_open = true;
        self.about_pos = None;
        let response = self.engine.execute_envelope("app.info", &json!({}));
        if response.ok {
            match response
                .data
                .ok_or_else(|| "engine returned empty metadata".to_owned())
                .and_then(|value| {
                    serde_json::from_value::<AppInfo>(value).map_err(|e| e.to_string())
                }) {
                Ok(info) => {
                    self.about_info = Some(info);
                    self.about_error = None;
                }
                Err(msg) => {
                    tracing::error!(error = %msg, "failed to decode app.info payload");
                    self.about_info = None;
                    self.about_error = Some(format!("Could not read app metadata: {msg}"));
                }
            }
        } else {
            let msg = response
                .error
                .map_or_else(|| "unknown error".to_owned(), |e| e.message);
            tracing::error!(error = %msg, "app.info command failed");
            self.about_info = None;
            self.about_error = Some(format!("Could not read app metadata: {msg}"));
        }
    }

    /// Opens the searchable Settings window synced to current engine settings.
    pub fn open_settings(&mut self) {
        self.settings_window.open_with(self.engine.settings());
    }

    /// Opens Settings directly on a chosen category (useful for tests and screenshot checks).
    pub fn open_settings_category(&mut self, category: SettingsCategory) {
        self.settings_window.open_with(self.engine.settings());
        self.settings_window.active_category = category;
    }

    /// Opens the keyboard-driven Command Palette.
    pub fn open_command_palette(&mut self) {
        self.open_menu = None;
        self.command_palette.open();
    }

    /// Activates the tab containing `target` inside the dock tree.
    pub fn focus_panel(&mut self, target: PanelId) -> bool {
        let mut target_tile = None;
        for (tile_id, tile) in self.dock_tree.tiles.iter() {
            if matches!(tile, Tile::Pane(p) if *p == target) {
                target_tile = Some(*tile_id);
                break;
            }
        }
        let Some(target_id) = target_tile else {
            return false;
        };
        let mut changed = false;
        for (_, tile) in self.dock_tree.tiles.iter_mut() {
            if let Tile::Container(Container::Tabs(tabs)) = tile
                && tabs.children.contains(&target_id)
                && tabs.active != Some(target_id)
            {
                tabs.active = Some(target_id);
                changed = true;
            }
        }
        if changed {
            self.layout_dirty = true;
        }
        true
    }

    /// Resets the dockable panel layout through the `layout.reset` engine command.
    pub fn reset_layout(&mut self) {
        let resp = self.engine.execute_envelope("layout.reset", &json!({}));
        if resp.ok {
            self.dock_tree = layout_to_tree(&self.engine.settings().layout);
            self.layout_dirty = false;
            self.status_error = None;
        } else {
            self.record_command_error("Could not reset layout", resp.error);
        }
    }

    /// Applies a partial `settings.set` command and refreshes theme tokens live.
    pub fn apply_settings_command(&mut self, ctx: &egui::Context, params: &serde_json::Value) {
        let resp = self.engine.execute_envelope("settings.set", params);
        self.settings_window.sync_from(self.engine.settings());
        if resp.ok {
            self.reapply_theme(ctx);
            self.status_error = None;
        } else {
            self.reapply_theme(ctx);
            self.record_command_error("Could not save settings", resp.error);
        }
    }

    /// Returns whether the About dialog is currently visible.
    #[must_use]
    pub const fn is_about_open(&self) -> bool {
        self.about_open
    }

    /// Returns whether the Settings window is currently visible.
    #[must_use]
    pub const fn is_settings_open(&self) -> bool {
        self.settings_window.open
    }

    /// Returns whether the Command Palette is currently visible.
    #[must_use]
    pub const fn is_palette_open(&self) -> bool {
        self.command_palette.open
    }

    /// Returns whether the New Project dialog is currently visible.
    #[must_use]
    pub const fn is_new_project_open(&self) -> bool {
        self.new_project_dialog.open
    }

    /// Returns the active engine reference (for inspection in tests).
    #[must_use]
    pub const fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Mutable engine reference for headless/UI tests.
    pub fn engine_mut(&mut self) -> &mut Engine {
        &mut self.engine
    }

    fn reapply_theme(&mut self, ctx: &egui::Context) {
        let active = if self.settings_window.open {
            &self.settings_window.draft
        } else {
            self.engine.settings()
        };
        let is_dark = resolve_is_dark(active.theme, ctx.system_theme());
        self.tokens =
            ThemeTokens::for_editor(active.editor_theme, is_dark, active.accent_color.rgb());
        self.applied_is_dark = is_dark;
        apply_theme(ctx, &self.tokens, active.theme, active.ui_scale);
    }

    fn sync_system_theme_if_needed(&mut self, ctx: &egui::Context) {
        let active_mode = if self.settings_window.open {
            self.settings_window.draft.theme
        } else {
            self.engine.settings().theme
        };
        if active_mode == ThemeMode::System {
            let is_dark = resolve_is_dark(ThemeMode::System, ctx.system_theme());
            if is_dark != self.applied_is_dark {
                self.reapply_theme(ctx);
            }
        }
    }

    fn commit_layout_if_settled(&mut self, ui: &egui::Ui) {
        if !self.layout_dirty || ui.input(|i| i.pointer.any_down()) {
            return;
        }
        self.layout_dirty = false;
        let opts = KiriTileBehavior::new(&self.tokens, &self.engine.history_snapshot())
            .simplification_options();
        self.dock_tree.simplify(&opts);
        let Some(new_layout) = tree_to_layout(&self.dock_tree) else {
            return;
        };
        if new_layout.approx_eq(&self.engine.settings().layout, 0.001) {
            return;
        }
        let Ok(layout_json) = serde_json::to_value(&new_layout) else {
            return;
        };
        let resp = self
            .engine
            .execute_envelope("layout.set", &json!({ "layout": layout_json }));
        if !resp.ok {
            self.record_command_error("Could not save layout", resp.error);
        }
    }

    fn shortcut_label(&self, ctx: &egui::Context, command_id: &str) -> Option<String> {
        self.engine
            .effective_keymap()
            .get(command_id)
            .map(|b| format_binding(ctx, b))
    }

    fn draw_menu_bar(&mut self, ui: &mut egui::Ui) {
        let frame = Frame::new()
            .fill(self.tokens.canvas_bg)
            .inner_margin(Margin::symmetric(SPACE_1_5 as i8, SPACE_0_5 as i8));

        let mut pill_rects: [(TopMenu, egui::Rect, bool); 4] = [
            (TopMenu::File, egui::Rect::NOTHING, false),
            (TopMenu::Edit, egui::Rect::NOTHING, false),
            (TopMenu::View, egui::Rect::NOTHING, false),
            (TopMenu::Help, egui::Rect::NOTHING, false),
        ];
        let project_badge = self
            .engine
            .project()
            .map(|p| (p.name.clone(), self.engine.is_project_dirty()));

        Panel::top("menu_bar")
            .exact_size(MENU_BAR_HEIGHT)
            .show_separator_line(false)
            .frame(frame)
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    Frame::new()
                        .fill(self.tokens.accent_soft)
                        .stroke(Stroke::new(1.0, self.tokens.accent.gamma_multiply(0.35)))
                        .corner_radius(CornerRadius::same(RADIUS_SMALL))
                        .inner_margin(Margin::same(3))
                        .show(ui, |ui| {
                            let _ = icon_widget(ui, Icon::KiriMark, 15.0, self.tokens.accent);
                        });
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Kiri")
                            .strong()
                            .color(self.tokens.text_primary),
                    );
                    ui.add_space(SPACE_1_5);
                    ui.spacing_mut().item_spacing.x = 4.0;

                    let items = [
                        (TopMenu::File, "File"),
                        (TopMenu::Edit, "Edit"),
                        (TopMenu::View, "View"),
                        (TopMenu::Help, "Help"),
                    ];
                    for (idx, (menu_id, label)) in items.into_iter().enumerate() {
                        let resp =
                            menu_bar_pill(ui, label, self.open_menu == Some(menu_id), &self.tokens);
                        pill_rects[idx] = (menu_id, resp.rect, resp.hovered() || resp.clicked());
                        if resp.hovered() {
                            self.open_menu = Some(menu_id);
                        } else if resp.clicked() {
                            self.open_menu = if self.open_menu == Some(menu_id) {
                                None
                            } else {
                                Some(menu_id)
                            };
                        }
                    }

                    if let Some((name, dirty)) = &project_badge {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_space(SPACE_1);
                            if *dirty {
                                let (dot_r, _) =
                                    ui.allocate_exact_size(Vec2::splat(6.0), egui::Sense::hover());
                                ui.painter()
                                    .circle_filled(dot_r.center(), 3.0, self.tokens.accent);
                            }
                            ui.label(
                                RichText::new(name)
                                    .size(FONT_SIZE_SMALL)
                                    .color(self.tokens.text_secondary),
                            );
                        });
                    }
                });
            });

        let Some(active_menu) = self.open_menu else {
            return;
        };
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.open_menu = None;
            return;
        }
        let Some((_, anchor_rect, over_active_pill)) = pill_rects
            .iter()
            .copied()
            .find(|(m, _, _)| *m == active_menu)
        else {
            return;
        };

        let ctx = ui.ctx().clone();
        let history = self.engine.history_snapshot();
        let has_project = self.engine.project().is_some();
        let mut invoked_command: Option<&'static str> = None;

        let popup_pos = egui::pos2(anchor_rect.left(), anchor_rect.bottom() + 2.0);
        let area_resp = Area::new(egui::Id::unique("kiri_active_menu_popup"))
            .order(Order::Foreground)
            .fixed_pos(popup_pos)
            .show(ui.ctx(), |ui| {
                menu_popup_frame(&self.tokens).show(ui, |ui| match active_menu {
                    TopMenu::File => {
                        let new_sc = self.shortcut_label(&ctx, "ui.new_project");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Plus),
                            "New Project…",
                            new_sc.as_deref(),
                            true,
                            &self.tokens,
                        )
                        .clicked()
                        {
                            invoked_command = Some("ui.new_project");
                        }

                        let open_sc = self.shortcut_label(&ctx, "ui.open_project");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Folder),
                            "Open Project…",
                            open_sc.as_deref(),
                            true,
                            &self.tokens,
                        )
                        .clicked()
                        {
                            invoked_command = Some("ui.open_project");
                        }

                        menu_divider(ui, &self.tokens);

                        let import_sc = self.shortcut_label(&ctx, "ui.import_media");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Plus),
                            "Import Media…",
                            import_sc.as_deref(),
                            has_project,
                            &self.tokens,
                        )
                        .clicked()
                            && has_project
                        {
                            invoked_command = Some("ui.import_media");
                        }

                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Folder),
                            "Import Folder…",
                            None,
                            has_project,
                            &self.tokens,
                        )
                        .clicked()
                            && has_project
                        {
                            invoked_command = Some("ui.import_folder");
                        }

                        menu_divider(ui, &self.tokens);

                        let save_sc = self.shortcut_label(&ctx, "ui.save_project");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Save),
                            "Save",
                            save_sc.as_deref(),
                            has_project,
                            &self.tokens,
                        )
                        .clicked()
                            && has_project
                        {
                            invoked_command = Some("ui.save_project");
                        }

                        let save_as_sc = self.shortcut_label(&ctx, "ui.save_as");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Save),
                            "Save As…",
                            save_as_sc.as_deref(),
                            has_project,
                            &self.tokens,
                        )
                        .clicked()
                            && has_project
                        {
                            invoked_command = Some("ui.save_as");
                        }

                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Restore),
                            "Close Project",
                            None,
                            has_project,
                            &self.tokens,
                        )
                        .clicked()
                            && has_project
                        {
                            invoked_command = Some("project.close");
                        }

                        menu_divider(ui, &self.tokens);

                        let settings_sc = self.shortcut_label(&ctx, "ui.settings");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Settings),
                            "Settings…",
                            settings_sc.as_deref(),
                            true,
                            &self.tokens,
                        )
                        .clicked()
                        {
                            invoked_command = Some("ui.settings");
                        }

                        menu_divider(ui, &self.tokens);

                        let quit_sc = self.shortcut_label(&ctx, "app.quit");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Quit),
                            "Quit",
                            quit_sc.as_deref(),
                            true,
                            &self.tokens,
                        )
                        .clicked()
                        {
                            invoked_command = Some("app.quit");
                        }
                    }
                    TopMenu::Edit => {
                        let undo_sc = self.shortcut_label(&ctx, "project.undo");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Undo),
                            "Undo",
                            undo_sc.as_deref(),
                            history.can_undo,
                            &self.tokens,
                        )
                        .clicked()
                            && history.can_undo
                        {
                            invoked_command = Some("project.undo");
                        }

                        let redo_sc = self.shortcut_label(&ctx, "project.redo");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Redo),
                            "Redo",
                            redo_sc.as_deref(),
                            history.can_redo,
                            &self.tokens,
                        )
                        .clicked()
                            && history.can_redo
                        {
                            invoked_command = Some("project.redo");
                        }

                        menu_divider(ui, &self.tokens);

                        let has_sel = has_project && self.media_state.has_selection();
                        let has_clip = has_project && self.media_state.has_clipboard();
                        let has_vis = has_project && !self.media_state.visible_media_ids.is_empty();

                        let cut_sc = self.shortcut_label(&ctx, "ui.cut_media");
                        if menu_row_button_enabled(
                            ui,
                            None,
                            "Cut",
                            cut_sc.as_deref(),
                            has_sel,
                            &self.tokens,
                        )
                        .clicked()
                            && has_sel
                        {
                            invoked_command = Some("ui.cut_media");
                        }

                        let copy_sc = self.shortcut_label(&ctx, "ui.copy_media");
                        if menu_row_button_enabled(
                            ui,
                            None,
                            "Copy",
                            copy_sc.as_deref(),
                            has_sel,
                            &self.tokens,
                        )
                        .clicked()
                            && has_sel
                        {
                            invoked_command = Some("ui.copy_media");
                        }

                        let paste_sc = self.shortcut_label(&ctx, "ui.paste_media");
                        if menu_row_button_enabled(
                            ui,
                            None,
                            "Paste",
                            paste_sc.as_deref(),
                            has_clip,
                            &self.tokens,
                        )
                        .clicked()
                            && has_clip
                        {
                            invoked_command = Some("ui.paste_media");
                        }

                        let del_sc = self.shortcut_label(&ctx, "ui.delete_media");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Trash),
                            "Delete",
                            del_sc.as_deref(),
                            has_sel,
                            &self.tokens,
                        )
                        .clicked()
                            && has_sel
                        {
                            invoked_command = Some("ui.delete_media");
                        }

                        let sel_all_sc = self.shortcut_label(&ctx, "ui.select_all_media");
                        if menu_row_button_enabled(
                            ui,
                            None,
                            "Select All",
                            sel_all_sc.as_deref(),
                            has_vis,
                            &self.tokens,
                        )
                        .clicked()
                            && has_vis
                        {
                            invoked_command = Some("ui.select_all_media");
                        }
                    }
                    TopMenu::View => {
                        let pal_sc = self.shortcut_label(&ctx, "ui.command_palette");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Command),
                            "Command Palette…",
                            pal_sc.as_deref(),
                            true,
                            &self.tokens,
                        )
                        .clicked()
                        {
                            invoked_command = Some("ui.command_palette");
                        }

                        let hist_sc = self.shortcut_label(&ctx, "ui.history");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::History),
                            "History",
                            hist_sc.as_deref(),
                            true,
                            &self.tokens,
                        )
                        .clicked()
                        {
                            invoked_command = Some("ui.history");
                        }

                        menu_divider(ui, &self.tokens);

                        let reset_sc = self.shortcut_label(&ctx, "layout.reset");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Timeline),
                            "Reset Layout",
                            reset_sc.as_deref(),
                            true,
                            &self.tokens,
                        )
                        .clicked()
                        {
                            invoked_command = Some("layout.reset");
                        }
                    }
                    TopMenu::Help => {
                        let about_sc = self.shortcut_label(&ctx, "ui.about");
                        if menu_row_button_enabled(
                            ui,
                            Some(Icon::Info),
                            "About",
                            about_sc.as_deref(),
                            true,
                            &self.tokens,
                        )
                        .clicked()
                        {
                            invoked_command = Some("ui.about");
                        }
                    }
                });
            });

        if let Some(cmd_id) = invoked_command {
            self.dispatch_command(&ctx, cmd_id);
            return;
        }

        let bridge_rect = egui::Rect::from_min_max(
            egui::pos2(
                anchor_rect.left().min(area_resp.response.rect.left()),
                anchor_rect.top(),
            ),
            egui::pos2(
                anchor_rect.right().max(area_resp.response.rect.right()),
                area_resp.response.rect.top() + 4.0,
            ),
        );
        let pointer_pos = ui.input(|i| i.pointer.hover_pos());
        let pointer_inside_active = pointer_pos.is_some_and(|p| {
            anchor_rect.expand(2.0).contains(p)
                || bridge_rect.contains(p)
                || area_resp.response.rect.expand(4.0).contains(p)
        });
        let any_pill_hovered = pill_rects.iter().any(|(_, _, h)| *h);
        if !over_active_pill && !any_pill_hovered && !pointer_inside_active {
            self.open_menu = None;
        }
    }

    fn draw_warning_bar(&mut self, ui: &mut egui::Ui) {
        let is_error = self.status_error.is_some();
        let message = self
            .status_error
            .as_deref()
            .or_else(|| self.engine.settings_warning());
        let Some(message) = message else {
            return;
        };
        let mut dismissed = false;

        let frame = Frame::new()
            .fill(self.tokens.accent_soft)
            .inner_margin(Margin::symmetric(SPACE_1 as i8, SPACE_0_5 as i8))
            .stroke(Stroke::new(1.0, self.tokens.accent));

        Panel::top("notice_bar")
            .show_separator_line(false)
            .frame(frame)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(message)
                            .size(FONT_SIZE_SMALL)
                            .color(self.tokens.text_primary),
                    );
                    if ui.small_button("Dismiss").clicked() {
                        dismissed = true;
                    }
                });
            });

        if dismissed {
            if is_error {
                self.status_error = None;
            } else {
                self.engine.clear_settings_warning();
            }
        }
    }

    fn draw_workspace(&mut self, ui: &mut egui::Ui) {
        if self.engine.project().is_none() {
            let ctx = ui.ctx().clone();
            let recent = self.engine.settings().recent_projects.clone();
            let recovery = self.engine.recovery_candidates();
            let new_sc = self.shortcut_label(&ctx, "ui.new_project");
            let open_sc = self.shortcut_label(&ctx, "ui.open_project");
            let pal_sc = self.shortcut_label(&ctx, "ui.command_palette");
            let mut action = WelcomeAction::None;

            let frame = Frame::new().fill(self.tokens.canvas_bg);
            CentralPanel::default().frame(frame).show(ui, |ui| {
                action = draw_welcome_screen(
                    ui,
                    &recent,
                    &recovery,
                    new_sc.as_deref(),
                    open_sc.as_deref(),
                    pal_sc.as_deref(),
                    &self.tokens,
                );
            });

            match action {
                WelcomeAction::None => {}
                WelcomeAction::NewProject => self.dispatch_command(&ctx, "ui.new_project"),
                WelcomeAction::OpenProject => self.dispatch_command(&ctx, "ui.open_project"),
                WelcomeAction::OpenRecent(path) => {
                    let resp = self
                        .engine
                        .execute_envelope("project.open", &json!({ "path": path }));
                    if resp.ok {
                        self.cancel_import_job();
                        self.media_state.reset_for_project();
                        self.status_error = None;
                    } else {
                        self.record_command_error("Could not open project", resp.error);
                    }
                }
                WelcomeAction::ClearRecent => self.dispatch_command(&ctx, "recent.clear"),
                WelcomeAction::Recover(project_id) => {
                    let resp = self
                        .engine
                        .execute_envelope("recovery.recover", &json!({ "project_id": project_id }));
                    if resp.ok {
                        self.cancel_import_job();
                        self.media_state.reset_for_project();
                        self.status_error = None;
                    } else {
                        self.record_command_error("Could not recover project", resp.error);
                    }
                }
                WelcomeAction::DiscardRecovery(project_id) => {
                    let _ = self
                        .engine
                        .execute_envelope("recovery.discard", &json!({ "project_id": project_id }));
                }
            }
            return;
        }

        let history = self.engine.history_snapshot();
        let (media_items, media_bins, project_rate) = self.engine.project().map_or_else(
            || (Vec::new(), Vec::new(), kiri_engine::FrameRate::FPS_30),
            |p| (p.media.clone(), p.bins.clone(), p.frame_rate),
        );
        let viewer_snapshot = self.engine.viewer_state().clone();
        let playback_res = self.engine.settings().playback_resolution;
        let prev_selected = self.media_state.selected_media_id.clone();

        let mut pending_action = HistoryPanelAction::None;
        let mut pending_media_action = MediaPanelAction::None;
        let mut pending_viewer_action = ViewerPanelAction::None;
        let mut thumb_requests = Vec::new();
        let frame = Frame::new()
            .fill(self.tokens.canvas_bg)
            .inner_margin(Margin {
                left: WORKSPACE_GUTTER as i8,
                right: WORKSPACE_GUTTER as i8,
                top: 0,
                bottom: WORKSPACE_GUTTER as i8,
            });
        CentralPanel::default().frame(frame).show(ui, |ui| {
            if viewer_snapshot.fullscreen && viewer_snapshot.loaded {
                let full_rect = ui.available_rect_before_wrap();
                pending_viewer_action = draw_viewer_panel(
                    ui,
                    full_rect,
                    &mut self.viewer_state,
                    &viewer_snapshot,
                    playback_res,
                    &self.tokens,
                );
                return;
            }
            let mut behavior = KiriTileBehavior::new(&self.tokens, &history);
            behavior.media_items = &media_items;
            behavior.media_bins = &media_bins;
            behavior.project_rate = project_rate;
            behavior.media_state = Some(&mut self.media_state);
            behavior.viewer_state = Some(&viewer_snapshot);
            behavior.viewer_panel_state = Some(&mut self.viewer_state);
            behavior.playback_resolution = playback_res;
            self.dock_tree.ui(&mut behavior, ui);
            paint_island_borders(ui.painter(), &self.dock_tree, &self.tokens);
            if behavior.layout_edited {
                self.layout_dirty = true;
            }
            pending_action = behavior.history_action;
            pending_media_action = behavior.media_action;
            pending_viewer_action = behavior.viewer_action;
            thumb_requests = behavior.thumb_requests;
        });

        let ctx = ui.ctx().clone();
        // Single-clicking any item in Media immediately loads & previews it in the Viewer!
        if self.media_state.selected_media_id != prev_selected
            && let Some(selected_id) = self.media_state.selected_media_id.clone()
        {
            self.load_media_in_viewer(&ctx, &selected_id);
        }
        self.enqueue_thumbnail_requests(&ctx, thumb_requests);
        self.handle_media_action(&ctx, pending_media_action);
        self.handle_viewer_action(&ctx, pending_viewer_action);

        match pending_action {
            HistoryPanelAction::None => {}
            HistoryPanelAction::Undo => {
                let ctx = ui.ctx().clone();
                self.dispatch_command(&ctx, "project.undo");
            }
            HistoryPanelAction::Redo => {
                let ctx = ui.ctx().clone();
                self.dispatch_command(&ctx, "project.redo");
            }
            HistoryPanelAction::JumpTo(index) => {
                let resp = self
                    .engine
                    .execute_envelope("history.jump", &json!({ "index": index }));
                if !resp.ok {
                    self.record_command_error("Could not jump to history state", resp.error);
                } else {
                    self.status_error = None;
                }
            }
        }

        self.commit_layout_if_settled(ui);
    }

    fn draw_project_dialogs(&mut self, ui: &mut egui::Ui) {
        if let Some(req) = draw_new_project_dialog(ui, &mut self.new_project_dialog, &self.tokens) {
            let resp = self.engine.execute_envelope(
                "project.new",
                &json!({
                    "name": req.name,
                    "width": req.width,
                    "height": req.height,
                    "fps_num": req.fps.num(),
                    "fps_den": req.fps.den(),
                }),
            );
            if resp.ok {
                self.cancel_import_job();
                self.media_state.reset_for_project();
                self.status_error = None;
            } else {
                self.record_command_error("Could not create project", resp.error);
            }
        }
    }

    fn draw_settings_window(&mut self, ui: &mut egui::Ui) {
        let commands = self.engine.list_commands();
        let actions = draw_settings_window(
            ui,
            &mut self.settings_window,
            self.engine.settings(),
            &commands,
            self.engine.settings_warning(),
            &self.tokens,
        );

        let ctx = ui.ctx().clone();
        if actions.dismiss_warning {
            self.engine.clear_settings_warning();
        }
        if actions.clear_thumbnail_cache {
            self.dispatch_command(&ctx, "media.cache_clear");
        }
        if let Some(params) = actions.apply_params {
            self.apply_settings_command(&ctx, &params);
        } else if actions.cancelled || actions.preview_changed {
            self.reapply_theme(&ctx);
        }
    }

    fn ensure_decode_worker(&mut self, ctx: &egui::Context) {
        if self.decode_tx.is_some() {
            return;
        }
        let (job_tx, job_rx) = mpsc::channel::<PendingDecode>();
        let (res_tx, res_rx) = mpsc::channel::<DecodeWorkerResult>();
        let cache = self.engine.frame_cache();
        let ctx_clone = ctx.clone();

        let spawned = std::thread::Builder::new()
            .name("kiri-frame-decode".into())
            .spawn(move || {
                let decoder = FfmpegCliDecoder::default();
                let mut stream: Option<VideoStreamReader> = None;
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    while let Ok(first) = job_rx.recv() {
                        // Coalesce burst scrub requests so we always decode the latest target frame.
                        let mut latest = first;
                        while let Ok(newer) = job_rx.try_recv() {
                            latest = newer;
                        }
                        let path_str = latest.request.path.display().to_string();
                        let key = FrameCacheKey {
                            path: path_str.clone(),
                            frame_index: latest.request.frame_index,
                            resolution_divisor: latest.resolution_divisor,
                        };
                        let cached = cache.lock().ok().and_then(|mut c| c.get(&key));
                        let outcome = if let Some(hit) = cached {
                            Ok(hit)
                        } else if latest.request.kind == MediaKind::Video {
                            // Reuse open persistent FFmpeg pipe for smooth sequential playback.
                            let can_reuse = stream.as_ref().is_some_and(|s| {
                                s.path == path_str
                                    && s.resolution_divisor == latest.resolution_divisor
                                    && s.next_frame_index() <= latest.request.frame_index
                                    && latest.request.frame_index - s.next_frame_index() <= 16
                            });
                            if !can_reuse {
                                stream = VideoStreamReader::spawn(
                                    &latest.request.path,
                                    latest.request.frame_index,
                                    latest.request.target_tick,
                                    latest.request.target_width,
                                    latest.request.target_height,
                                    latest.request.color_matrix,
                                    latest.request.color_range,
                                    latest.resolution_divisor,
                                )
                                .ok();
                            }
                            let mut found: Option<DecodedFrame> = None;
                            if let Some(reader) = stream.as_mut() {
                                while reader.next_frame_index() <= latest.request.frame_index {
                                    match reader.read_next_frame() {
                                        Ok(Some(frame)) => {
                                            let fkey = FrameCacheKey {
                                                path: path_str.clone(),
                                                frame_index: frame.frame_index,
                                                resolution_divisor: latest.resolution_divisor,
                                            };
                                            if let Ok(mut c) = cache.lock() {
                                                c.insert(fkey, frame.clone());
                                            }
                                            if frame.frame_index == latest.request.frame_index {
                                                found = Some(frame);
                                                break;
                                            }
                                        }
                                        Ok(None) | Err(_) => {
                                            stream = None;
                                            break;
                                        }
                                    }
                                }
                            }
                            if let Some(frame) = found {
                                Ok(frame)
                            } else {
                                match decoder.decode_frame(&latest.request) {
                                    Ok(frame) => {
                                        if let Ok(mut c) = cache.lock() {
                                            c.insert(key, frame.clone());
                                        }
                                        Ok(frame)
                                    }
                                    Err(err) => Err(err.to_string()),
                                }
                            }
                        } else {
                            stream = None;
                            match decoder.decode_frame(&latest.request) {
                                Ok(frame) => {
                                    if let Ok(mut c) = cache.lock() {
                                        c.insert(key, frame.clone());
                                    }
                                    Ok(frame)
                                }
                                Err(err) => Err(err.to_string()),
                            }
                        };
                        if res_tx
                            .send(DecodeWorkerResult {
                                frame_index: latest.request.frame_index,
                                resolution_divisor: latest.resolution_divisor,
                                outcome,
                            })
                            .is_err()
                        {
                            break;
                        }
                        ctx_clone.request_repaint();
                    }
                }));
            });

        if spawned.is_ok() {
            self.decode_tx = Some(job_tx);
            self.decode_rx = Some(res_rx);
        }
    }

    fn load_media_in_viewer(&mut self, ctx: &egui::Context, media_id: &MediaId) {
        let resp = self
            .engine
            .execute_envelope("viewer.load", &json!({ "media_id": media_id.as_str() }));
        if resp.ok {
            self.viewer_state.reset_frame();
            self.last_playback_tick_time = None;
            self.playback_tick_pos = 0.0;
            self.request_active_viewer_frame(ctx);
        } else {
            self.viewer_state.reset_frame();
            self.viewer_state.decode_error = resp.error.map(|e| e.message);
        }
    }

    fn request_active_viewer_frame(&mut self, ctx: &egui::Context) {
        let viewer = self.engine.viewer_state().clone();
        if !viewer.loaded {
            return;
        }
        let Some(path_str) = viewer.source_path else {
            return;
        };
        let Some(kind) = viewer.source_kind else {
            return;
        };
        let res = self.engine.settings().playback_resolution;
        if self.viewer_state.displayed_frame_index == Some(viewer.current_frame_index)
            && self.viewer_state.displayed_resolution == Some(res.divisor())
        {
            return;
        }
        self.ensure_decode_worker(ctx);
        let Some(tx) = &self.decode_tx else {
            return;
        };
        let (mut tw, mut th) = res.scaled_dimensions(viewer.source_width, viewer.source_height);
        // Cap huge still images (e.g. 5K+ JPEGs) to 1920x1080 preview bounds so display stays instant.
        if matches!(kind, MediaKind::Image | MediaKind::ImageSequence) && (tw > 1920 || th > 1080) {
            let scale = (1920.0 / tw as f32).min(1080.0 / th as f32);
            tw = ((tw as f32 * scale).round() as u32).max(2);
            th = ((th as f32 * scale).round() as u32).max(2);
        }
        let _ = tx.send(PendingDecode {
            request: DecodeRequest {
                path: PathBuf::from(path_str),
                kind,
                target_tick: Tick::from_raw(viewer.current_tick),
                frame_index: viewer.current_frame_index,
                target_width: tw,
                target_height: th,
                color_matrix: viewer.color_matrix,
                color_range: viewer.color_range,
            },
            resolution_divisor: res.divisor(),
        });
    }

    fn poll_decoded_frames(&mut self, ctx: &egui::Context) {
        let mut latest: Option<DecodeWorkerResult> = None;
        if let Some(rx) = &self.decode_rx {
            while let Ok(res) = rx.try_recv() {
                latest = Some(res);
            }
        }
        let Some(result) = latest else {
            return;
        };
        match result.outcome {
            Ok(decoded) => {
                self.viewer_state.decode_error = None;
                self.viewer_state.displayed_frame_index = Some(result.frame_index);
                self.viewer_state.displayed_resolution = Some(result.resolution_divisor);
                self.viewer_state.generation = self.viewer_state.generation.wrapping_add(1);
                match decoded.pixels {
                    DecodedPixelFormat::Yuv420p { y, u, v } if self.viewer_state.has_wgpu => {
                        self.viewer_state.rgba_texture = None;
                        self.viewer_state.gpu_yuv_frame = Some(GpuYuvFrame {
                            generation: self.viewer_state.generation,
                            width: decoded.width,
                            height: decoded.height,
                            y: Arc::new(y),
                            u: Arc::new(u),
                            v: Arc::new(v),
                            color_matrix: decoded.color_matrix,
                            color_range: decoded.color_range,
                        });
                    }
                    DecodedPixelFormat::Yuv420p { y, u, v } => {
                        let rgba = yuv420p_to_rgba8(
                            &y,
                            &u,
                            &v,
                            decoded.width,
                            decoded.height,
                            decoded.color_matrix,
                            decoded.color_range,
                        );
                        let img = ColorImage::from_rgba_unmultiplied(
                            [decoded.width as usize, decoded.height as usize],
                            &rgba,
                        );
                        let tex =
                            ctx.load_texture("kiri_viewer_frame", img, TextureOptions::LINEAR);
                        self.viewer_state.gpu_yuv_frame = None;
                        self.viewer_state.rgba_texture = Some(tex);
                    }
                    DecodedPixelFormat::Rgba8(rgba) => {
                        let img = ColorImage::from_rgba_unmultiplied(
                            [decoded.width as usize, decoded.height as usize],
                            &rgba,
                        );
                        let tex =
                            ctx.load_texture("kiri_viewer_frame", img, TextureOptions::LINEAR);
                        self.viewer_state.gpu_yuv_frame = None;
                        self.viewer_state.rgba_texture = Some(tex);
                    }
                }
            }
            Err(err) => {
                self.viewer_state.decode_error = Some(err);
            }
        }
    }

    fn tick_viewer_playback(&mut self, ctx: &egui::Context) {
        let viewer = self.engine.viewer_state();
        if !viewer.loaded || !viewer.playing || viewer.shuttle_rate == 0 {
            self.last_playback_tick_time = None;
            return;
        }
        let now = Instant::now();
        let prev = self.last_playback_tick_time.replace(now).unwrap_or(now);
        let dt_secs = now.duration_since(prev).as_secs_f64().min(0.2);
        let delta_ticks = dt_secs
            * f64::from(viewer.shuttle_rate)
            * (kiri_engine::Tick::from_seconds_i64(1)
                .map_or(254_016_000_000_f64, |t| t.raw() as f64));
        let duration = viewer.duration_ticks as f64;
        if duration <= 0.0 {
            return;
        }
        // Loop smoothly by default in both forward and reverse shuttle playback.
        let mut next_pos = self.playback_tick_pos + delta_ticks;
        if next_pos >= duration {
            next_pos %= duration;
        } else if next_pos < 0.0 {
            next_pos = duration - ((-next_pos) % duration);
        }
        self.playback_tick_pos = next_pos;
        self.engine
            .set_viewer_position_ticks(Tick::from_raw(next_pos as i64));
        ctx.request_repaint_after(Duration::from_millis(16));
        self.request_active_viewer_frame(ctx);
    }

    fn handle_viewer_action(&mut self, ctx: &egui::Context, action: ViewerPanelAction) {
        match action {
            ViewerPanelAction::None => {}
            ViewerPanelAction::PlayPause => self.dispatch_command(ctx, "viewer.play_pause"),
            ViewerPanelAction::StepBack => self.dispatch_command(ctx, "viewer.step_back"),
            ViewerPanelAction::StepForward => self.dispatch_command(ctx, "viewer.step_forward"),
            ViewerPanelAction::SeekFrame(frame) => {
                let resp = self
                    .engine
                    .execute_envelope("viewer.seek", &json!({ "frame": frame }));
                if resp.ok {
                    self.playback_tick_pos = self.engine.viewer_state().current_tick as f64;
                    self.request_active_viewer_frame(ctx);
                }
            }
            ViewerPanelAction::SetZoom(mode) => {
                let params = match mode {
                    ViewerZoomMode::Fit => json!({ "mode": "fit" }),
                    ViewerZoomMode::Zoom { factor } => json!({ "mode": "zoom", "factor": factor }),
                };
                let _ = self.engine.execute_envelope("viewer.set_zoom", &params);
            }
            ViewerPanelAction::SetResolution(res) => {
                if let Ok(val) = serde_json::to_value(res) {
                    let _ = self
                        .engine
                        .execute_envelope("settings.set", &json!({ "playback_resolution": val }));
                    self.viewer_state.displayed_resolution = None;
                    self.request_active_viewer_frame(ctx);
                }
            }
            ViewerPanelAction::ToggleFullscreen => {
                self.dispatch_command(ctx, "viewer.toggle_fullscreen");
            }
        }
    }

    fn handle_media_action(&mut self, ctx: &egui::Context, action: MediaPanelAction) {
        match action {
            MediaPanelAction::None => {}
            MediaPanelAction::ImportFiles => self.dispatch_command(ctx, "ui.import_media"),
            MediaPanelAction::ImportFolder => self.dispatch_command(ctx, "ui.import_folder"),
            MediaPanelAction::CancelImport => self.cancel_import_job(),
            MediaPanelAction::CreateBin { name, parent_id } => {
                let resp = self.engine.execute_envelope(
                    "bin.create",
                    &json!({
                        "name": name,
                        "parent_id": parent_id.as_ref().map(BinId::as_str),
                    }),
                );
                if !resp.ok {
                    self.record_command_error("Could not create bin", resp.error);
                }
            }
            MediaPanelAction::RenameBin { bin_id, name } => {
                let resp = self.engine.execute_envelope(
                    "bin.rename",
                    &json!({ "bin_id": bin_id.as_str(), "name": name }),
                );
                if !resp.ok {
                    self.record_command_error("Could not rename bin", resp.error);
                }
            }
            MediaPanelAction::RemoveBin { bin_id } => {
                let resp = self
                    .engine
                    .execute_envelope("bin.remove", &json!({ "bin_id": bin_id.as_str() }));
                if !resp.ok {
                    self.record_command_error("Could not remove bin", resp.error);
                }
            }
            MediaPanelAction::SetBinLabel { bin_id, label } => {
                let resp = self.engine.execute_envelope(
                    "bin.set_label",
                    &json!({ "bin_id": bin_id.as_str(), "label": label }),
                );
                if !resp.ok {
                    self.record_command_error("Could not set bin label", resp.error);
                }
            }
            MediaPanelAction::RemoveMedia { media_ids } => {
                let ids: Vec<&str> = media_ids.iter().map(MediaId::as_str).collect();
                let resp = self
                    .engine
                    .execute_envelope("media.remove", &json!({ "media_ids": ids }));
                if resp.ok {
                    for id in &media_ids {
                        self.media_state.invalidate_media(id);
                    }
                } else {
                    self.record_command_error("Could not remove media", resp.error);
                }
            }
            MediaPanelAction::MoveMedia { media_ids, bin_id } => {
                let ids: Vec<&str> = media_ids.iter().map(MediaId::as_str).collect();
                let resp = self.engine.execute_envelope(
                    "media.move",
                    &json!({
                        "media_ids": ids,
                        "bin_id": bin_id.as_ref().map(BinId::as_str),
                    }),
                );
                if !resp.ok {
                    self.record_command_error("Could not move media", resp.error);
                }
            }
            MediaPanelAction::CopyMedia { media_ids, bin_id } => {
                let ids: Vec<&str> = media_ids.iter().map(MediaId::as_str).collect();
                let resp = self.engine.execute_envelope(
                    "media.copy",
                    &json!({
                        "media_ids": ids,
                        "bin_id": bin_id.as_ref().map(BinId::as_str),
                    }),
                );
                if !resp.ok {
                    self.record_command_error("Could not copy media", resp.error);
                }
            }
            MediaPanelAction::PasteMedia { bin_id } => {
                self.paste_media_into_bin(bin_id);
            }
            MediaPanelAction::SetMediaLabel { media_ids, label } => {
                let ids: Vec<&str> = media_ids.iter().map(MediaId::as_str).collect();
                let resp = self.engine.execute_envelope(
                    "media.set_label",
                    &json!({ "media_ids": ids, "label": label }),
                );
                if !resp.ok {
                    self.record_command_error("Could not set media label", resp.error);
                }
            }
            MediaPanelAction::CheckOffline => {
                let resp = self
                    .engine
                    .execute_envelope("media.check_offline", &json!({}));
                if !resp.ok {
                    self.record_command_error("Could not check offline media", resp.error);
                }
            }
            MediaPanelAction::RelinkMedia { media_id } => {
                self.spawn_file_picker(ctx, FilePickerKind::RelinkMedia(media_id));
            }
            MediaPanelAction::FocusInspector => {
                self.focus_panel(PanelId::Inspector);
            }
        }
    }

    fn draw_command_palette(&mut self, ui: &mut egui::Ui) {
        if !self.command_palette.open {
            return;
        }
        let ctx = ui.ctx().clone();
        let commands = self.engine.list_commands();
        let keymap = self.engine.effective_keymap();
        let history = self.engine.history_snapshot();
        let items = build_palette_items(
            &ctx,
            &commands,
            &keymap,
            history.can_undo,
            history.can_redo,
            self.engine.project().is_some(),
        );
        if let Some(cmd_id) =
            draw_command_palette(ui, &mut self.command_palette, &items, &self.tokens)
        {
            self.dispatch_command(&ctx, &cmd_id);
        }
    }

    fn draw_about_window(&mut self, ui: &mut egui::Ui) {
        if !self.about_open {
            return;
        }
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.about_open = false;
            return;
        }
        let about_size = Vec2::new(360.0, 192.0);
        let screen_rect = ui.ctx().content_rect();
        let pos = self
            .about_pos
            .unwrap_or_else(|| center_dialog_pos(screen_rect, about_size));
        let clamped_pos = clamp_dialog_pos(pos, screen_rect, about_size);
        self.about_pos = Some(clamped_pos);

        let window_id = egui::Id::unique("kiri_about_dialog");
        let mut drag_delta = Vec2::ZERO;
        egui::Window::new("About Kiri")
            .id(window_id)
            .title_bar(false)
            .movable(false)
            .frame(dialog_frame(&self.tokens))
            .current_pos(clamped_pos)
            .collapsible(false)
            .resizable(false)
            .default_size(about_size)
            .show(ui, |ui| {
                let header =
                    draw_dialog_header(ui, window_id, Icon::Info, "About Kiri", &self.tokens);
                drag_delta = header.drag_delta;
                if header.close_clicked {
                    self.about_open = false;
                    return;
                }
                Frame::new()
                    .inner_margin(Margin::symmetric(SPACE_2 as i8, SPACE_1_5 as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let _ = icon_widget(ui, Icon::KiriMark, 28.0, self.tokens.accent);
                            ui.vertical(|ui| {
                                let title = self.about_info.as_ref().map_or_else(
                                    || "Kiri".to_owned(),
                                    |i| format!("{} {}", i.name, i.version),
                                );
                                ui.label(
                                    RichText::new(title)
                                        .size(FONT_SIZE_BODY)
                                        .strong()
                                        .color(self.tokens.text_primary),
                                );
                                if let Some(info) = &self.about_info {
                                    ui.label(
                                        RichText::new(format!("Licence: {}", info.license))
                                            .size(FONT_SIZE_SMALL)
                                            .color(self.tokens.text_muted),
                                    );
                                }
                            });
                        });

                        ui.add_space(SPACE_2);
                        if let Some(info) = &self.about_info {
                            ui.label(
                                RichText::new(&info.description).color(self.tokens.text_secondary),
                            );
                            ui.add_space(SPACE_1);
                            ui.label(
                                RichText::new(format!(
                                    "Project schema version: {}",
                                    info.schema_version
                                ))
                                .size(FONT_SIZE_SMALL)
                                .color(self.tokens.text_muted),
                            );
                        } else if let Some(err) = &self.about_error {
                            ui.label(RichText::new(err).color(self.tokens.error));
                        }

                        ui.add_space(SPACE_2);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Close").clicked() {
                                self.about_open = false;
                            }
                        });
                    });
            });
        if drag_delta != Vec2::ZERO {
            self.about_pos = Some(clamp_dialog_pos(
                clamped_pos + drag_delta,
                screen_rect,
                about_size,
            ));
        }
    }

    fn paste_media_into_bin(&mut self, bin_id: Option<BinId>) {
        let Some(clip) = self.media_state.clipboard.clone() else {
            return;
        };
        if clip.media_ids.is_empty() {
            self.media_state.clipboard = None;
            return;
        }
        let ids: Vec<&str> = clip.media_ids.iter().map(MediaId::as_str).collect();
        let target_json = bin_id
            .as_ref()
            .map_or(serde_json::Value::Null, |id| json!(id.as_str()));
        match clip.mode {
            MediaClipboardMode::Cut => {
                let resp = self.engine.execute_envelope(
                    "media.move",
                    &json!({ "media_ids": ids, "bin_id": target_json }),
                );
                if resp.ok {
                    self.media_state.clipboard = None;
                    self.status_error = None;
                } else {
                    self.record_command_error("Could not move media", resp.error);
                }
            }
            MediaClipboardMode::Copy => {
                let resp = self.engine.execute_envelope(
                    "media.copy",
                    &json!({ "media_ids": ids, "bin_id": target_json }),
                );
                if resp.ok {
                    self.status_error = None;
                } else {
                    self.record_command_error("Could not copy media", resp.error);
                }
            }
        }
    }

    fn process_global_shortcuts(&mut self, ui: &mut egui::Ui) {
        if self.settings_window.is_recording_shortcut()
            || self.command_palette.open
            || self.new_project_dialog.open
            || self.file_picker_rx.is_some()
        {
            return;
        }
        let text_focused = ui.ctx().egui_wants_keyboard_input();

        // winit/egui translates Ctrl+C/X/V into Event::Copy/Cut/Paste instead of Event::Key.
        if !text_focused && self.engine.project().is_some() {
            let effective = self.engine.effective_keymap();
            let copy_is_std = effective
                .get("ui.copy_media")
                .is_some_and(|b| b.primary && !b.alt && !b.shift && b.key == "C");
            let cut_is_std = effective
                .get("ui.cut_media")
                .is_some_and(|b| b.primary && !b.alt && !b.shift && b.key == "X");
            let paste_is_std = effective
                .get("ui.paste_media")
                .is_some_and(|b| b.primary && !b.alt && !b.shift && b.key == "V");

            let mut clipboard_cmd: Option<&'static str> = None;
            ui.input_mut(|i| {
                i.events.retain(|ev| match ev {
                    egui::Event::Copy if copy_is_std && clipboard_cmd.is_none() => {
                        clipboard_cmd = Some("ui.copy_media");
                        false
                    }
                    egui::Event::Cut if cut_is_std && clipboard_cmd.is_none() => {
                        clipboard_cmd = Some("ui.cut_media");
                        false
                    }
                    egui::Event::Paste(_) if paste_is_std && clipboard_cmd.is_none() => {
                        clipboard_cmd = Some("ui.paste_media");
                        false
                    }
                    _ => true,
                });
            });
            if let Some(cmd_id) = clipboard_cmd {
                let ctx = ui.ctx().clone();
                self.dispatch_command(&ctx, cmd_id);
                return;
            }
        }

        let bindings: Vec<(String, kiri_engine::KeyBinding)> = self
            .engine
            .effective_keymap()
            .into_iter()
            .filter(|(id, _)| {
                // Keep Ctrl+A/C/X/V routed to text inputs when typing in search/rename fields.
                !(text_focused
                    && matches!(
                        id.as_str(),
                        "ui.select_all_media" | "ui.copy_media" | "ui.cut_media" | "ui.paste_media"
                    ))
            })
            .collect();
        if let Some(cmd_id) = match_and_consume_shortcut(ui, &bindings, text_focused) {
            let history = self.engine.history_snapshot();
            if (cmd_id == "project.undo" && !history.can_undo)
                || (cmd_id == "project.redo" && !history.can_redo)
            {
                return;
            }
            let ctx = ui.ctx().clone();
            self.dispatch_command(&ctx, &cmd_id);
        }
    }
}

fn suggested_project_filename(project_name: &str) -> String {
    let sanitized: String = project_name
        .trim()
        .chars()
        .map(|ch| {
            if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || ch.is_control()
            {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let trimmed = sanitized.trim_end_matches([' ', '.']);
    let stem = if trimmed.is_empty() {
        "Untitled Project"
    } else {
        trimmed
    };
    if stem.to_ascii_lowercase().ends_with(".kiri") {
        stem.to_owned()
    } else {
        format!("{stem}.kiri")
    }
}

fn ensure_kiri_extension(path: PathBuf) -> PathBuf {
    let has_kiri = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("kiri"));
    if has_kiri {
        return path;
    }
    let mut os = path.into_os_string();
    os.push(".kiri");
    PathBuf::from(os)
}

impl eframe::App for KiriApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.sync_system_theme_if_needed(&ctx);
        self.poll_file_picker(&ctx);
        self.poll_import_job(&ctx);
        self.poll_thumbnails(&ctx);
        self.poll_decoded_frames(&ctx);
        self.tick_viewer_playback(&ctx);
        self.handle_os_file_drops(&ctx);
        let _ = self.engine.tick_autosave(now_epoch_ms());

        if ui.input(|i| i.viewport().close_requested()) {
            self.engine.mark_clean_close();
        }

        // Escape exits viewer fullscreen cleanly before closing any dialog.
        if self.engine.viewer_state().fullscreen
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.dispatch_command(&ctx, "viewer.toggle_fullscreen");
        }

        self.process_global_shortcuts(ui);

        let is_fs = self.engine.viewer_state().fullscreen && self.engine.viewer_state().loaded;
        if !is_fs {
            self.draw_menu_bar(ui);
            self.draw_warning_bar(ui);
        }
        self.draw_workspace(ui);
        if !is_fs {
            self.draw_command_palette(ui);
            self.draw_project_dialogs(ui);
            self.draw_about_window(ui);
            self.draw_settings_window(ui);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use eframe::App;

    #[test]
    fn suggested_filename_and_extension_helpers_sanitize_safely() {
        assert_eq!(
            suggested_project_filename("My:Cut/2026?"),
            "My_Cut_2026_.kiri"
        );
        assert_eq!(suggested_project_filename("   "), "Untitled Project.kiri");
        assert_eq!(
            ensure_kiri_extension(PathBuf::from("C:/videos/demo")),
            PathBuf::from("C:/videos/demo.kiri")
        );
        assert_eq!(
            ensure_kiri_extension(PathBuf::from("C:/videos/demo.kiri")),
            PathBuf::from("C:/videos/demo.kiri")
        );
    }

    #[test]
    fn about_dialog_reads_metadata_via_engine_command() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());
        assert!(!app.is_about_open());

        app.dispatch_command(&ctx, "ui.about");
        assert!(app.is_about_open());
        let info = app.about_info.as_ref().unwrap();
        assert_eq!(info.name, "Kiri");
        assert_eq!(info.license, "GPL-3.0-or-later");
    }

    #[test]
    fn settings_commands_update_theme_accent_scale_and_reset_layout() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());

        app.open_settings();
        assert!(app.is_settings_open());

        app.apply_settings_command(
            &ctx,
            &json!({ "theme": "light", "accent_color": "#3b82f6", "ui_scale": 1.25 }),
        );
        assert!(!app.tokens.is_dark);
        assert_eq!(app.engine().settings().accent_color.as_str(), "#3b82f6");
        assert!((app.engine().settings().ui_scale - 1.25).abs() < f32::EPSILON);

        let custom = json!({
            "layout": {
                "kind": "tabs",
                "active": 0,
                "children": [
                    { "kind": "pane", "panel": "media" },
                    { "kind": "pane", "panel": "viewer" },
                    { "kind": "pane", "panel": "inspector" },
                    { "kind": "pane", "panel": "history" },
                    { "kind": "pane", "panel": "timeline" }
                ]
            }
        });
        let resp = app.engine.execute_envelope("layout.set", &custom);
        assert!(resp.ok);
        app.dock_tree = layout_to_tree(&app.engine().settings().layout);
        assert!(matches!(
            tree_to_layout(&app.dock_tree),
            Some(kiri_engine::LayoutNode::Tabs { .. })
        ));

        app.dispatch_command(&ctx, "layout.reset");
        assert!(matches!(
            tree_to_layout(&app.dock_tree),
            Some(kiri_engine::LayoutNode::Split { .. })
        ));
    }

    #[test]
    fn menu_and_palette_commands_are_all_registered() {
        let ctx = egui::Context::default();
        let app = KiriApp::new(&ctx, Engine::new());
        let reg = app.engine().registry();
        for id in [
            "ui.new_project",
            "ui.open_project",
            "ui.save_project",
            "ui.save_as",
            "project.close",
            "ui.settings",
            "app.quit",
            "project.undo",
            "project.redo",
            "ui.command_palette",
            "ui.history",
            "layout.reset",
            "ui.about",
        ] {
            assert!(reg.contains(id), "menu command '{id}' missing in registry");
        }
    }

    #[test]
    fn ui_history_activates_history_tab_and_palette_opens_cleanly() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());
        app.dispatch_command(&ctx, "ui.command_palette");
        assert!(app.is_palette_open());

        app.dispatch_command(&ctx, "ui.history");
        let layout = tree_to_layout(&app.dock_tree).unwrap();
        let has_active_history = serde_json::to_string(&layout).unwrap().contains("history");
        assert!(has_active_history);
    }

    #[test]
    fn renders_welcome_and_workspace_cleanly_at_1366x768_and_min_size() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());
        app.open_settings_category(SettingsCategory::Project);
        app.dispatch_command(&ctx, "ui.new_project");
        assert!(app.is_new_project_open());

        for [w, h] in [[1366.0, 768.0], [960.0, 540.0]] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(w, h),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                app.draw_menu_bar(ui);
                app.draw_warning_bar(ui);
                app.draw_workspace(ui);
                app.draw_project_dialogs(ui);
                app.draw_settings_window(ui);
            });
            output.textures_delta.clear();
            assert!(!output.shapes.is_empty());
        }

        let _ = app
            .engine_mut()
            .execute("project.new", &json!({ "name": "UI Test" }));
        let _ = app
            .engine_mut()
            .execute("project.rename", &json!({ "name": "UI Edit" }));
        app.open_command_palette();
        app.open_about();

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1366.0, 768.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            app.draw_menu_bar(ui);
            app.draw_workspace(ui);
            app.draw_command_palette(ui);
            app.draw_about_window(ui);
        });
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty());

        fn assert_app<T: App>() {}
        assert_app::<KiriApp>();
    }

    #[test]
    fn escape_closes_only_one_window_and_failed_apply_reverts_draft() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());
        app.open_settings();
        app.open_about();

        app.settings_window.hex_input = "#12".into();
        app.apply_settings_command(&ctx, &json!({ "accent_color": "bad" }));
        assert_eq!(app.settings_window.hex_input, "#35b5b0");

        let esc_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1366.0, 768.0),
            )),
            events: vec![egui::Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut out = ctx.run_ui(esc_input, |ui| {
            app.draw_about_window(ui);
            app.draw_settings_window(ui);
        });
        out.textures_delta.clear();
        assert!(!app.is_about_open());
        assert!(app.is_settings_open());
    }

    #[test]
    fn egui_clipboard_events_trigger_media_copy_cut_and_paste() {
        let ctx = egui::Context::default();
        let mut app = KiriApp::new(&ctx, Engine::new());
        let _ = app
            .engine_mut()
            .execute("project.new", &json!({ "name": "Clip Event Test" }));
        let imported = app
            .engine_mut()
            .execute(
                "media.commit_import",
                &json!({
                    "items": [
                        { "name": "a.mp4", "path": "C:/a.mp4", "kind": "video" },
                        { "name": "b.mp4", "path": "C:/b.mp4", "kind": "video" }
                    ]
                }),
            )
            .unwrap();
        let bin = app
            .engine_mut()
            .execute("bin.create", &json!({ "name": "Clips" }))
            .unwrap();
        let bin_id = kiri_engine::BinId::parse(bin["bin_id"].as_str().unwrap()).unwrap();
        let ids: Vec<MediaId> = imported["imported_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| MediaId::parse(v.as_str().unwrap()).unwrap())
            .collect();
        app.media_state.visible_media_ids = ids.clone();
        app.media_state.select_all_visible(&ids);

        let run_event = |app: &mut KiriApp, ev: egui::Event| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1366.0, 768.0),
                )),
                events: vec![ev],
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.process_global_shortcuts(ui);
            });
            out.textures_delta.clear();
        };

        // Cut via Event::Cut stages both selected items in Cut mode.
        run_event(&mut app, egui::Event::Cut);
        let clip = app.media_state.clipboard.as_ref().unwrap();
        assert_eq!(clip.mode, MediaClipboardMode::Cut);
        assert_eq!(clip.media_ids.len(), 2);

        // Open Clips bin and Paste via Event::Paste moves both items in and clears clipboard.
        app.media_state.active_bin_id = Some(bin_id.clone());
        run_event(&mut app, egui::Event::Paste(String::new()));
        assert!(app.media_state.clipboard.is_none());
        let in_bin = app
            .engine_mut()
            .execute("media.list", &json!({ "bin_id": bin_id.as_str() }))
            .unwrap();
        assert_eq!(in_bin["total_count"], 2);

        // Copy via Event::Copy + Paste back into root duplicates both items.
        run_event(&mut app, egui::Event::Copy);
        assert_eq!(
            app.media_state.clipboard.as_ref().unwrap().mode,
            MediaClipboardMode::Copy
        );
        app.media_state.active_bin_id = None;
        run_event(&mut app, egui::Event::Paste(String::new()));
        assert_eq!(app.engine().project().unwrap().media.len(), 4);

        // Delete removes currently selected media items non-destructively (undoable).
        app.dispatch_command(&ctx, "ui.delete_media");
        assert_eq!(app.engine().project().unwrap().media.len(), 2);
        app.dispatch_command(&ctx, "project.undo");
        assert_eq!(app.engine().project().unwrap().media.len(), 4);
    }
}
