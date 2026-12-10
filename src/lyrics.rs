use crate::audio::normalize_key;
use crate::store::JsonStore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const LRCLIB_GET_URL: &str = "https://lrclib.net/api/get";
const LRCLIB_SEARCH_URL: &str = "https://lrclib.net/api/search";
const LRCLIB_UA: &str = "PulsePlay/1.0 (https://github.com/itx3010/PulsePlay)";
const LRCLIB_TIMEOUT_SECS: u64 = 8;
const MAX_LYRICS_CACHE_ENTRIES: usize = 500;
const LYRICS_CACHE_FILE: &str = "lyrics-cache.json";
const MAX_FIELD_LEN: usize = 240;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub found: bool,
    pub synced: bool,
    pub instrumental: bool,
    pub lines: Vec<LyricLine>,
    pub plain_lyrics: String,
    pub source: String,
    pub fetched_at: u64,
}

impl LyricsResult {
    pub fn not_found() -> Self {
        Self {
            found: false,
            synced: false,
            instrumental: false,
            lines: Vec::new(),
            plain_lyrics: String::new(),
            source: "lrclib".to_string(),
            fetched_at: now_ms(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibRecord {
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    instrumental: bool,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    synced_lyrics: Option<String>,
}

pub fn make_lyrics_cache_key(artist: &str, title: &str) -> String {
    let primary_artist = artist.split(',').next().unwrap_or(artist);
    format!("{}::{}", normalize_key(primary_artist), normalize_key(title))
}

pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw_line in raw.lines() {
        let mut rest = raw_line.trim();
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            let Some(close_idx) = rest.find(']') else {
                break;
            };
            let tag = &rest[1..close_idx];
            if let Some(ms) = parse_lrc_timestamp(tag) {
                timestamps.push(ms);
                rest = &rest[close_idx + 1..];
            } else {
                break;
            }
        }
        if timestamps.is_empty() {
            continue;
        }
        let text = rest.trim().to_string();
        for time_ms in timestamps {
            lines.push(LyricLine {
                time_ms,
                text: text.clone(),
            });
        }
    }
    lines.sort_by_key(|line| line.time_ms);
    lines
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (mins_str, sec_part) = tag.split_once(':')?;
    if mins_str.is_empty() || !mins_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mins: u64 = mins_str.parse().ok()?;
    let (secs_str, frac_str) = match sec_part.split_once('.') {
        Some((s, f)) => (s, Some(f)),
        None => (sec_part, None),
    };
    if secs_str.is_empty() || !secs_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let secs: u64 = secs_str.parse().ok()?;
    let frac_ms: u64 = match frac_str {
        None => 0,
        Some(f) if !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()) => match f.len() {
            1 => f.parse::<u64>().ok()? * 100,
            2 => f.parse::<u64>().ok()? * 10,
            _ => f[..3].parse::<u64>().ok()?,
        },
        _ => return None,
    };
    Some(mins.saturating_mul(60_000).saturating_add(secs.saturating_mul(1000)).saturating_add(frac_ms))
}

fn score_record(record: &LrcLibRecord, target_artist: &str, target_title: &str, target_dur_sec: Option<f64>) -> i64 {
    let mut score: i64 = 0;
    let rec_title = normalize_key(&record.track_name);
    let rec_artist = normalize_key(&record.artist_name);
    let want_title = normalize_key(target_title);
    let want_artist = normalize_key(target_artist.split(',').next().unwrap_or(target_artist));

    if !want_title.is_empty() && rec_title == want_title {
        score += 120;
    } else if !want_title.is_empty() && (rec_title.contains(&want_title) || want_title.contains(&rec_title)) {
        score += 60;
    }

    if !want_artist.is_empty() && rec_artist == want_artist {
        score += 100;
    } else if !want_artist.is_empty() && (rec_artist.contains(&want_artist) || want_artist.contains(&rec_artist)) {
        score += 50;
    }

    if let (Some(rd), Some(td)) = (record.duration, target_dur_sec) {
        let diff = (rd - td).abs();
        if diff <= 3.0 {
            score += 40;
        } else if diff <= 10.0 {
            score += 15;
        } else if diff > 30.0 {
            score -= 40;
        }
    }

    if record.synced_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        score += 50;
    } else if record.plain_lyrics.as_deref().is_some_and(|s| !s.trim().is_empty()) {
        score += 20;
    }

