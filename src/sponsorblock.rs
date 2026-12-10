use crate::audio::is_valid_youtube_id;
use crate::store::JsonStore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const SPONSORBLOCK_CATEGORIES: &[&str] = &[
    "music_offtopic",
    "intro",
    "outro",
    "sponsor",
    "selfpromo",
    "interaction",
];

const SPONSORBLOCK_API_BASE: &str = "https://sponsor.ajay.app/api/skipSegments";
const CACHE_FILE: &str = "sponsorblock-cache.json";
const MAX_CACHE_ENTRIES: usize = 400;
const HIT_TTL_SECS: u64 = 24 * 60 * 60;
const EMPTY_TTL_SECS: u64 = 6 * 60 * 60;
const MIN_SEGMENT_DURATION_SEC: f64 = 0.6;

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn category_label(category: &str) -> &'static str {
    match category {
        "music_offtopic" => "Non-Music",
        "intro" => "Intro",
        "outro" => "Outro",
        "sponsor" => "Sponsor",
        "selfpromo" => "Self-Promo",
        "interaction" => "Interaction",
        _ => "Segment",
    }
}

pub fn sha256_prefix4(video_id: &str) -> String {
    let digest = Sha256::digest(video_id.as_bytes());
    format!("{:02x}{:02x}", digest[0], digest[1])
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkipSegment {
    pub uuid: String,
    pub category: String,
    pub label: String,
    pub start_sec: f64,
    pub end_sec: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct CachedEntry {
    segments: Vec<SkipSegment>,
    expires_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct SponsorCacheFile {
    entries: HashMap<String, CachedEntry>,
}

pub fn parse_and_normalize_segments(payload: &Value, video_id: &str) -> Vec<SkipSegment> {
    let mut raw_list: Vec<SkipSegment> = Vec::new();
    let arr = match payload.as_array() {
        Some(a) => a,
        None => return raw_list,
    };

    for item in arr {
        if let Some(vid) = item.get("videoID").and_then(Value::as_str) {
            if vid != video_id {
                continue;
            }
            if let Some(segs) = item.get("segments").and_then(Value::as_array) {
                for seg in segs {
                    if let Some(parsed) = parse_single_segment(seg) {
                        raw_list.push(parsed);
                    }
                }
            }
        } else if let Some(parsed) = parse_single_segment(item) {
            raw_list.push(parsed);
        }
    }

    raw_list.sort_by(|a, b| {
        a.start_sec
            .partial_cmp(&b.start_sec)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut merged: Vec<SkipSegment> = Vec::with_capacity(raw_list.len());
    for seg in raw_list {
        if let Some(last) = merged.last_mut() {
            if seg.start_sec <= last.end_sec + 0.25 {
                if seg.end_sec > last.end_sec {
                    last.end_sec = seg.end_sec;
                }
                continue;
            }
        }
        merged.push(seg);
    }
    merged
}

fn parse_single_segment(seg: &Value) -> Option<SkipSegment> {
    if let Some(action) = seg.get("actionType").and_then(Value::as_str) {
        if action != "skip" {
            return None;
        }
    }
    let category = seg.get("category").and_then(Value::as_str)?.trim();
    if !SPONSORBLOCK_CATEGORIES.iter().any(|c| *c == category) {
        return None;
    }
    let bounds = seg.get("segment").and_then(Value::as_array)?;
    if bounds.len() < 2 {
        return None;
    }
    let start = bounds[0].as_f64()?;
    let end = bounds[1].as_f64()?;
    if !start.is_finite() || !end.is_finite() || start < 0.0 || end - start < MIN_SEGMENT_DURATION_SEC {
        return None;
    }
    let uuid = seg
        .get("UUID")
        .or_else(|| seg.get("uuid"))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| format!("{category}-{:.2}-{:.2}", start, end));

    Some(SkipSegment {
        uuid,
        category: category.to_string(),
        label: category_label(category).to_string(),
        start_sec: (start * 100.0).round() / 100.0,
        end_sec: (end * 100.0).round() / 100.0,
    })
}

pub fn find_active_segment<'a>(
    segments: &'a [SkipSegment],
    position_sec: f64,
    ignored_uuids: &HashSet<String>,
) -> Option<&'a SkipSegment> {
    if !position_sec.is_finite() || position_sec < 0.0 {
        return None;
    }
    segments.iter().find(|seg| {
        !ignored_uuids.contains(&seg.uuid)
            && position_sec >= seg.start_sec
            && position_sec < seg.end_sec - 0.35
    })
}

pub struct SponsorBlockClient {
    http: Client,
    store: Option<Arc<JsonStore>>,
    cache: RwLock<HashMap<String, CachedEntry>>,
}

impl SponsorBlockClient {
    pub fn new(store: Option<Arc<JsonStore>>) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(5))
            .user_agent(format!("PulsePlay/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| Client::new());

        let initial = store
            .as_ref()
            .map(|s| {
                let mut file: SponsorCacheFile = s.read(CACHE_FILE);
                let now = now_secs();
                file.entries.retain(|_, v| v.expires_at > now);
                file.entries
            })
            .unwrap_or_default();

        Self {
            http,
            store,
            cache: RwLock::new(initial),
        }
    }

    fn get_cached(&self, video_id: &str) -> Option<Vec<SkipSegment>> {
        let now = now_secs();
        let guard = self.cache.read().ok()?;
        let entry = guard.get(video_id)?;
        if entry.expires_at > now {
            Some(entry.segments.clone())
        } else {
            None
        }
    }

    fn put_cached(&self, video_id: &str, segments: Vec<SkipSegment>, ttl_secs: u64) {
        let now = now_secs();
        let snapshot = {
            let Ok(mut guard) = self.cache.write() else {
                return;
            };
            if guard.len() >= MAX_CACHE_ENTRIES {
                guard.retain(|_, v| v.expires_at > now);
            }
            if guard.len() >= MAX_CACHE_ENTRIES {
                if let Some(first_key) = guard.keys().next().cloned() {
                    guard.remove(&first_key);
                }
            }
            guard.insert(
                video_id.to_string(),
                CachedEntry {
                    segments,
                    expires_at: now.saturating_add(ttl_secs),
                },
            );
            guard.clone()
        };
        if let Some(ref store) = self.store {
            let _ = store.write(CACHE_FILE, &SponsorCacheFile { entries: snapshot });
        }
    }

    pub async fn get_segments(&self, video_id: &str) -> Result<Vec<SkipSegment>, String> {
        let clean = video_id.trim();
        if !is_valid_youtube_id(clean) {
            return Err("Invalid YouTube video ID.".to_string());
        }
        if let Some(hit) = self.get_cached(clean) {
            return Ok(hit);
        }

        let prefix = sha256_prefix4(clean);
        let cats_json = serde_json::to_string(SPONSORBLOCK_CATEGORIES).unwrap_or_default();
        let url = format!("{SPONSORBLOCK_API_BASE}/{prefix}");

        let resp = match self
            .http
            .get(&url)
            .query(&[("categories", cats_json.as_str())])
            .send()
            .await
        {
            Ok(r) => r,
            Err(_) => return Ok(Vec::new()),
        };

        if resp.status().as_u16() == 404 {
            self.put_cached(clean, Vec::new(), EMPTY_TTL_SECS);
            return Ok(Vec::new());
        }
        if !resp.status().is_success() {
            return Ok(Vec::new());
        }

        let payload: Value = match resp.json().await {
            Ok(v) => v,
            Err(_) => return Ok(Vec::new()),
        };

        let segments = parse_and_normalize_segments(&payload, clean);
        let ttl = if segments.is_empty() {
            EMPTY_TTL_SECS
        } else {
            HIT_TTL_SECS
        };
        self.put_cached(clean, segments.clone(), ttl);
        Ok(segments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_sha256_prefix4_is_four_hex_chars() {
        let prefix = sha256_prefix4("dQw4w9WgXcQ");
        assert_eq!(prefix.len(), 4);
        assert!(prefix.bytes().all(|b| b.is_ascii_hexdigit()));
    }

    #[test]
    fn test_parse_and_normalize_segments_filters_sorts_and_merges() {
        let payload = json!([
            {
                "videoID": "otherVideo1",
                "segments": [
                    { "UUID": "u-other", "category": "sponsor", "actionType": "skip", "segment": [10.0, 20.0] }
                ]
            },
            {
                "videoID": "dQw4w9WgXcQ",
                "segments": [
                    { "UUID": "u-outro", "category": "outro", "actionType": "skip", "segment": [195.0, 212.0] },
                    { "UUID": "u-intro", "category": "music_offtopic", "actionType": "skip", "segment": [0.0, 14.5] },
                    { "UUID": "u-overlap", "category": "intro", "actionType": "skip", "segment": [14.4, 18.0] },
                    { "UUID": "u-mute", "category": "sponsor", "actionType": "mute", "segment": [30.0, 40.0] },
                    { "UUID": "u-tiny", "category": "sponsor", "actionType": "skip", "segment": [50.0, 50.2] },
                    { "UUID": "u-unknown", "category": "filler", "actionType": "skip", "segment": [60.0, 70.0] }
                ]
            }
        ]);

        let segs = parse_and_normalize_segments(&payload, "dQw4w9WgXcQ");
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].uuid, "u-intro");
        assert_eq!(segs[0].category, "music_offtopic");
        assert_eq!(segs[0].start_sec, 0.0);
        assert_eq!(segs[0].end_sec, 18.0);
        assert_eq!(segs[1].uuid, "u-outro");
        assert_eq!(segs[1].start_sec, 195.0);
        assert_eq!(segs[1].end_sec, 212.0);
    }

    #[test]
    fn test_find_active_segment_respects_ignored_and_tail_margin() {
        let segs = vec![SkipSegment {
            uuid: "seg-1".to_string(),
            category: "music_offtopic".to_string(),
            label: "Non-Music".to_string(),
            start_sec: 10.0,
            end_sec: 25.0,
        }];
        let mut ignored = HashSet::new();
        assert!(find_active_segment(&segs, 9.5, &ignored).is_none());
        assert_eq!(
            find_active_segment(&segs, 10.2, &ignored).map(|s| s.uuid.as_str()),
            Some("seg-1")
        );
        assert!(find_active_segment(&segs, 24.8, &ignored).is_none());

        ignored.insert("seg-1".to_string());
        assert!(find_active_segment(&segs, 12.0, &ignored).is_none());
    }
}
