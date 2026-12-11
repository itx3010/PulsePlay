use crate::audio::{make_track_key, AudioResolver, ResolveInput, StreamEntry};
use crate::models::Track;
use crate::store::JsonStore;
use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;

const DOWNLOADS_INDEX_FILE: &str = "downloads.json";
const MAX_OFFLINE_TRACK_BYTES: u64 = 80 * 1024 * 1024;
const MAX_PLAYLIST_PIN_BATCH: usize = 100;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineTrackRecord {
    pub id: String,
    pub track: Track,
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub downloaded_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct DownloadIndex {
    #[serde(default)]
    entries: HashMap<String, OfflineTrackRecord>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsSummary {
    pub tracks: Vec<OfflineTrackRecord>,
    pub offline_ids: Vec<String>,
    pub count: usize,
    pub total_bytes: u64,
    pub active_jobs: usize,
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

pub fn safe_download_filename(track_key: &str, mime: &str) -> String {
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

pub struct DownloadManager {
    downloads_dir: PathBuf,
    store: Arc<JsonStore>,
    index: RwLock<DownloadIndex>,
    active_ids: Mutex<HashSet<String>>,
}

impl DownloadManager {
    pub fn new(data_dir: &Path, store: Arc<JsonStore>) -> Self {
        let downloads_dir = data_dir.join("downloads");
        let _ = fs::create_dir_all(&downloads_dir);
        let mut loaded: DownloadIndex = store.read(DOWNLOADS_INDEX_FILE);
        loaded.entries.retain(|_, rec| {
            is_safe_filename(&rec.file_name) && downloads_dir.join(&rec.file_name).is_file()
        });
        Self {
            downloads_dir,
            store,
            index: RwLock::new(loaded),
            active_ids: Mutex::new(HashSet::new()),
        }
    }

    pub fn get_stream_entry(&self, track_id: &str) -> Option<StreamEntry> {
        let guard = self.index.read().ok()?;
        let rec = guard.entries.get(track_id)?;
        if !is_safe_filename(&rec.file_name) {
            return None;
        }
        let path = self.downloads_dir.join(&rec.file_name);
        if !path.is_file() {
            return None;
        }
        Some(StreamEntry {
            id: rec.id.clone(),
            kind: "local".to_string(),
            url: String::new(),
            http_headers: HashMap::new(),
            file_path: path.to_string_lossy().to_string(),
            mime_type: rec.mime_type.clone(),
            duration_ms: rec.track.duration_ms,
            source_title: rec.track.title.clone(),
            youtube_id: rec.track.youtube_id.clone(),
            artist: rec.track.artist.clone(),
            title: rec.track.title.clone(),
            expires_at: u64::MAX,
        })
    }

    pub fn is_downloaded(&self, track_id: &str) -> bool {
        self.index
            .read()
            .ok()
            .and_then(|g| g.entries.get(track_id).cloned())
            .is_some_and(|rec| {
                is_safe_filename(&rec.file_name) && self.downloads_dir.join(&rec.file_name).is_file()
            })
    }

    pub async fn summary(&self) -> DownloadsSummary {
        let active_jobs = self.active_ids.lock().await.len();
        let mut tracks: Vec<OfflineTrackRecord> = self
            .index
            .read()
            .map(|g| g.entries.values().cloned().collect())
            .unwrap_or_default();
        tracks.sort_by(|a, b| b.downloaded_at.cmp(&a.downloaded_at));
        let total_bytes: u64 = tracks.iter().map(|t| t.size_bytes).sum();
        let offline_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
        let count = tracks.len();
        DownloadsSummary {
            tracks,
            offline_ids,
            count,
            total_bytes,
            active_jobs,
        }
    }

    pub fn offline_ids_and_bytes(&self) -> (Vec<String>, u64) {
        let Ok(guard) = self.index.read() else {
            return (Vec::new(), 0);
        };
        let mut ids = Vec::with_capacity(guard.entries.len());
        let mut total = 0u64;
        for rec in guard.entries.values() {
            ids.push(rec.id.clone());
            total = total.saturating_add(rec.size_bytes);
        }
        (ids, total)
    }

    pub fn record_existing_file(
        &self,
        track: Track,
        file_name: String,
        mime_type: String,
        size_bytes: u64,
    ) -> Result<OfflineTrackRecord, String> {
        if !is_safe_filename(&file_name) {
            return Err("Invalid offline filename.".to_string());
        }
        if size_bytes == 0 || size_bytes > MAX_OFFLINE_TRACK_BYTES {
            return Err("Audio file size out of allowed offline limits.".to_string());
        }
        let id = make_track_key(&track.id, &track.artist, &track.title);
        let mut normalized = track;
        normalized.id = id.clone();
        let rec = OfflineTrackRecord {
            id: id.clone(),
            track: normalized,
            file_name,
            mime_type,
            size_bytes,
            downloaded_at: now_ms(),
        };
        let snapshot = {
            let mut guard = self
                .index
                .write()
                .map_err(|_| "Downloads lock poisoned".to_string())?;
            guard.entries.insert(id, rec.clone());
            guard.clone()
        };
        self.store.write(DOWNLOADS_INDEX_FILE, &snapshot)?;
        Ok(rec)
    }

    pub async fn pin_track(
        &self,
        mut track: Track,
        audio: &Arc<AudioResolver>,
        stream_http: &Client,
    ) -> Result<OfflineTrackRecord, String> {
        if track.title.trim().is_empty() && track.artist.trim().is_empty() {
            return Err("Track title or artist is required.".to_string());
        }
        let track_id = make_track_key(&track.id, &track.artist, &track.title);
        track.id = track_id.clone();

        if let Ok(guard) = self.index.read() {
            if let Some(existing) = guard.entries.get(&track_id) {
                if is_safe_filename(&existing.file_name)
                    && self.downloads_dir.join(&existing.file_name).is_file()
                {
                    return Ok(existing.clone());
                }
            }
        }

        {
            let mut active = self.active_ids.lock().await;
            if !active.insert(track_id.clone()) {
                return Err("Track is already downloading.".to_string());
            }
        }

        let res = self
            .download_track_inner(track, audio, stream_http)
            .await;

        {
            let mut active = self.active_ids.lock().await;
            active.remove(&track_id);
        }

        res
    }

    async fn download_track_inner(
        &self,
        track: Track,
        audio: &Arc<AudioResolver>,
        stream_http: &Client,
    ) -> Result<OfflineTrackRecord, String> {
        let entry = audio
            .resolve_track(ResolveInput {
                id: track.id.clone(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                youtube_id: track.youtube_id.clone(),
            })
            .await?;

        let _ = fs::create_dir_all(&self.downloads_dir);
        let file_name = safe_download_filename(&track.id, &entry.mime_type);
        let final_path = self.downloads_dir.join(&file_name);
        let tmp_path = self
            .downloads_dir
            .join(format!("{file_name}.{}.part", now_ms()));

        let size_bytes = if entry.kind == "local" {
            let src = PathBuf::from(&entry.file_path);
            let meta = tokio::fs::metadata(&src)
                .await
                .map_err(|e| format!("Failed reading local audio file: {e}"))?;
            if meta.len() == 0 || meta.len() > MAX_OFFLINE_TRACK_BYTES {
                return Err("Local audio file exceeds offline size cap.".to_string());
            }
            tokio::fs::copy(&src, &tmp_path)
                .await
                .map_err(|e| format!("Failed copying local audio: {e}"))?
        } else {
            let mut req = stream_http
                .get(&entry.url)
                .header(reqwest::header::RANGE, "bytes=0-");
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
                .map_err(|e| format!("Download request failed: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("Download upstream status {}", resp.status()));
            }
            let mut file = tokio::fs::File::create(&tmp_path)
                .await
                .map_err(|e| format!("Failed creating offline file: {e}"))?;
            let mut written: u64 = 0;
            let mut stream = resp.bytes_stream();
            while let Some(chunk) = stream.next().await {
                let bytes = match chunk {
                    Ok(b) => b,
                    Err(e) => {
                        drop(file);
                        let _ = tokio::fs::remove_file(&tmp_path).await;
                        return Err(format!("Download stream interrupted: {e}"));
                    }
                };
                written = written.saturating_add(bytes.len() as u64);
                if written > MAX_OFFLINE_TRACK_BYTES {
                    drop(file);
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    return Err("Audio stream exceeded 80 MB offline limit.".to_string());
                }
                if let Err(e) = file.write_all(&bytes).await {
                    drop(file);
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    return Err(format!("Failed writing offline audio: {e}"));
                }
            }
            if let Err(e) = file.flush().await {
                drop(file);
                let _ = tokio::fs::remove_file(&tmp_path).await;
                return Err(format!("Failed flushing offline audio: {e}"));
            }
            written
        };

        if size_bytes == 0 {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err("Downloaded audio was empty.".to_string());
        }

        if let Err(e) = tokio::fs::rename(&tmp_path, &final_path).await {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(format!("Failed finalizing offline file: {e}"));
        }

        self.record_existing_file(track, file_name, entry.mime_type, size_bytes)
    }

    pub fn enqueue_batch(
        self: &Arc<Self>,
        tracks: Vec<Track>,
        audio: Arc<AudioResolver>,
        stream_http: Client,
    ) -> (usize, usize) {
        let mut to_download = Vec::new();
        let mut already = 0usize;
        let mut seen = HashSet::new();
        for mut t in tracks.into_iter().take(MAX_PLAYLIST_PIN_BATCH) {
            if t.title.trim().is_empty() && t.artist.trim().is_empty() {
                continue;
            }
            let id = make_track_key(&t.id, &t.artist, &t.title);
            if !seen.insert(id.clone()) {
                continue;
            }
            t.id = id.clone();
            if self.is_downloaded(&id) {
                already += 1;
            } else {
                to_download.push(t);
            }
        }
        let queued = to_download.len();
        if queued > 0 {
            let mgr = Arc::clone(self);
            tokio::spawn(async move {
                for track in to_download {
                    let _ = mgr.pin_track(track, &audio, &stream_http).await;
                }
            });
        }
        (queued, already)
    }

    pub fn remove_track(&self, track_id: &str) -> Result<bool, String> {
        let (removed, snapshot) = {
            let mut guard = self
                .index
                .write()
                .map_err(|_| "Downloads lock poisoned".to_string())?;
            let removed = guard.entries.remove(track_id);
            (removed, guard.clone())
        };
        if let Some(rec) = removed {
            if is_safe_filename(&rec.file_name) {
                let _ = fs::remove_file(self.downloads_dir.join(&rec.file_name));
            }
            self.store.write(DOWNLOADS_INDEX_FILE, &snapshot)?;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn clear_all(&self) -> Result<usize, String> {
        let old_entries = {
            let mut guard = self
                .index
                .write()
                .map_err(|_| "Downloads lock poisoned".to_string())?;
            let old = std::mem::take(&mut guard.entries);
            old
        };
        let removed_count = old_entries.len();
        for rec in old_entries.values() {
            if is_safe_filename(&rec.file_name) {
                let _ = fs::remove_file(self.downloads_dir.join(&rec.file_name));
            }
        }
        self.store
            .write(DOWNLOADS_INDEX_FILE, &DownloadIndex::default())?;
        Ok(removed_count)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ext_from_mime, is_safe_filename, safe_download_filename, DownloadManager,
        MAX_OFFLINE_TRACK_BYTES,
    };
    use crate::models::Track;
    use crate::store::JsonStore;
    use std::fs;
    use std::sync::Arc;

    #[test]
    fn test_safe_download_filename_and_validation() {
        let name = safe_download_filename("../../etc/passwd", "audio/mp4");
        assert!(name.ends_with(".m4a"));
        assert!(is_safe_filename(&name));
        assert!(!is_safe_filename("../secret.m4a"));
        assert!(!is_safe_filename("sub/file.m4a"));
        assert!(!is_safe_filename("sub\\file.m4a"));
        assert_eq!(ext_from_mime("audio/webm"), "webm");
        assert_eq!(ext_from_mime("audio/ogg"), "ogg");
        assert_eq!(ext_from_mime("audio/mpeg"), "mp3");
    }

    #[test]
    fn test_download_manager_round_trip_and_size_guard() {
        let tmp = std::env::temp_dir().join(format!(
            "pulseplay_dl_test_{}_{}",
            std::process::id(),
            super::now_ms()
        ));
        let store = Arc::new(JsonStore::new(tmp.clone()));
        let mgr = DownloadManager::new(&tmp, Arc::clone(&store));

        let track = Track {
            id: "dz_101".to_string(),
            title: "Tamally Maak".to_string(),
            artist: "Amr Diab".to_string(),
            ..Default::default()
        };

        assert!(mgr
            .record_existing_file(track.clone(), "../evil.m4a".to_string(), "audio/mp4".to_string(), 1024)
            .is_err());
        assert!(mgr
            .record_existing_file(
                track.clone(),
                "ok.m4a".to_string(),
                "audio/mp4".to_string(),
                MAX_OFFLINE_TRACK_BYTES + 1
            )
            .is_err());

        let fname = safe_download_filename("dz_101", "audio/mp4");
        let file_path = tmp.join("downloads").join(&fname);
        fs::write(&file_path, b"fake-audio-bytes").unwrap();

        let rec = mgr
            .record_existing_file(track, fname.clone(), "audio/mp4".to_string(), 16)
            .expect("record offline");
        assert_eq!(rec.id, "dz_101");
        assert!(mgr.is_downloaded("dz_101"));
        let entry = mgr.get_stream_entry("dz_101").expect("stream entry");
        assert_eq!(entry.kind, "local");
        assert!(entry.file_path.ends_with(&fname));

        assert_eq!(mgr.remove_track("dz_101").unwrap(), true);
        assert!(!mgr.is_downloaded("dz_101"));
        assert!(!file_path.exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
