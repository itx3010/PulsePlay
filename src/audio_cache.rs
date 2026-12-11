use crate::audio::{is_playable_direct_stream_url, normalize_stream_content_type, StreamEntry};
use crate::store::JsonStore;
use futures_util::StreamExt;
use reqwest::header;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;

const AUDIO_CACHE_INDEX_FILE: &str = "audio-cache.json";
const TOUCH_PERSIST_INTERVAL_MS: u64 = 15_000;
pub const DEFAULT_AUDIO_CACHE_MAX_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_SINGLE_CACHED_TRACK_BYTES: u64 = 40 * 1024 * 1024;
pub const MIN_CACHED_TRACK_BYTES: u64 = 16 * 1024;
pub const MAX_CACHED_TRACKS: usize = 400;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioCacheEntry {
    pub id: String,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub source_title: String,
    #[serde(default)]
    pub youtube_id: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub cached_at: u64,
    #[serde(default)]
    pub last_accessed_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct AudioCacheIndex {
    #[serde(default)]
    entries: HashMap<String, AudioCacheEntry>,
}

pub fn ext_from_mime(mime: &str) -> &'static str {
    let lower = mime.to_ascii_lowercase();
    if lower.contains("webm") {
        "webm"
    } else if lower.contains("ogg") || lower.contains("opus") {
        "ogg"
    } else if lower.contains("mpeg") || lower.contains("mp3") {
        "mp3"
    } else if lower.contains("flac") {
        "flac"
    } else if lower.contains("wav") {
        "wav"
    } else {
        "m4a"
    }
}

pub fn safe_cache_filename(track_key: &str, mime: &str) -> String {
    let digest = Sha256::digest(track_key.as_bytes());
    let mut hex = String::with_capacity(24);
    for b in digest.iter().take(12) {
        hex.push_str(&format!("{b:02x}"));
    }
    format!("{hex}.{}", ext_from_mime(mime))
}

pub fn is_safe_filename(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
}

struct InflightCacheGuard {
    inflight: Arc<StdMutex<HashSet<String>>>,
    track_id: String,
}

impl Drop for InflightCacheGuard {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.inflight.lock() {
            guard.remove(&self.track_id);
        }
    }
}

pub struct AudioCacheManager {
    cache_dir: PathBuf,
    store: Arc<JsonStore>,
    max_bytes: u64,
    max_tracks: usize,
    index: RwLock<AudioCacheIndex>,
    inflight: Arc<StdMutex<HashSet<String>>>,
    last_persist_ms: AtomicU64,
}

impl AudioCacheManager {
    pub fn new(data_dir: &Path, store: Arc<JsonStore>, max_bytes: u64) -> Self {
        Self::with_limits(data_dir, store, max_bytes, MAX_CACHED_TRACKS)
    }

    pub fn with_limits(
        data_dir: &Path,
        store: Arc<JsonStore>,
        max_bytes: u64,
        max_tracks: usize,
    ) -> Self {
        let cache_dir = data_dir.join("audio-cache");
        let _ = fs::create_dir_all(&cache_dir);
        let mut loaded: AudioCacheIndex = store.read(AUDIO_CACHE_INDEX_FILE);
        let initial_len = loaded.entries.len();

        loaded.entries.retain(|_, rec| {
            if !is_safe_filename(&rec.file_name) {
                return false;
            }
            let path = cache_dir.join(&rec.file_name);
            match fs::metadata(&path) {
                Ok(meta) if meta.is_file() => {
                    let len = meta.len();
                    len > 0 && len <= MAX_SINGLE_CACHED_TRACK_BYTES
                }
                _ => false,
            }
        });
        for rec in loaded.entries.values_mut() {
            if let Ok(meta) = fs::metadata(cache_dir.join(&rec.file_name)) {
                rec.size_bytes = meta.len();
            }
        }

        let referenced_files: HashSet<String> = loaded
            .entries
            .values()
            .map(|r| r.file_name.clone())
            .collect();
        if let Ok(rd) = fs::read_dir(&cache_dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if name.ends_with(".part") || !referenced_files.contains(&name) {
                    let _ = fs::remove_file(path);
                }
            }
        }

