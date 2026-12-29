//! Size-limited memory + disk LRU thumbnail cache using compact validated `KTHM` files.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::error::MediaError;
use crate::probe::MAX_THUMB_DIMENSION;

const THUMB_MAGIC: &[u8; 4] = b"KTHM";
const THUMB_FORMAT_VERSION: u8 = 1;
const THUMB_HEADER_LEN: usize = 10;
const MAX_IN_MEMORY_CACHE_BYTES: usize = 16 * 1024 * 1024;
const DEFAULT_MAX_DISK_BYTES: u64 = 256 * 1024 * 1024;

static CACHE_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Decoded RGBA8 thumbnail image ready for GPU upload or inspection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbnailImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl ThumbnailImage {
    /// Serialized RGBA byte length (`width * height * 4`).
    #[must_use]
    pub fn byte_len(&self) -> usize {
        self.rgba.len()
    }
}

/// Statistics reported by `media.cache_stats`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheStats {
    pub entry_count: usize,
    pub total_bytes: u64,
    pub max_bytes: u64,
    pub cache_dir: Option<String>,
}

struct MemoryEntry {
    image: ThumbnailImage,
    last_used: u64,
}

/// Two-tier thumbnail cache (bounded 16 MiB RAM + configurable disk LRU).
pub struct ThumbnailCache {
    dir: Option<PathBuf>,
    max_disk_bytes: u64,
    mem: HashMap<String, MemoryEntry>,
    mem_bytes: usize,
    clock: u64,
}

impl std::fmt::Debug for ThumbnailCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ThumbnailCache")
            .field("dir", &self.dir)
            .field("max_disk_bytes", &self.max_disk_bytes)
            .field("mem_entries", &self.mem.len())
            .field("mem_bytes", &self.mem_bytes)
            .finish()
    }
}

impl Default for ThumbnailCache {
    fn default() -> Self {
        Self::new(None, DEFAULT_MAX_DISK_BYTES)
    }
}

impl ThumbnailCache {
    /// Creates a thumbnail cache rooted at `dir` (or memory-only if `None`).
    #[must_use]
    pub fn new(dir: Option<PathBuf>, max_disk_bytes: u64) -> Self {
        Self {
            dir,
            max_disk_bytes: max_disk_bytes.max(1024 * 1024),
            mem: HashMap::new(),
            mem_bytes: 0,
            clock: 0,
        }
    }

