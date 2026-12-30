//! Headless media library commands, filtering/sorting, offline detection, and thumbnail cache.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use kiri_core::{
    BinId, MediaBin, MediaId, MediaItem, MediaKind, MediaLabel, MediaMetadata, MediaSortField,
    SortOrder,
};
use kiri_media::{
    FfmpegCliBackend, ImportErrorEntry, MediaBackend, ThumbnailCache, ThumbnailRequest,
    discover_import_targets, probe_target,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::engine::{Engine, ensure_no_extra_keys, parse_params, to_json_value};
use crate::error::EngineError;
use crate::recovery::now_epoch_ms;

/// Query options shared by `media.list` and the desktop Media panel.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaQuery {
    #[serde(default)]
    pub bin_id: Option<BinId>,
    #[serde(default)]
    pub include_subbins: bool,
    #[serde(default)]
    pub search: String,
    #[serde(default)]
    pub label: Option<MediaLabel>,
    #[serde(default)]
    pub kind: Option<MediaKind>,
    #[serde(default)]
    pub offline_only: bool,
    #[serde(default)]
    pub sort_by: MediaSortField,
    #[serde(default)]
    pub sort_order: SortOrder,
}

/// Filters and sorts media items inside `bins`/`media` deterministically.
#[must_use]
pub fn filter_and_sort_media<'a>(
    items: &'a [MediaItem],
    bins: &[MediaBin],
    query: &MediaQuery,
) -> Vec<&'a MediaItem> {
    let allowed_bins: Option<BTreeSet<&str>> = if query.include_subbins {
        query
            .bin_id
            .as_ref()
            .map(|root| collect_descendant_bin_ids(bins, root.as_str()))
    } else {
        None
    };
    let search_lc = query.search.trim().to_ascii_lowercase();
    let search_terms: Vec<&str> = if search_lc.is_empty() {
        Vec::new()
    } else {
        search_lc.split_whitespace().collect()
    };

    let mut result: Vec<&'a MediaItem> = items
        .iter()
        .filter(|item| {
            if let Some(target_bin) = &query.bin_id {
                if let Some(allowed) = &allowed_bins {
                    let Some(item_bin) = &item.bin_id else {
                        return false;
                    };
                    if !allowed.contains(item_bin.as_str()) {
                        return false;
                    }
                } else if item.bin_id.as_ref() != Some(target_bin) {
                    return false;
                }
            } else if !query.include_subbins && item.bin_id.is_some() {
                // Only restrict to root when caller didn't ask for recursive view or search.
                if search_terms.is_empty()
                    && query.label.is_none()
                    && query.kind.is_none()
                    && !query.offline_only
                {
                    return false;
                }
            }
            if let Some(label) = query.label
                && item.label != label
            {
                return false;
            }
            if let Some(kind) = query.kind
                && item.kind != kind
            {
                return false;
            }
            if query.offline_only && !item.offline {
                return false;
            }
            if !search_terms.is_empty() {
                let name_lc = item.name.to_ascii_lowercase();
                let path_lc = item.path.to_ascii_lowercase();
                let codec_lc = item
                    .metadata
                    .video_codec
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let matches = search_terms.iter().all(|term| {
                    name_lc.contains(term) || path_lc.contains(term) || codec_lc.contains(term)
                });
                if !matches {
                    return false;
                }
            }
            true
        })
        .collect();

    result.sort_by(|a, b| {
        let ord = match query.sort_by {
            MediaSortField::Name => a
                .name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase()),
            MediaSortField::DateAdded => a.added_at_ms.cmp(&b.added_at_ms),
            MediaSortField::Duration => a.metadata.duration.cmp(&b.metadata.duration),
            MediaSortField::Kind => a.kind.cmp(&b.kind),
            MediaSortField::Label => a.label.cmp(&b.label),
            MediaSortField::Resolution => {
                let area_a = u64::from(a.metadata.width.unwrap_or(0))
                    * u64::from(a.metadata.height.unwrap_or(0));
                let area_b = u64::from(b.metadata.width.unwrap_or(0))
                    * u64::from(b.metadata.height.unwrap_or(0));
                area_a.cmp(&area_b)
            }
            MediaSortField::FrameRate => {
                let fps_a = a
                    .metadata
                    .frame_rate
                    .map_or(0.0, |r| f64::from(r.num()) / f64::from(r.den()));
                let fps_b = b
                    .metadata
                    .frame_rate
                    .map_or(0.0, |r| f64::from(r.num()) / f64::from(r.den()));
                fps_a.total_cmp(&fps_b)
            }
            MediaSortField::FileSize => a.metadata.file_size_bytes.cmp(&b.metadata.file_size_bytes),
        };
        let ordered = if query.sort_order == SortOrder::Desc {
            ord.reverse()
        } else {
            ord
        };
        ordered.then_with(|| {
            a.name
                .to_ascii_lowercase()
                .cmp(&b.name.to_ascii_lowercase())
        })
    });

    result
}