        let evicted = Self::evict_lru_from_index(&mut loaded, &cache_dir, max_bytes, max_tracks);
        if loaded.entries.len() != initial_len || !evicted.is_empty() {
            let _ = store.write(AUDIO_CACHE_INDEX_FILE, &loaded);
        }

        Self {
            cache_dir,
            store,
            max_bytes,
            max_tracks,
            index: RwLock::new(loaded),
            inflight: Arc::new(StdMutex::new(HashSet::new())),
            last_persist_ms: AtomicU64::new(now_ms()),
        }
    }

    fn evict_lru_from_index(
        index: &mut AudioCacheIndex,
        cache_dir: &Path,
        max_bytes: u64,
        max_tracks: usize,
    ) -> Vec<String> {
        let mut total_bytes: u64 = index
            .entries
            .values()
            .fold(0u64, |acc, e| acc.saturating_add(e.size_bytes));
        if total_bytes <= max_bytes && index.entries.len() <= max_tracks {
            return Vec::new();
        }

        let mut order: Vec<(String, u64, u64)> = index
            .entries
            .values()
            .map(|e| (e.id.clone(), e.last_accessed_at, e.cached_at))
            .collect();
        order.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.2.cmp(&b.2)).then_with(|| a.0.cmp(&b.0)));

        let mut evicted_ids = Vec::new();
        for (id, _, _) in order {
            if total_bytes <= max_bytes && index.entries.len() <= max_tracks {
                break;
            }
            if let Some(removed) = index.entries.remove(&id) {
                total_bytes = total_bytes.saturating_sub(removed.size_bytes);
                if is_safe_filename(&removed.file_name) {
                    let _ = fs::remove_file(cache_dir.join(&removed.file_name));
                }
                evicted_ids.push(id);
            }
        }
        evicted_ids
    }

    pub fn has(&self, track_id: &str) -> bool {
        if track_id.is_empty() {
            return false;
        }
        self.index
            .read()
            .ok()
            .and_then(|g| g.entries.get(track_id).cloned())
            .is_some_and(|rec| {
                is_safe_filename(&rec.file_name) && self.cache_dir.join(&rec.file_name).is_file()
            })
    }

    pub fn stats(&self) -> (usize, u64) {
        let Ok(guard) = self.index.read() else {
            return (0, 0);
        };
        let total = guard
            .entries
            .values()
            .fold(0u64, |acc, r| acc.saturating_add(r.size_bytes));
        (guard.entries.len(), total)
    }

    pub fn get_stream_entry(&self, track_id: &str) -> Option<StreamEntry> {
        if track_id.is_empty() {
            return None;
        }
        let now = now_ms();
        let (rec, maybe_snapshot) = {
            let mut guard = self.index.write().ok()?;
            let rec = guard.entries.get_mut(track_id)?;
            if !is_safe_filename(&rec.file_name) {
                return None;
            }
            let path = self.cache_dir.join(&rec.file_name);
            if !path.is_file() {
                guard.entries.remove(track_id);
                let snap = guard.clone();
                drop(guard);
                let _ = self.store.write(AUDIO_CACHE_INDEX_FILE, &snap);
                return None;
            }
            rec.last_accessed_at = now;
            let cloned = rec.clone();
            let prev = self.last_persist_ms.load(Ordering::Relaxed);
            let snapshot = if now.saturating_sub(prev) >= TOUCH_PERSIST_INTERVAL_MS
                && self
                    .last_persist_ms
                    .compare_exchange(prev, now, Ordering::SeqCst, Ordering::Relaxed)
                    .is_ok()
            {
                Some(guard.clone())
            } else {
                None
            };
            (cloned, snapshot)
        };

        if let Some(snapshot) = maybe_snapshot {
            let store = Arc::clone(&self.store);
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                handle.spawn_blocking(move || {
                    let _ = store.write(AUDIO_CACHE_INDEX_FILE, &snapshot);
                });
            } else {
                let _ = store.write(AUDIO_CACHE_INDEX_FILE, &snapshot);
            }
        }

        let path = self.cache_dir.join(&rec.file_name);
        Some(StreamEntry {
            id: rec.id,
            kind: "local".to_string(),
            url: String::new(),
            http_headers: HashMap::new(),
            file_path: path.to_string_lossy().to_string(),
            mime_type: rec.mime_type,
            duration_ms: rec.duration_ms,
            source_title: rec.source_title,
            youtube_id: rec.youtube_id,
            artist: rec.artist,
            title: rec.title,
            expires_at: u64::MAX,
        })
    }

    pub fn invalidate(&self, track_id: &str) -> bool {
        if track_id.is_empty() {
            return false;
        }
        let (removed, snapshot) = {
            let Ok(mut guard) = self.index.write() else {
                return false;
            };
            let removed = guard.entries.remove(track_id);
            (removed, guard.clone())
        };
        if let Some(rec) = removed {
            if is_safe_filename(&rec.file_name) {
                let _ = fs::remove_file(self.cache_dir.join(&rec.file_name));
            }
            self.last_persist_ms.store(now_ms(), Ordering::Relaxed);
            let _ = self.store.write(AUDIO_CACHE_INDEX_FILE, &snapshot);
            return true;
        }
        false
    }

    pub fn record_existing_file(
        &self,
        entry: &StreamEntry,
        file_name: String,
        mime_type: String,
        size_bytes: u64,
    ) -> Result<AudioCacheEntry, String> {
        if entry.id.trim().is_empty() {
            return Err("Track ID is required for audio cache.".to_string());
        }
        if !is_safe_filename(&file_name) {
            return Err("Invalid cache filename.".to_string());
        }
        if size_bytes == 0 || size_bytes > MAX_SINGLE_CACHED_TRACK_BYTES {
            return Err("Cached audio size out of allowed bounds.".to_string());
        }
        if size_bytes > self.max_bytes {
            return Err("Cached audio exceeds total cache budget.".to_string());
        }

        let now = now_ms();
        let rec = AudioCacheEntry {
            id: entry.id.clone(),
            file_name,
            mime_type,
            size_bytes,
            duration_ms: entry.duration_ms,
            source_title: if entry.source_title.is_empty() {
                entry.title.clone()
            } else {
                entry.source_title.clone()
            },
            youtube_id: entry.youtube_id.clone(),
            artist: entry.artist.clone(),
            title: entry.title.clone(),
            cached_at: now,
            last_accessed_at: now,
        };

        let (old_file_to_remove, snapshot) = {
            let mut guard = self
                .index
                .write()
                .map_err(|_| "Audio cache lock poisoned".to_string())?;
            let old_file = guard.entries.get(&rec.id).and_then(|prev| {
                if prev.file_name != rec.file_name && is_safe_filename(&prev.file_name) {
                    Some(prev.file_name.clone())
                } else {
                    None
                }
            });
            guard.entries.insert(rec.id.clone(), rec.clone());
            Self::evict_lru_from_index(&mut guard, &self.cache_dir, self.max_bytes, self.max_tracks);
            (old_file, guard.clone())
        };

        if let Some(old_name) = old_file_to_remove {
            let _ = fs::remove_file(self.cache_dir.join(old_name));
        }

        self.last_persist_ms.store(now, Ordering::Relaxed);
        self.store.write(AUDIO_CACHE_INDEX_FILE, &snapshot)?;
        Ok(rec)
    }

    pub fn cache_in_background(self: &Arc<Self>, http: Client, entry: StreamEntry) {
        if entry.id.trim().is_empty()
            || entry.kind == "local"
            || !is_playable_direct_stream_url(&entry.url)
            || self.max_bytes < MIN_CACHED_TRACK_BYTES
        {
            return;
        }
        if self.has(&entry.id) {
            return;
        }
        {
            let Ok(mut inflight) = self.inflight.lock() else {
                return;
            };
            if !inflight.insert(entry.id.clone()) {
                return;
            }
        }

        let manager = Arc::clone(self);
        tokio::spawn(async move {
            let _guard = InflightCacheGuard {
                inflight: Arc::clone(&manager.inflight),
                track_id: entry.id.clone(),
            };
            let _ = manager.download_and_store(http, entry).await;
        });
    }

    async fn download_and_store(&self, http: Client, entry: StreamEntry) -> Result<(), String> {
        let mut req = http
            .get(&entry.url)
            .header(header::RANGE, "bytes=0-");
        for (k, v) in &entry.http_headers {
            if matches!(
                k.to_ascii_lowercase().as_str(),
                "user-agent" | "referer" | "accept-language"
            ) {
                req = req.header(k.as_str(), v.as_str());
            }
        }

        let resp = req
            .send()
            .await
            .map_err(|e| format!("Audio cache download failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Audio cache upstream status {}", resp.status()));
        }

        let Some(content_type) = normalize_stream_content_type(
            resp.headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            &entry.mime_type,
        ) else {
            return Err("Upstream returned non-audio content for cache.".to_string());
        };

        let expected_len = resp.content_length();
        if let Some(len) = expected_len {
            if len < MIN_CACHED_TRACK_BYTES
                || len > MAX_SINGLE_CACHED_TRACK_BYTES
                || len > self.max_bytes
            {
                return Err("Audio stream size out of cache limits.".to_string());
            }
        }

        let _ = fs::create_dir_all(&self.cache_dir);
        let file_name = safe_cache_filename(&entry.id, &content_type);
        if !is_safe_filename(&file_name) {
            return Err("Invalid generated cache filename.".to_string());
        }
        let final_path = self.cache_dir.join(&file_name);
        let tmp_path = self
            .cache_dir
            .join(format!("{file_name}.{}.part", now_ms()));

        let mut file = tokio::fs::File::create(&tmp_path)
            .await
            .map_err(|e| format!("Failed creating cache temp file: {e}"))?;
        let mut written: u64 = 0;
        let mut stream = resp.bytes_stream();
        let max_allowed = MAX_SINGLE_CACHED_TRACK_BYTES.min(self.max_bytes);

        while let Some(chunk) = stream.next().await {
            let bytes = match chunk {
                Ok(b) => b,
                Err(e) => {
                    drop(file);
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    return Err(format!("Audio cache stream interrupted: {e}"));
                }
            };
            written = written.saturating_add(bytes.len() as u64);
            if written > max_allowed {
                drop(file);
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err("Audio stream exceeded cache single-file cap.".to_string());
            }
            if let Err(e) = file.write_all(&bytes).await {
                drop(file);
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err(format!("Audio cache write failed: {e}"));
            }
        }

        if let Err(e) = file.flush().await {
            drop(file);
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(format!("Audio cache flush failed: {e}"));
        }
        drop(file);

        if written < MIN_CACHED_TRACK_BYTES {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err("Audio cache payload below minimum size.".to_string());
        }
        if let Some(expected) = expected_len {
            if written != expected {
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err("Audio cache payload truncated.".to_string());
            }
        }

        if let Err(e) = tokio::fs::rename(&tmp_path, &final_path).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(format!("Failed finalizing cached audio file: {e}"));
        }

        let mime_clean = content_type
            .split(';')
            .next()
            .unwrap_or("audio/mp4")
            .trim()
            .to_string();
        if let Err(e) = self.record_existing_file(&entry, file_name, mime_clean, written) {
            let _ = tokio::fs::remove_file(&final_path).await;
            return Err(e);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ext_from_mime, is_safe_filename, now_ms, safe_cache_filename, AudioCacheManager,
        MAX_SINGLE_CACHED_TRACK_BYTES,
    };
    use crate::audio::StreamEntry;
    use crate::store::JsonStore;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_cache_dir(label: &str) -> PathBuf {
        let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "pulseplay_audiocache_{label}_{}_{}_{}",
            std::process::id(),
            now_ms(),
            seq
        ))
    }

    fn sample_entry(id: &str, yt: &str) -> StreamEntry {
        StreamEntry {
            id: id.to_string(),
            kind: "remote".to_string(),
            url: "https://rr1---sn.googlevideo.com/videoplayback?itag=140".to_string(),
            mime_type: "audio/mp4".to_string(),
            duration_ms: 212_000,
            source_title: format!("Title {id}"),
            youtube_id: yt.to_string(),
            artist: "Artist".to_string(),
            title: format!("Song {id}"),
            ..Default::default()
        }
    }

    #[test]
    fn test_safe_cache_filename_and_validation() {
        let name = safe_cache_filename("../../etc/passwd", "audio/mp4");
        assert!(name.ends_with(".m4a"));
        assert!(is_safe_filename(&name));
        assert!(!is_safe_filename("../evil.m4a"));
        assert!(!is_safe_filename("nested/file.m4a"));
        assert!(!is_safe_filename("nested\\file.m4a"));
        assert!(!is_safe_filename(""));
        assert_eq!(ext_from_mime("audio/webm"), "webm");
        assert_eq!(ext_from_mime("audio/ogg"), "ogg");
        assert_eq!(ext_from_mime("audio/mp4"), "m4a");
    }

    #[test]
    fn test_audio_cache_round_trip_size_guard_and_invalidation() {
        let tmp = temp_cache_dir("roundtrip");
        let store = Arc::new(JsonStore::new(tmp.clone()));
        let mgr = AudioCacheManager::new(&tmp, Arc::clone(&store), 2 * 1024 * 1024);

        let entry = sample_entry("dz_101", "dQw4w9WgXcQ");
        assert!(mgr
            .record_existing_file(&entry, "../bad.m4a".to_string(), "audio/mp4".to_string(), 1024)
            .is_err());
        assert!(mgr
            .record_existing_file(
                &entry,
                "too_big.m4a".to_string(),
                "audio/mp4".to_string(),
                MAX_SINGLE_CACHED_TRACK_BYTES + 1
            )
            .is_err());
        assert!(mgr
            .record_existing_file(&entry, "zero.m4a".to_string(), "audio/mp4".to_string(), 0)
            .is_err());

        let fname = safe_cache_filename(&entry.id, "audio/mp4");
        let file_path = tmp.join("audio-cache").join(&fname);
        fs::write(&file_path, vec![0x55u8; 32 * 1024]).unwrap();

        let rec = mgr
            .record_existing_file(&entry, fname.clone(), "audio/mp4".to_string(), 32 * 1024)
            .expect("record cache entry");
        assert_eq!(rec.id, "dz_101");
        assert!(mgr.has("dz_101"));
        assert_eq!(mgr.stats(), (1, 32 * 1024));

        let local = mgr.get_stream_entry("dz_101").expect("cached stream entry");
        assert_eq!(local.kind, "local");
        assert_eq!(local.youtube_id, "dQw4w9WgXcQ");
        assert_eq!(local.duration_ms, 212_000);
        assert!(local.file_path.ends_with(&fname));

        assert!(mgr.invalidate("dz_101"));
        assert!(!mgr.has("dz_101"));
        assert!(!file_path.exists());
        assert_eq!(mgr.stats(), (0, 0));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_audio_cache_lru_eviction_respects_recent_access() {
        let tmp = temp_cache_dir("lru");
        let store = Arc::new(JsonStore::new(tmp.clone()));
        let mgr = AudioCacheManager::with_limits(&tmp, Arc::clone(&store), 200, 10);

        for (idx, id) in ["t1", "t2"].iter().enumerate() {
            let entry = sample_entry(id, "dQw4w9WgXcQ");
            let fname = safe_cache_filename(id, "audio/mp4");
            fs::write(tmp.join("audio-cache").join(&fname), vec![idx as u8; 100]).unwrap();
            mgr.record_existing_file(&entry, fname, "audio/mp4".to_string(), 100)
                .expect("insert");
            if let Ok(mut guard) = mgr.index.write() {
                if let Some(rec) = guard.entries.get_mut(*id) {
                    rec.last_accessed_at = 1000 + (idx as u64) * 100;
                    rec.cached_at = rec.last_accessed_at;
                }
            }
        }

        assert!(mgr.get_stream_entry("t1").is_some());

        let entry3 = sample_entry("t3", "dQw4w9WgXcQ");
        let fname3 = safe_cache_filename("t3", "audio/mp4");
        fs::write(tmp.join("audio-cache").join(&fname3), vec![3u8; 100]).unwrap();
        mgr.record_existing_file(&entry3, fname3, "audio/mp4".to_string(), 100)
            .expect("insert t3");

        assert!(mgr.has("t1"));
        assert!(!mgr.has("t2"));
        assert!(mgr.has("t3"));
        assert_eq!(mgr.stats(), (2, 200));
        assert!(!tmp
            .join("audio-cache")
            .join(safe_cache_filename("t2", "audio/mp4"))
            .exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_audio_cache_startup_prunes_missing_and_stray_part_files() {
        let tmp = temp_cache_dir("prune");
        let store = Arc::new(JsonStore::new(tmp.clone()));
        let mgr = AudioCacheManager::new(&tmp, Arc::clone(&store), 1024 * 1024);

        let e_keep = sample_entry("keep", "dQw4w9WgXcQ");
        let f_keep = safe_cache_filename("keep", "audio/mp4");
        fs::write(tmp.join("audio-cache").join(&f_keep), vec![1u8; 64]).unwrap();
        mgr.record_existing_file(&e_keep, f_keep.clone(), "audio/mp4".to_string(), 64)
            .unwrap();

        let e_gone = sample_entry("gone", "dQw4w9WgXcQ");
        let f_gone = safe_cache_filename("gone", "audio/mp4");
        let gone_path = tmp.join("audio-cache").join(&f_gone);
        fs::write(&gone_path, vec![2u8; 64]).unwrap();
        mgr.record_existing_file(&e_gone, f_gone, "audio/mp4".to_string(), 64)
            .unwrap();

        fs::remove_file(&gone_path).unwrap();
        let part_path = tmp.join("audio-cache").join("orphan.m4a.12345.part");
        fs::write(&part_path, b"partial").unwrap();

        let reloaded = AudioCacheManager::new(&tmp, Arc::clone(&store), 1024 * 1024);
        assert!(reloaded.has("keep"));
        assert!(!reloaded.has("gone"));
        assert!(!part_path.exists());
        assert_eq!(reloaded.stats(), (1, 64));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn test_audio_cache_background_download_and_integrity_checks() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let payload = vec![0xABu8; 24 * 1024];
        let payload_clone = payload.clone();

        let server = tokio::spawn(async move {
            for _ in 0..3 {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                let mut req_buf = [0u8; 1024];
                let n = sock.read(&mut req_buf).await.unwrap_or(0);
                let req_str = String::from_utf8_lossy(&req_buf[..n]);
                if req_str.starts_with("GET /good ") {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: audio/mp4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        payload_clone.len()
                    );
                    let _ = sock.write_all(header.as_bytes()).await;
                    let _ = sock.write_all(&payload_clone).await;
                } else if req_str.starts_with("GET /html ") {
                    let body = vec![b'x'; 20 * 1024];
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = sock.write_all(header.as_bytes()).await;
                    let _ = sock.write_all(&body).await;
                } else {
                    let header = "HTTP/1.1 200 OK\r\nContent-Type: audio/mp4\r\nContent-Length: 50000\r\nConnection: close\r\n\r\n";
                    let _ = sock.write_all(header.as_bytes()).await;
                    let _ = sock.write_all(&[0u8; 18 * 1024]).await;
                }
            }
        });

        let tmp = temp_cache_dir("bg_http");
        let store = Arc::new(JsonStore::new(tmp.clone()));
        let mgr = Arc::new(AudioCacheManager::new(&tmp, Arc::clone(&store), 1024 * 1024));
        let client = reqwest::Client::new();

        let mut good_entry = sample_entry("dz_good", "dQw4w9WgXcQ");
        good_entry.url = format!("http://{addr}/good");
        mgr.cache_in_background(client.clone(), good_entry);

        let mut html_entry = sample_entry("dz_html", "dQw4w9WgXcQ");
        html_entry.url = format!("http://{addr}/html");
        assert!(mgr.download_and_store(client.clone(), html_entry).await.is_err());

        let mut trunc_entry = sample_entry("dz_trunc", "dQw4w9WgXcQ");
        trunc_entry.url = format!("http://{addr}/trunc");
        assert!(mgr.download_and_store(client.clone(), trunc_entry).await.is_err());

        for _ in 0..40 {
            if mgr.has("dz_good") {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }

        assert!(mgr.has("dz_good"));
        assert!(!mgr.has("dz_html"));
        assert!(!mgr.has("dz_trunc"));
        let cached = mgr.get_stream_entry("dz_good").expect("cached entry");
        assert_eq!(cached.kind, "local");
        assert_eq!(fs::read(&cached.file_path).unwrap(), payload);

        let _ = server.await;
        let _ = fs::remove_dir_all(&tmp);
    }
}