    /// Computes a deterministic hex key factoring in path, file size, mtime, and requested size.
    #[must_use]
    pub fn cache_key(path: &Path, max_w: u32, max_h: u32) -> String {
        let (size, mtime_ms) = fs::metadata(path)
            .map(|m| {
                let ms = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                    .map_or(0_u64, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
                (m.len(), ms)
            })
            .unwrap_or((0, 0));
        let path_str = path.to_string_lossy();
        let h1 = fnv1a_64(0xcbf2_9ce4_8422_2325, path_str.as_bytes());
        let mut h2 = fnv1a_64(0x9e37_79b9_7f4a_7c15, &size.to_le_bytes());
        h2 = fnv1a_64(h2, &mtime_ms.to_le_bytes());
        h2 = fnv1a_64(h2, &max_w.to_le_bytes());
        h2 = fnv1a_64(h2, &max_h.to_le_bytes());
        format!("{h1:016x}{h2:016x}")
    }

    /// Returns the disk cache path for a key, if disk caching is enabled.
    #[must_use]
    pub fn entry_path(&self, key: &str) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(format!("{key}.kthm")))
    }

    /// Updates the disk cache limit and evicts oldest entries if currently over budget.
    pub fn set_max_disk_bytes(&mut self, max_bytes: u64) {
        self.max_disk_bytes = max_bytes.max(1024 * 1024);
        let _ = self.evict_disk_if_needed();
    }

    /// Fetches a thumbnail from memory or disk cache without regenerating it.
    pub fn get(&mut self, key: &str) -> Option<ThumbnailImage> {
        if let Some(entry) = self.mem.get_mut(key) {
            self.clock = self.clock.wrapping_add(1);
            entry.last_used = self.clock;
            return Some(entry.image.clone());
        }
        let disk_path = self.entry_path(key)?;
        let image = read_kthm(&disk_path).ok()?;
        self.insert_memory(key, image.clone());
        Some(image)
    }

    /// Stores a generated thumbnail in memory and atomically on disk, enforcing eviction limits.
    ///
    /// # Errors
    /// Returns [`MediaError::CacheError`] if disk writing fails.
    pub fn put(
        &mut self,
        key: &str,
        image: &ThumbnailImage,
    ) -> Result<Option<PathBuf>, MediaError> {
        self.insert_memory(key, image.clone());
        let Some(dir) = self.dir.clone() else {
            return Ok(None);
        };
        fs::create_dir_all(&dir)
            .map_err(|err| MediaError::CacheError(format!("create cache dir: {err}")))?;
        let target = dir.join(format!("{key}.kthm"));
        write_kthm_atomic(&target, image)?;
        let _ = self.evict_disk_if_needed();
        Ok(Some(target))
    }

    /// Deletes all cached thumbnails from memory and disk.
    ///
    /// # Errors
    /// Returns [`MediaError::CacheError`] if scanning the cache directory fails.
    pub fn clear(&mut self) -> Result<CacheStats, MediaError> {
        self.mem.clear();
        self.mem_bytes = 0;
        if let Some(dir) = &self.dir
            && dir.exists()
        {
            for entry in fs::read_dir(dir)
                .map_err(|err| MediaError::CacheError(format!("read cache dir: {err}")))?
                .flatten()
            {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("kthm") {
                    let _ = fs::remove_file(path);
                }
            }
        }
        Ok(self.stats())
    }

    /// Returns current disk cache usage statistics.
    #[must_use]
    pub fn stats(&self) -> CacheStats {
        let mut entry_count = 0_usize;
        let mut total_bytes = 0_u64;
        if let Some(dir) = &self.dir
            && let Ok(rd) = fs::read_dir(dir)
        {
            for entry in rd.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("kthm")
                    && let Ok(meta) = entry.metadata()
                {
                    entry_count += 1;
                    total_bytes = total_bytes.saturating_add(meta.len());
                }
            }
        } else {
            entry_count = self.mem.len();
            total_bytes = self.mem_bytes as u64;
        }
        CacheStats {
            entry_count,
            total_bytes,
            max_bytes: self.max_disk_bytes,
            cache_dir: self.dir.as_ref().map(|d| d.display().to_string()),
        }
    }

    fn insert_memory(&mut self, key: &str, image: ThumbnailImage) {
        let size = image.byte_len();
        if size > MAX_IN_MEMORY_CACHE_BYTES {
            return;
        }
        if let Some(old) = self.mem.remove(key) {
            self.mem_bytes = self.mem_bytes.saturating_sub(old.image.byte_len());
        }
        while self.mem_bytes.saturating_add(size) > MAX_IN_MEMORY_CACHE_BYTES {
            let oldest_key = self
                .mem
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone());
            let Some(evict) = oldest_key else {
                break;
            };
            if let Some(removed) = self.mem.remove(&evict) {
                self.mem_bytes = self.mem_bytes.saturating_sub(removed.image.byte_len());
            }
        }
        self.clock = self.clock.wrapping_add(1);
        self.mem_bytes = self.mem_bytes.saturating_add(size);
        self.mem.insert(
            key.to_owned(),
            MemoryEntry {
                image,
                last_used: self.clock,
            },
        );
    }

    fn evict_disk_if_needed(&self) -> Result<(), MediaError> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        if !dir.exists() {
            return Ok(());
        }
        let mut entries: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        let mut total = 0_u64;
        for entry in fs::read_dir(dir)
            .map_err(|err| MediaError::CacheError(format!("scan cache dir: {err}")))?
            .flatten()
        {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("kthm") {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                let len = meta.len();
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                total = total.saturating_add(len);
                entries.push((mtime, len, path));
            }
        }
        if total <= self.max_disk_bytes {
            return Ok(());
        }
        entries.sort_by_key(|(mtime, _, _)| *mtime);
        for (_, len, path) in entries {
            if total <= self.max_disk_bytes {
                break;
            }
            if fs::remove_file(path).is_ok() {
                total = total.saturating_sub(len);
            }
        }
        Ok(())
    }
}