fn collect_descendant_bin_ids<'a>(bins: &'a [MediaBin], root_id: &'a str) -> BTreeSet<&'a str> {
    let mut result = BTreeSet::new();
    result.insert(root_id);
    loop {
        let before = result.len();
        for bin in bins {
            if let Some(parent) = &bin.parent_id
                && result.contains(parent.as_str())
            {
                result.insert(bin.id.as_str());
            }
        }
        if result.len() == before {
            break;
        }
    }
    result
}

/// Checks whether a media item's underlying source path currently exists on disk.
#[must_use]
pub fn is_media_offline(item: &MediaItem) -> bool {
    !Path::new(&item.path).is_file()
}

/// Input item accepted by `media.commit_import` from background probing workers.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommitMediaInput {
    pub name: String,
    pub path: String,
    pub kind: MediaKind,
    #[serde(default)]
    pub metadata: MediaMetadata,
}

fn default_true() -> bool {
    true
}

impl Engine {
    pub(crate) fn next_media_id(&mut self) -> Result<MediaId, EngineError> {
        let seq = self.next_media_seq;
        self.next_media_seq = self.next_media_seq.saturating_add(1);
        let ts = now_epoch_ms();
        Ok(MediaId::parse(format!("med-{ts}-{seq}"))?)
    }

    pub(crate) fn next_bin_id(&mut self) -> Result<BinId, EngineError> {
        let seq = self.next_bin_seq;
        self.next_bin_seq = self.next_bin_seq.saturating_add(1);
        let ts = now_epoch_ms();
        Ok(BinId::parse(format!("bin-{ts}-{seq}"))?)
    }

    pub(crate) fn dispatch_media_import(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            paths: Vec<String>,
            #[serde(default)]
            bin_id: Option<String>,
            #[serde(default = "default_true")]
            recursive: bool,
            #[serde(default = "default_true")]
            detect_sequences: bool,
        }
        let parsed: Params = parse_params(params)?;
        if parsed.paths.is_empty() {
            return Err(EngineError::InvalidParams(
                "paths cannot be empty".to_owned(),
            ));
        }
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let bin_id = parsed.bin_id.map(BinId::parse).transpose()?;
        if let Some(target_bin) = &bin_id
            && !current.bins.iter().any(|b| &b.id == target_bin)
        {
            return Err(EngineError::InvalidParams(format!(
                "bin '{target_bin}' not found"
            )));
        }
        let default_fps = current.frame_rate;
        let existing_paths: BTreeSet<String> =
            current.media.iter().map(|m| m.path.clone()).collect();

        let path_bufs: Vec<PathBuf> = parsed.paths.into_iter().map(PathBuf::from).collect();
        let discovery =
            discover_import_targets(&path_bufs, parsed.recursive, parsed.detect_sequences);

        let backend = FfmpegCliBackend::default();
        let mut errors: Vec<ImportErrorEntry> = discovery.errors;
        let mut skipped: Vec<String> = Vec::new();
        let mut to_add: Vec<MediaItem> = Vec::new();
        let ts = now_epoch_ms();