    score
}

fn record_to_result(record: LrcLibRecord) -> LyricsResult {
    let synced_raw = record.synced_lyrics.unwrap_or_default();
    let plain_raw = record.plain_lyrics.unwrap_or_default();
    let lines = parse_lrc(&synced_raw);
    let synced = !lines.is_empty();
    let plain_lyrics = plain_raw.trim().to_string();
    let found = synced || !plain_lyrics.is_empty() || record.instrumental;
    LyricsResult {
        found,
        synced,
        instrumental: record.instrumental && !synced && plain_lyrics.is_empty(),
        lines,
        plain_lyrics,
        source: "lrclib".to_string(),
        fetched_at: now_ms(),
    }
}

fn clamp_field(raw: &str) -> String {
    raw.trim().chars().take(MAX_FIELD_LEN).collect()
}

pub struct LyricsClient {
    http: Client,
    store: Option<Arc<JsonStore>>,
    cache: RwLock<HashMap<String, LyricsResult>>,
}

impl LyricsClient {
    pub fn new(http: Client, store: Option<Arc<JsonStore>>) -> Self {
        let initial: HashMap<String, LyricsResult> = store
            .as_ref()
            .map(|s| s.read(LYRICS_CACHE_FILE))
            .unwrap_or_default();
        Self {
            http,
            store,
            cache: RwLock::new(initial),
        }
    }

    pub async fn fetch(
        &self,
        title: &str,
        artist: &str,
        album: Option<&str>,
        duration_ms: Option<u64>,
    ) -> Result<LyricsResult, String> {
        let clean_title = clamp_field(title);
        let clean_artist = clamp_field(artist);
        if clean_title.is_empty() || clean_artist.is_empty() {
            return Err("Track title and artist are required.".to_string());
        }
        let clean_album = album.map(clamp_field).unwrap_or_default();
        let key = make_lyrics_cache_key(&clean_artist, &clean_title);

        if let Ok(guard) = self.cache.read() {
            if let Some(hit) = guard.get(&key) {
                return Ok(hit.clone());
            }
        }

        let dur_sec = duration_ms.filter(|&ms| ms >= 1000).map(|ms| ms as f64 / 1000.0);
        let result = match self
            .fetch_exact(&clean_title, &clean_artist, &clean_album, dur_sec)
            .await
        {
            Some(found) => found,
            None => self
                .fetch_search(&clean_title, &clean_artist, dur_sec)
                .await
                .unwrap_or_else(LyricsResult::not_found),
        };

        self.insert_cache(key, result.clone());
        Ok(result)
    }

    async fn fetch_exact(
        &self,
        title: &str,
        artist: &str,
        album: &str,
        dur_sec: Option<f64>,
    ) -> Option<LyricsResult> {
        let mut params: Vec<(&str, String)> = vec![
            ("track_name", title.to_string()),
            ("artist_name", artist.to_string()),
        ];
        if !album.is_empty() {
            params.push(("album_name", album.to_string()));
        }
        if let Some(d) = dur_sec {
            params.push(("duration", format!("{}", d.round() as u64)));
        }

        let resp = self
            .http
            .get(LRCLIB_GET_URL)
            .header(reqwest::header::USER_AGENT, LRCLIB_UA)
            .timeout(Duration::from_secs(LRCLIB_TIMEOUT_SECS))
            .query(&params)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let record: LrcLibRecord = resp.json().await.ok()?;
        let res = record_to_result(record);
        if res.found {
            Some(res)
        } else {
            None
        }
    }