fn fnv1a_64(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn write_kthm_atomic(path: &Path, img: &ThumbnailImage) -> Result<(), MediaError> {
    let w = u16::try_from(img.width)
        .map_err(|_| MediaError::CacheError("thumbnail width exceeds u16".into()))?;
    let h = u16::try_from(img.height)
        .map_err(|_| MediaError::CacheError("thumbnail height exceeds u16".into()))?;
    let expected = (img.width as usize)
        .checked_mul(img.height as usize)
        .and_then(|p| p.checked_mul(4))
        .ok_or_else(|| MediaError::CacheError("thumbnail size overflow".into()))?;
    if img.rgba.len() != expected {
        return Err(MediaError::CacheError(
            "thumbnail buffer length mismatch".into(),
        ));
    }

    let seq = CACHE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let tmp = path.with_extension(format!("{pid}.{seq}.tmp"));
    let mut file = File::create(&tmp)
        .map_err(|err| MediaError::CacheError(format!("create temp thumb: {err}")))?;
    let mut header = [0_u8; THUMB_HEADER_LEN];
    header[0..4].copy_from_slice(THUMB_MAGIC);
    header[4] = THUMB_FORMAT_VERSION;
    header[5] = 0;
    header[6..8].copy_from_slice(&w.to_le_bytes());
    header[8..10].copy_from_slice(&h.to_le_bytes());

    let res = file
        .write_all(&header)
        .and_then(|()| file.write_all(&img.rgba))
        .and_then(|()| file.flush());
    drop(file);
    if let Err(err) = res {
        let _ = fs::remove_file(&tmp);
        return Err(MediaError::CacheError(format!("write temp thumb: {err}")));
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(MediaError::CacheError(format!("commit thumb: {err}")));
    }
    Ok(())
}

fn read_kthm(path: &Path) -> Result<ThumbnailImage, MediaError> {
    let mut file = File::open(path)
        .map_err(|err| MediaError::CacheError(format!("open cached thumb: {err}")))?;
    let mut header = [0_u8; THUMB_HEADER_LEN];
    file.read_exact(&mut header)
        .map_err(|err| MediaError::CacheError(format!("read thumb header: {err}")))?;
    if &header[0..4] != THUMB_MAGIC || header[4] != THUMB_FORMAT_VERSION {
        return Err(MediaError::CacheError("invalid KTHM header".into()));
    }
    let width = u32::from(u16::from_le_bytes([header[6], header[7]]));
    let height = u32::from(u16::from_le_bytes([header[8], header[9]]));
    if width == 0 || height == 0 || width > MAX_THUMB_DIMENSION || height > MAX_THUMB_DIMENSION {
        return Err(MediaError::CacheError(
            "cached thumb dimensions out of bounds".into(),
        ));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|p| p.checked_mul(4))
        .ok_or_else(|| MediaError::CacheError("cached thumb size overflow".into()))?;
    let mut rgba = Vec::with_capacity(expected);
    file.take(expected as u64)
        .read_to_end(&mut rgba)
        .map_err(|err| MediaError::CacheError(format!("read thumb pixels: {err}")))?;
    if rgba.len() != expected {
        return Err(MediaError::CacheError("cached thumb truncated".into()));
    }
    Ok(ThumbnailImage {
        width,
        height,
        rgba,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn kthm_roundtrip_and_clear() {
        let dir = std::env::temp_dir().join(format!("kiri_thumb_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut cache = ThumbnailCache::new(Some(dir.clone()), 2 * 1024 * 1024);
        let img = ThumbnailImage {
            width: 4,
            height: 2,
            rgba: vec![128; 4 * 2 * 4],
        };
        cache.put("abc123", &img).unwrap();
        assert_eq!(cache.stats().entry_count, 1);

        // Drop memory copy and reload purely from disk.
        let mut reloaded = ThumbnailCache::new(Some(dir.clone()), 2 * 1024 * 1024);
        assert_eq!(reloaded.get("abc123"), Some(img));
        let stats = reloaded.clear().unwrap();
        assert_eq!(stats.entry_count, 0);
        let _ = fs::remove_dir_all(&dir);
    }
}