        for target in discovery.targets {
            let primary = target.primary_path().display().to_string();
            if existing_paths.contains(&primary) {
                skipped.push(primary);
                continue;
            }
            match probe_target(&backend, target, default_fps) {
                Ok(probed) => {
                    let id = self.next_media_id()?;
                    let item = MediaItem::new(
                        id,
                        &probed.name,
                        &probed.path,
                        probed.kind,
                        bin_id.clone(),
                        MediaLabel::None,
                        probed.metadata,
                        false,
                        ts,
                    )?;
                    to_add.push(item);
                }
                Err(err) => errors.push(err),
            }
        }

        let imported_ids: Vec<String> = to_add.iter().map(|m| m.id.as_str().to_owned()).collect();
        let imported_count = to_add.len();
        let error_count = errors.len();

        if !to_add.is_empty() {
            let current = self.project().ok_or(EngineError::NoProjectOpen)?;
            let label = if imported_count == 1 {
                format!("Import \"{}\"", to_add[0].name)
            } else {
                format!("Import {imported_count} media items")
            };
            let updated = current.with_added_media_batch(to_add)?;
            self.apply_project_edit_public("media.import", label, updated);
        }

        Ok(json!({
            "imported_ids": imported_ids,
            "skipped": skipped,
            "errors": errors,
            "total_imported": imported_count,
            "total_failed": error_count,
            "truncated": discovery.truncated,
            "project": self.project_summary()?,
        }))
    }

    pub(crate) fn dispatch_media_commit_import(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            items: Vec<CommitMediaInput>,
            #[serde(default)]
            bin_id: Option<String>,
        }
        let parsed: Params = parse_params(params)?;
        if parsed.items.is_empty() {
            return Err(EngineError::InvalidParams(
                "items cannot be empty".to_owned(),
            ));
        }
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let bin_id = parsed.bin_id.map(BinId::parse).transpose()?;
        if let Some(target_bin) = &bin_id
            && !current.bins.iter().any(|b| &b.id == target_bin)
        {
            return Err(EngineError::InvalidParams(format!(
                "bin '{target_bin}' not found"
            )));
        }
        let existing_paths: BTreeSet<String> =
            current.media.iter().map(|m| m.path.clone()).collect();
        let ts = now_epoch_ms();
        let mut to_add = Vec::new();
        let mut skipped = Vec::new();
        for raw in parsed.items {
            if existing_paths.contains(&raw.path) {
                skipped.push(raw.path);
                continue;
            }
            let id = self.next_media_id()?;
            let offline = !Path::new(&raw.path).is_file();
            let item = MediaItem::new(
                id,
                &raw.name,
                &raw.path,
                raw.kind,
                bin_id.clone(),
                MediaLabel::None,
                raw.metadata,
                offline,
                ts,
            )?;
            to_add.push(item);
        }
        let imported_ids: Vec<String> = to_add.iter().map(|m| m.id.as_str().to_owned()).collect();
        let imported_count = to_add.len();
        if !to_add.is_empty() {
            let current = self.project().ok_or(EngineError::NoProjectOpen)?;
            let label = if imported_count == 1 {
                format!("Import \"{}\"", to_add[0].name)
            } else {
                format!("Import {imported_count} media items")
            };
            let updated = current.with_added_media_batch(to_add)?;
            self.apply_project_edit_public("media.commit_import", label, updated);
        }
        Ok(json!({
            "imported_ids": imported_ids,
            "skipped": skipped,
            "total_imported": imported_count,
            "project": self.project_summary()?,
        }))
    }

    pub(crate) fn dispatch_media_list(&mut self, params: &Value) -> Result<Value, EngineError> {
        let query: MediaQuery = parse_params(params)?;
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let filtered = filter_and_sort_media(&current.media, &current.bins, &query);
        let bins: Vec<&MediaBin> = current.bins.iter().collect();
        Ok(json!({
            "items": filtered,
            "bins": bins,
            "total_count": filtered.len(),
        }))
    }

    pub(crate) fn dispatch_media_info(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            media_id: String,
        }
        let parsed: Params = parse_params(params)?;
        let id = MediaId::parse(&parsed.media_id)?;
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let item =
            current.media.iter().find(|m| m.id == id).ok_or_else(|| {
                EngineError::InvalidParams(format!("media item '{id}' not found"))
            })?;
        to_json_value(item)
    }

    pub(crate) fn dispatch_media_remove(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            media_ids: Vec<String>,
        }
        let parsed: Params = parse_params(params)?;
        let ids: Vec<MediaId> = parsed
            .media_ids
            .into_iter()
            .map(MediaId::parse)
            .collect::<Result<_, _>>()?;
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let (updated, removed) = current.with_removed_media(&ids)?;
        let label = if removed == 1 {
            "Remove media item".to_owned()
        } else {
            format!("Remove {removed} media items")
        };
        self.apply_project_edit_public("media.remove", label, updated);
        Ok(json!({ "removed": removed, "project": self.project_summary()? }))
    }

    pub(crate) fn dispatch_media_move(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            media_ids: Vec<String>,
            bin_id: Option<String>,
        }
        let parsed: Params = parse_params(params)?;
        let ids: Vec<MediaId> = parsed
            .media_ids
            .into_iter()
            .map(MediaId::parse)
            .collect::<Result<_, _>>()?;
        let bin_id = parsed.bin_id.map(BinId::parse).transpose()?;
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let (updated, moved) = current.with_media_moved_to_bin(&ids, bin_id.as_ref())?;
        let label = if moved == 1 {
            "Move media item".to_owned()
        } else {
            format!("Move {moved} media items")
        };
        self.apply_project_edit_public("media.move", label, updated);
        Ok(json!({ "moved": moved, "project": self.project_summary()? }))
    }

    pub(crate) fn dispatch_media_copy(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            media_ids: Vec<String>,
            bin_id: Option<String>,
        }
        let parsed: Params = parse_params(params)?;
        if parsed.media_ids.is_empty() {
            return Err(EngineError::InvalidParams(
                "media_ids cannot be empty".to_owned(),
            ));
        }
        let ids: Vec<MediaId> = parsed
            .media_ids
            .into_iter()
            .map(MediaId::parse)
            .collect::<Result<_, _>>()?;
        let bin_id = parsed.bin_id.map(BinId::parse).transpose()?;

        let sources: Vec<MediaItem> = {
            let current = self.project().ok_or(EngineError::NoProjectOpen)?;
            if let Some(target_bin) = &bin_id
                && !current.bins.iter().any(|b| &b.id == target_bin)
            {
                return Err(EngineError::InvalidParams(format!(
                    "bin '{target_bin}' not found"
                )));
            }
            let id_set: BTreeSet<&str> = ids.iter().map(MediaId::as_str).collect();
            current
                .media
                .iter()
                .filter(|m| id_set.contains(m.id.as_str()))
                .cloned()
                .collect()
        };
        if sources.is_empty() {
            return Err(EngineError::InvalidParams(
                "no matching media items found to copy".to_owned(),
            ));
        }

        let ts = now_epoch_ms();
        let mut duplicates = Vec::with_capacity(sources.len());
        let mut copied_ids = Vec::with_capacity(sources.len());
        for src in sources {
            let new_id = self.next_media_id()?;
            copied_ids.push(new_id.as_str().to_owned());
            let dup = MediaItem::new(
                new_id,
                &src.name,
                &src.path,
                src.kind,
                bin_id.clone(),
                src.label,
                src.metadata,
                src.offline,
                ts,
            )?;
            duplicates.push(dup);
        }
        let copied = duplicates.len();
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let label = if copied == 1 {
            "Copy media item".to_owned()
        } else {
            format!("Copy {copied} media items")
        };
        let updated = current.with_added_media_batch(duplicates)?;
        self.apply_project_edit_public("media.copy", label, updated);
        Ok(json!({
            "copied_ids": copied_ids,
            "copied": copied,
            "project": self.project_summary()?,
        }))
    }

    pub(crate) fn dispatch_media_set_label(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            media_ids: Vec<String>,
            label: MediaLabel,
        }
        let parsed: Params = parse_params(params)?;
        let ids: Vec<MediaId> = parsed
            .media_ids
            .into_iter()
            .map(MediaId::parse)
            .collect::<Result<_, _>>()?;
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let (updated, count) = current.with_media_label(&ids, parsed.label)?;
        let label_text = format!("Set label to {}", parsed.label.display_name());
        self.apply_project_edit_public("media.set_label", label_text, updated);
        Ok(json!({ "updated": count, "project": self.project_summary()? }))
    }

    pub(crate) fn dispatch_media_check_offline(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            #[serde(default)]
            media_ids: Option<Vec<String>>,
        }
        let parsed: Params = parse_params(params)?;
        let filter_ids: Option<BTreeSet<String>> =
            parsed.media_ids.map(|list| list.into_iter().collect());
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let mut statuses = Vec::new();
        let mut offline_ids = Vec::new();
        let mut online_ids = Vec::new();

        for item in &current.media {
            if let Some(filter) = &filter_ids
                && !filter.contains(item.id.as_str())
            {
                continue;
            }
            let offline = is_media_offline(item);
            statuses.push((item.id.clone(), offline));
            if offline {
                offline_ids.push(item.id.as_str().to_owned());
            } else {
                online_ids.push(item.id.as_str().to_owned());
            }
        }
        let checked = statuses.len();
        self.apply_offline_statuses_internal(&statuses);
        Ok(json!({
            "checked": checked,
            "offline_ids": offline_ids,
            "online_ids": online_ids,
        }))
    }

    pub(crate) fn dispatch_media_relink(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            media_id: String,
            path: String,
        }
        let parsed: Params = parse_params(params)?;
        let id = MediaId::parse(&parsed.media_id)?;
        let path = PathBuf::from(&parsed.path);
        let backend = FfmpegCliBackend::default();
        let outcome = backend.probe_file(&path)?;
        let new_name = path
            .file_name()
            .map_or_else(|| parsed.path.clone(), |n| n.to_string_lossy().into_owned());
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let updated =
            current.with_media_relinked(&id, &parsed.path, &new_name, outcome.metadata)?;
        let label = format!("Relink \"{new_name}\"");
        self.apply_project_edit_public("media.relink", label, updated);
        Ok(json!({
            "media_id": id.as_str(),
            "path": parsed.path,
            "project": self.project_summary()?,
        }))
    }

    pub(crate) fn dispatch_media_probe(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            path: String,
        }
        let parsed: Params = parse_params(params)?;
        let backend = FfmpegCliBackend::default();
        let outcome = backend.probe_file(Path::new(&parsed.path))?;
        Ok(json!({
            "path": parsed.path,
            "kind": outcome.kind,
            "metadata": outcome.metadata,
        }))
    }

    pub(crate) fn dispatch_media_thumbnail(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            #[serde(default)]
            media_id: Option<String>,
            #[serde(default)]
            path: Option<String>,
            #[serde(default = "default_thumb_w")]
            max_width: u32,
            #[serde(default = "default_thumb_h")]
            max_height: u32,
        }
        let parsed: Params = parse_params(params)?;
        let (target_path, kind, duration) = if let Some(mid) = parsed.media_id {
            let id = MediaId::parse(&mid)?;
            let current = self.project().ok_or(EngineError::NoProjectOpen)?;
            let item = current.media.iter().find(|m| m.id == id).ok_or_else(|| {
                EngineError::InvalidParams(format!("media item '{id}' not found"))
            })?;
            (PathBuf::from(&item.path), item.kind, item.metadata.duration)
        } else if let Some(raw_path) = parsed.path {
            let path = PathBuf::from(raw_path);
            let backend = FfmpegCliBackend::default();
            let outcome = backend.probe_file(&path)?;
            (path, outcome.kind, outcome.metadata.duration)
        } else {
            return Err(EngineError::InvalidParams(
                "provide either 'media_id' or 'path'".to_owned(),
            ));
        };

        let key = ThumbnailCache::cache_key(&target_path, parsed.max_width, parsed.max_height);
        let cache = self.thumbnail_cache();
        if let Ok(mut guard) = cache.lock()
            && let Some(existing) = guard.get(&key)
        {
            return Ok(json!({
                "cached": true,
                "width": existing.width,
                "height": existing.height,
                "byte_len": existing.byte_len(),
                "cache_path": guard.entry_path(&key).map(|p| p.display().to_string()),
            }));
        }

        let backend = FfmpegCliBackend::default();
        let req = ThumbnailRequest {
            path: target_path,
            kind,
            duration,
            max_width: parsed.max_width,
            max_height: parsed.max_height,
        };
        let Some(img) = backend.extract_thumbnail(&req)? else {
            return Ok(json!({
                "cached": false,
                "available": false,
                "width": 0,
                "height": 0,
                "byte_len": 0,
                "cache_path": Value::Null,
            }));
        };
        let cache_path = cache
            .lock()
            .ok()
            .and_then(|mut guard| guard.put(&key, &img).ok().flatten())
            .map(|p| p.display().to_string());
        Ok(json!({
            "cached": false,
            "available": true,
            "width": img.width,
            "height": img.height,
            "byte_len": img.byte_len(),
            "cache_path": cache_path,
        }))
    }

    pub(crate) fn dispatch_media_cache_stats(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        let stats = self
            .thumbnail_cache()
            .lock()
            .map_err(|_| EngineError::Internal("thumbnail cache lock poisoned".into()))?
            .stats();
        to_json_value(&stats)
    }

    pub(crate) fn dispatch_media_cache_clear(
        &mut self,
        params: &Value,
    ) -> Result<Value, EngineError> {
        ensure_no_extra_keys(params, &[])?;
        let stats = self
            .thumbnail_cache()
            .lock()
            .map_err(|_| EngineError::Internal("thumbnail cache lock poisoned".into()))?
            .clear()?;
        to_json_value(&stats)
    }

    pub(crate) fn dispatch_bin_create(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            name: String,
            #[serde(default)]
            parent_id: Option<String>,
            #[serde(default)]
            label: MediaLabel,
        }
        let parsed: Params = parse_params(params)?;
        let parent_id = parsed.parent_id.map(BinId::parse).transpose()?;
        let id = self.next_bin_id()?;
        let bin = MediaBin::new(id.clone(), &parsed.name, parent_id, parsed.label)?;
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let label = format!("Create bin \"{}\"", bin.name);
        let updated = current.with_added_bin(bin)?;
        self.apply_project_edit_public("bin.create", label, updated);
        Ok(json!({ "bin_id": id.as_str(), "project": self.project_summary()? }))
    }

    pub(crate) fn dispatch_bin_rename(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            bin_id: String,
            name: String,
        }
        let parsed: Params = parse_params(params)?;
        let id = BinId::parse(&parsed.bin_id)?;
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let updated = current.with_renamed_bin(&id, &parsed.name)?;
        let label = format!("Rename bin to \"{}\"", parsed.name.trim());
        self.apply_project_edit_public("bin.rename", label, updated);
        to_json_value(&self.project_summary()?)
    }

    pub(crate) fn dispatch_bin_remove(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            bin_id: String,
        }
        let parsed: Params = parse_params(params)?;
        let id = BinId::parse(&parsed.bin_id)?;
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let updated = current.with_removed_bin(&id)?;
        let label = "Remove bin".to_owned();
        self.apply_project_edit_public("bin.remove", label, updated);
        to_json_value(&self.project_summary()?)
    }

    pub(crate) fn dispatch_bin_set_label(&mut self, params: &Value) -> Result<Value, EngineError> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Params {
            bin_id: String,
            label: MediaLabel,
        }
        let parsed: Params = parse_params(params)?;
        let id = BinId::parse(&parsed.bin_id)?;
        let current = self.project().ok_or(EngineError::NoProjectOpen)?;
        let updated = current.with_bin_label(&id, parsed.label)?;
        let label_text = format!("Set bin label to {}", parsed.label.display_name());
        self.apply_project_edit_public("bin.set_label", label_text, updated);
        to_json_value(&self.project_summary()?)
    }
}

const fn default_thumb_w() -> u32 {
    192
}

const fn default_thumb_h() -> u32 {
    108
}