    async fn fetch_search(
        &self,
        title: &str,
        artist: &str,
        dur_sec: Option<f64>,
    ) -> Option<LyricsResult> {
        let primary_artist = artist.split(',').next().unwrap_or(artist).trim();
        let resp = self
            .http
            .get(LRCLIB_SEARCH_URL)
            .header(reqwest::header::USER_AGENT, LRCLIB_UA)
            .timeout(Duration::from_secs(LRCLIB_TIMEOUT_SECS))
            .query(&[("track_name", title), ("artist_name", primary_artist)])
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let records: Vec<LrcLibRecord> = resp.json().await.ok()?;
        let best = records
            .into_iter()
            .max_by_key(|rec| score_record(rec, artist, title, dur_sec))?;
        let res = record_to_result(best);
        if res.found {
            Some(res)
        } else {
            None
        }
    }

    fn insert_cache(&self, key: String, result: LyricsResult) {
        if !result.found {
            return;
        }
        let snapshot = if let Ok(mut guard) = self.cache.write() {
            if guard.len() >= MAX_LYRICS_CACHE_ENTRIES && !guard.contains_key(&key) {
                if let Some(oldest_key) = guard
                    .iter()
                    .min_by_key(|(_, v)| v.fetched_at)
                    .map(|(k, _)| k.clone())
                {
                    guard.remove(&oldest_key);
                }
            }
            guard.insert(key, result);
            Some(guard.clone())
        } else {
            None
        };
        if let (Some(store), Some(data)) = (&self.store, snapshot) {
            let _ = store.write(LYRICS_CACHE_FILE, &data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{make_lyrics_cache_key, parse_lrc, score_record, LrcLibRecord, LyricLine};

    #[test]
    fn test_parse_lrc_single_multi_and_precision() {
        let sample = "[ar:Amr Diab]\n[00:12.5]First line\n[01:02.345]Second line\n[00:05.10][00:25.20]Chorus\n[bad]Ignored";
        let lines = parse_lrc(sample);
        assert_eq!(
            lines,
            vec![
                LyricLine {
                    time_ms: 5100,
                    text: "Chorus".to_string()
                },
                LyricLine {
                    time_ms: 12500,
                    text: "First line".to_string()
                },
                LyricLine {
                    time_ms: 25200,
                    text: "Chorus".to_string()
                },
                LyricLine {
                    time_ms: 62345,
                    text: "Second line".to_string()
                },
            ]
        );
    }

    #[test]
    fn test_lyrics_cache_key_strips_collaborators_and_parens() {
        let k1 = make_lyrics_cache_key("Amr Diab, Someone", "Tamally Maak (Remastered)");
        let k2 = make_lyrics_cache_key("Amr Diab", "Tamally Maak");
        assert_eq!(k1, k2);
    }

    #[test]
    fn test_score_record_prefers_exact_synced_duration_match() {
        let synced_exact = LrcLibRecord {
            track_name: "Tamally Maak".to_string(),
            artist_name: "Amr Diab".to_string(),
            duration: Some(272.0),
            instrumental: false,
            plain_lyrics: Some("plain".to_string()),
            synced_lyrics: Some("[00:10.00]Tamally Maak".to_string()),
        };
        let plain_wrong_dur = LrcLibRecord {
            track_name: "Tamally Maak Live".to_string(),
            artist_name: "Amr Diab".to_string(),
            duration: Some(340.0),
            instrumental: false,
            plain_lyrics: Some("plain".to_string()),
            synced_lyrics: None,
        };
        assert!(
            score_record(&synced_exact, "Amr Diab", "Tamally Maak", Some(272.0))
                > score_record(&plain_wrong_dur, "Amr Diab", "Tamally Maak", Some(272.0))
        );
    }
}
