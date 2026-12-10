use crate::models::Track;
use crate::store::JsonStore;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

pub const STATS_FILE_NAME: &str = "listening-stats.json";
pub const STATS_SCHEMA_VERSION: u32 = 1;
pub const MAX_STATS_EVENTS: usize = 10_000;
pub const MAX_EVENT_LISTENED_SEC: u32 = 14_400;
pub const MAX_TEXT_FIELD_LEN: usize = 240;
pub const MAX_SESSION_ID_LEN: usize = 96;
pub const MIN_TZ_OFFSET_MIN: i32 = -840;
pub const MAX_TZ_OFFSET_MIN: i32 = 840;
const DAY_MS: i64 = 86_400_000;
const HOUR_MS: i64 = 3_600_000;
const TOP_LIST_LIMIT: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsRange {
    Week,
    Month,
    All,
}

impl StatsRange {
    pub fn parse(raw: Option<&str>) -> Result<Self, String> {
        match raw.unwrap_or("week").trim().to_ascii_lowercase().as_str() {
            "" | "week" | "7d" => Ok(Self::Week),
            "month" | "30d" => Ok(Self::Month),
            "all" | "all-time" | "alltime" => Ok(Self::All),
            other => Err(format!("Unsupported stats range: {other}")),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Week => "week",
            Self::Month => "month",
            Self::All => "all",
        }
    }

    pub fn window_days(&self) -> Option<i64> {
        match self {
            Self::Week => Some(7),
            Self::Month => Some(30),
            Self::All => None,
        }
    }

    pub fn activity_bucket_days(&self) -> i64 {
        match self {
            Self::Week => 7,
            Self::Month => 14,
            Self::All => 14,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ListeningEvent {
    #[serde(default)]
    pub session_id: String,
    #[serde(default)]
    pub track_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub artist_id: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub played_at_ms: u64,
    #[serde(default)]
    pub listened_sec: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningStatsStore {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub events: Vec<ListeningEvent>,
}

fn default_schema_version() -> u32 {
    STATS_SCHEMA_VERSION
}

impl Default for ListeningStatsStore {
    fn default() -> Self {
        Self {
            schema_version: STATS_SCHEMA_VERSION,
            events: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DailyActivityBucket {
    pub day_key: String,
    pub label: String,
    pub seconds: u64,
    pub plays: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TopArtistStat {
    pub artist: String,
    pub artist_id: String,
    pub image: String,
    pub plays: usize,
    pub seconds: u64,
    pub share_pct: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TopTrackStat {
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub album: String,
    pub image: String,
    pub plays: usize,
    pub seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ListeningStatsSummary {
    pub timeframe: String,
    pub total_events: usize,
    pub total_plays: usize,
    pub total_seconds: u64,
    pub unique_tracks: usize,
    pub unique_artists: usize,
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    pub peak_hour: Option<u8>,
    pub daily_activity: Vec<DailyActivityBucket>,
    pub top_artists: Vec<TopArtistStat>,
    pub top_tracks: Vec<TopTrackStat>,
}

pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn clamp_tz_offset_min(raw: i32) -> i32 {
    raw.clamp(MIN_TZ_OFFSET_MIN, MAX_TZ_OFFSET_MIN)
}

fn trim_capped(raw: &str, max_len: usize) -> String {
    raw.trim().chars().take(max_len).collect()
}

pub fn build_listening_event(
    track: &Track,
    listened_sec: u32,
    session_id: Option<&str>,
    played_at_ms: Option<u64>,
) -> Result<ListeningEvent, String> {
    let title = trim_capped(&track.title, MAX_TEXT_FIELD_LEN);
    let artist = trim_capped(&track.artist, MAX_TEXT_FIELD_LEN);
    if title.is_empty() || artist.is_empty() {
        return Err("Track title and artist are required.".to_string());
    }
    if listened_sec == 0 {
        return Err("listenedSec must be at least 1.".to_string());
    }
    let clean_sec = listened_sec.min(MAX_EVENT_LISTENED_SEC);
    let track_id = {
        let trimmed = trim_capped(&track.id, MAX_TEXT_FIELD_LEN);
        if trimmed.is_empty() {
            format!(
                "{}::{}",
                title.to_ascii_lowercase(),
                artist.to_ascii_lowercase()
            )
        } else {
            trimmed
        }
    };
    let clean_session = session_id
        .map(|s| trim_capped(s, MAX_SESSION_ID_LEN))
        .unwrap_or_default();
    let ts = played_at_ms.filter(|&v| v > 0).unwrap_or_else(now_epoch_ms);

    Ok(ListeningEvent {
        session_id: clean_session,
        track_id,
        title,
        artist,
        artist_id: trim_capped(&track.artist_id, MAX_TEXT_FIELD_LEN),
        album: trim_capped(&track.album, MAX_TEXT_FIELD_LEN),
        image: trim_capped(&track.image, 512),
        played_at_ms: ts,
        listened_sec: clean_sec,
    })
}

pub fn upsert_listening_event(store_data: &mut ListeningStatsStore, event: ListeningEvent) {
    store_data.schema_version = STATS_SCHEMA_VERSION;
    if !event.session_id.is_empty() {
        if let Some(existing) = store_data
            .events
            .iter_mut()
            .rev()
            .take(64)
            .find(|e| e.session_id == event.session_id && e.track_id == event.track_id)
        {
            existing.listened_sec = existing.listened_sec.max(event.listened_sec);
            if existing.image.is_empty() && !event.image.is_empty() {
                existing.image = event.image;
            }
            if existing.artist_id.is_empty() && !event.artist_id.is_empty() {
                existing.artist_id = event.artist_id;
            }
            if existing.album.is_empty() && !event.album.is_empty() {
                existing.album = event.album;
            }
            return;
        }
    }

    store_data.events.push(event);
    if store_data.events.len() > MAX_STATS_EVENTS {
        let excess = store_data.events.len() - MAX_STATS_EVENTS;
        store_data.events.drain(0..excess);
    }
}

pub fn record_event_in_store(
    json_store: &JsonStore,
    event: ListeningEvent,
) -> Result<usize, String> {
    let mut data: ListeningStatsStore = json_store.read_strict(STATS_FILE_NAME)?;
    upsert_listening_event(&mut data, event);
    let total = data.events.len();
    json_store.write(STATS_FILE_NAME, &data)?;
    Ok(total)
}

pub fn clear_stats_in_store(json_store: &JsonStore) -> Result<(), String> {
    json_store.write(STATS_FILE_NAME, &ListeningStatsStore::default())
}

fn local_day_and_hour(ts_ms: u64, tz_offset_min: i32) -> (i64, u8) {
    let local_ms = ts_ms as i64 - (clamp_tz_offset_min(tz_offset_min) as i64) * 60_000;
    let day = local_ms.div_euclid(DAY_MS);
    let hour = (local_ms.rem_euclid(DAY_MS) / HOUR_MS) as u8;
    (day, hour)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

fn format_day_key(day_num: i64) -> String {
    let (y, m, d) = civil_from_days(day_num);
    format!("{y:04}-{m:02}-{d:02}")
}

fn format_day_label(day_num: i64, bucket_days: i64) -> String {
    if bucket_days <= 7 {
        const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let idx = (day_num + 4).rem_euclid(7) as usize;
        WEEKDAYS[idx].to_string()
    } else {
        const MONTHS: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let (_, m, d) = civil_from_days(day_num);
        let mon = MONTHS.get((m.saturating_sub(1)) as usize).copied().unwrap_or("");
        format!("{mon} {d}")
    }
}

fn compute_streaks(all_days: &BTreeSet<i64>, today_day: i64) -> (u32, u32) {
    if all_days.is_empty() {
        return (0, 0);
    }

    let mut longest: u32 = 0;
    let mut run: u32 = 0;
    let mut prev: Option<i64> = None;
    for &d in all_days {
        if prev == Some(d - 1) {
            run = run.saturating_add(1);
        } else {
            run = 1;
        }
        if run > longest {
            longest = run;
        }
        prev = Some(d);
    }

    let mut current: u32 = 0;
    let anchor = if all_days.contains(&today_day) {
        Some(today_day)
    } else if all_days.contains(&(today_day - 1)) {
        Some(today_day - 1)
    } else {
        None
    };

    if let Some(mut cursor) = anchor {
        while all_days.contains(&cursor) {
            current = current.saturating_add(1);
            cursor -= 1;
        }
    }

    (current, longest)
}

pub fn compute_stats_summary(
    events: &[ListeningEvent],
    range: StatsRange,
    now_ms: u64,
    tz_offset_min: i32,
) -> ListeningStatsSummary {
    let tz = clamp_tz_offset_min(tz_offset_min);
    let (today_day, _) = local_day_and_hour(now_ms, tz);
    let min_day = range.window_days().map(|days| today_day - (days - 1));

    let mut all_days = BTreeSet::new();
    for ev in events {
        if ev.played_at_ms > 0 && ev.listened_sec > 0 {
            let (day, _) = local_day_and_hour(ev.played_at_ms, tz);
            if day <= today_day + 1 {
                all_days.insert(day);
            }
        }
    }
    let (current_streak_days, longest_streak_days) = compute_streaks(&all_days, today_day);

    let mut total_plays: usize = 0;
    let mut total_seconds: u64 = 0;
    let mut hour_seconds = [0u64; 24];
    let mut day_buckets_map: HashMap<i64, (u64, usize)> = HashMap::new();

    struct ArtistAcc {
        artist: String,
        artist_id: String,
        image: String,
        plays: usize,
        seconds: u64,
    }
    struct TrackAcc {
        track_id: String,
        title: String,
        artist: String,
        artist_id: String,
        album: String,
        image: String,
        plays: usize,
        seconds: u64,
    }

    let mut artists_map: HashMap<String, ArtistAcc> = HashMap::new();
    let mut tracks_map: HashMap<String, TrackAcc> = HashMap::new();

    for ev in events {
        if ev.listened_sec == 0 || ev.title.trim().is_empty() || ev.artist.trim().is_empty() {
            continue;
        }
        let (day, hour) = local_day_and_hour(ev.played_at_ms, tz);
        if let Some(floor_day) = min_day {
            if day < floor_day {
                continue;
            }
        }

        let sec = ev.listened_sec as u64;
        total_plays += 1;
        total_seconds += sec;
        hour_seconds[(hour as usize).min(23)] += sec;
        let entry = day_buckets_map.entry(day).or_insert((0, 0));
        entry.0 += sec;
        entry.1 += 1;

        let artist_key = ev.artist.trim().to_ascii_lowercase();
        let artist_entry = artists_map.entry(artist_key).or_insert_with(|| ArtistAcc {
            artist: ev.artist.clone(),
            artist_id: ev.artist_id.clone(),
            image: ev.image.clone(),
            plays: 0,
            seconds: 0,
        });
        artist_entry.plays += 1;
        artist_entry.seconds += sec;
        if artist_entry.artist_id.is_empty() && !ev.artist_id.is_empty() {
            artist_entry.artist_id = ev.artist_id.clone();
        }
        if artist_entry.image.is_empty() && !ev.image.is_empty() {
            artist_entry.image = ev.image.clone();
        }

        let track_key = if !ev.track_id.trim().is_empty() {
            ev.track_id.trim().to_ascii_lowercase()
        } else {
            format!(
                "{}::{}",
                ev.title.trim().to_ascii_lowercase(),
                ev.artist.trim().to_ascii_lowercase()
            )
        };
        let track_entry = tracks_map.entry(track_key).or_insert_with(|| TrackAcc {
            track_id: ev.track_id.clone(),
            title: ev.title.clone(),
            artist: ev.artist.clone(),
            artist_id: ev.artist_id.clone(),
            album: ev.album.clone(),
            image: ev.image.clone(),
            plays: 0,
            seconds: 0,
        });
        track_entry.plays += 1;
        track_entry.seconds += sec;
        if track_entry.image.is_empty() && !ev.image.is_empty() {
            track_entry.image = ev.image.clone();
        }
        if track_entry.artist_id.is_empty() && !ev.artist_id.is_empty() {
            track_entry.artist_id = ev.artist_id.clone();
        }
        if track_entry.album.is_empty() && !ev.album.is_empty() {
            track_entry.album = ev.album.clone();
        }
    }

    let peak_hour = hour_seconds
        .iter()
        .enumerate()
        .filter(|(_, &sec)| sec > 0)
        .max_by(|(ha, sa), (hb, sb)| sa.cmp(sb).then_with(|| hb.cmp(ha)))
        .map(|(h, _)| h as u8);

    let bucket_days = range.activity_bucket_days();
    let start_day = today_day - (bucket_days - 1);
    let mut daily_activity = Vec::with_capacity(bucket_days as usize);
    for day in start_day..=today_day {
        let (seconds, plays) = day_buckets_map.get(&day).copied().unwrap_or((0, 0));
        daily_activity.push(DailyActivityBucket {
            day_key: format_day_key(day),
            label: format_day_label(day, bucket_days),
            seconds,
            plays,
        });
    }

    let unique_artists = artists_map.len();
    let unique_tracks = tracks_map.len();

    let mut artists_vec: Vec<ArtistAcc> = artists_map.into_values().collect();
    artists_vec.sort_by(|a, b| {
        b.seconds
            .cmp(&a.seconds)
            .then_with(|| b.plays.cmp(&a.plays))
            .then_with(|| a.artist.to_ascii_lowercase().cmp(&b.artist.to_ascii_lowercase()))
    });
    let top_artists = artists_vec
        .into_iter()
        .take(TOP_LIST_LIMIT)
        .map(|a| {
            let share_pct = if total_seconds > 0 {
                ((a.seconds * 100 + total_seconds / 2) / total_seconds).min(100) as u8
            } else {
                0
            };
            TopArtistStat {
                artist: a.artist,
                artist_id: a.artist_id,
                image: a.image,
                plays: a.plays,
                seconds: a.seconds,
                share_pct,
            }
        })
        .collect();

    let mut tracks_vec: Vec<TrackAcc> = tracks_map.into_values().collect();
    tracks_vec.sort_by(|a, b| {
        b.plays
            .cmp(&a.plays)
            .then_with(|| b.seconds.cmp(&a.seconds))
            .then_with(|| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()))
    });
    let top_tracks = tracks_vec
        .into_iter()
        .take(TOP_LIST_LIMIT)
        .map(|t| TopTrackStat {
            track_id: t.track_id,
            title: t.title,
            artist: t.artist,
            artist_id: t.artist_id,
            album: t.album,
            image: t.image,
            plays: t.plays,
            seconds: t.seconds,
        })
        .collect();

    ListeningStatsSummary {
        timeframe: range.as_str().to_string(),
        total_events: events.len(),
        total_plays,
        total_seconds,
        unique_tracks,
        unique_artists,
        current_streak_days,
        longest_streak_days,
        peak_hour,
        daily_activity,
        top_artists,
        top_tracks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn sample_track(id: &str, title: &str, artist: &str) -> Track {
        Track {
            id: id.to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            artist_id: format!("ar_{artist}"),
            album: "Test Album".to_string(),
            image: "https://cdn-images.dzcdn.net/cover.jpg".to_string(),
            ..Track::default()
        }
    }

    fn temp_store(tag: &str) -> (PathBuf, JsonStore) {
        let dir = std::env::temp_dir().join(format!(
            "pulseplay_stats_test_{tag}_{}_{}",
            std::process::id(),
            now_epoch_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        let store = JsonStore::new(dir.clone());
        (dir, store)
    }

    #[test]
    fn build_event_validates_and_clamps_bounds() {
        let bad_track = Track::default();
        assert!(build_listening_event(&bad_track, 30, None, None).is_err());

        let good_track = sample_track("dz_1", "Tamally Maak", "Amr Diab");
        assert!(build_listening_event(&good_track, 0, None, None).is_err());

        let clamped = build_listening_event(&good_track, 999_999, Some("sess_1"), Some(1_700_000_000_000))
            .expect("valid event");
        assert_eq!(clamped.listened_sec, MAX_EVENT_LISTENED_SEC);
        assert_eq!(clamped.session_id, "sess_1");
    }

    #[test]
    fn upsert_deduplicates_session_without_double_counting_plays() {
        let mut data = ListeningStatsStore::default();
        let track = sample_track("dz_10", "Nour El Ain", "Amr Diab");
        let e1 = build_listening_event(&track, 15, Some("sess_a"), Some(1_700_000_000_000)).unwrap();
        let e2 = build_listening_event(&track, 185, Some("sess_a"), Some(1_700_000_000_000)).unwrap();
        let e3 = build_listening_event(&track, 90, Some("sess_b"), Some(1_700_000_200_000)).unwrap();

        upsert_listening_event(&mut data, e1);
        upsert_listening_event(&mut data, e2);
        upsert_listening_event(&mut data, e3);

        assert_eq!(data.events.len(), 2);
        assert_eq!(data.events[0].listened_sec, 185);
        assert_eq!(data.events[1].listened_sec, 90);
    }

    #[test]
    fn compute_summary_filters_timeframes_and_ranks_top_lists() {
        let now_ms = 1_735_689_600_000u64;
        let day = DAY_MS as u64;
        let t_a = sample_track("dz_1", "Song A", "Artist One");
        let t_b = sample_track("dz_2", "Song B", "Artist Two");
        let t_old = sample_track("dz_3", "Old Song", "Vintage Artist");

        let events = vec![
            build_listening_event(&t_a, 200, Some("s1"), Some(now_ms - 1 * HOUR_MS as u64)).unwrap(),
            build_listening_event(&t_a, 180, Some("s2"), Some(now_ms - 2 * day)).unwrap(),
            build_listening_event(&t_b, 120, Some("s3"), Some(now_ms - 15 * day)).unwrap(),
            build_listening_event(&t_old, 300, Some("s4"), Some(now_ms - 60 * day)).unwrap(),
        ];

        let week = compute_stats_summary(&events, StatsRange::Week, now_ms, 0);
        assert_eq!(week.total_plays, 2);
        assert_eq!(week.total_seconds, 380);
        assert_eq!(week.unique_artists, 1);
        assert_eq!(week.top_artists[0].artist, "Artist One");
        assert_eq!(week.top_artists[0].share_pct, 100);
        assert_eq!(week.daily_activity.len(), 7);

        let month = compute_stats_summary(&events, StatsRange::Month, now_ms, 0);
        assert_eq!(month.total_plays, 3);
        assert_eq!(month.total_seconds, 500);
        assert_eq!(month.unique_artists, 2);
        assert_eq!(month.top_artists[0].artist, "Artist One");
        assert_eq!(month.top_artists[1].artist, "Artist Two");

        let all = compute_stats_summary(&events, StatsRange::All, now_ms, 0);
        assert_eq!(all.total_plays, 4);
        assert_eq!(all.total_seconds, 800);
        assert_eq!(all.unique_tracks, 3);
        assert_eq!(all.top_tracks[0].title, "Song A");
        assert_eq!(all.top_tracks[0].plays, 2);
    }

    #[test]
    fn compute_streaks_handles_current_yesterday_and_broken_runs() {
        let now_ms = 1_735_689_600_000u64 + 12 * HOUR_MS as u64;
        let day = DAY_MS as u64;
        let t = sample_track("dz_9", "Track", "Artist");

        let active_events = vec![
            build_listening_event(&t, 60, Some("a1"), Some(now_ms)).unwrap(),
            build_listening_event(&t, 60, Some("a2"), Some(now_ms - day)).unwrap(),
            build_listening_event(&t, 60, Some("a3"), Some(now_ms - 2 * day)).unwrap(),
            build_listening_event(&t, 60, Some("a4"), Some(now_ms - 10 * day)).unwrap(),
            build_listening_event(&t, 60, Some("a5"), Some(now_ms - 11 * day)).unwrap(),
            build_listening_event(&t, 60, Some("a6"), Some(now_ms - 12 * day)).unwrap(),
            build_listening_event(&t, 60, Some("a7"), Some(now_ms - 13 * day)).unwrap(),
        ];
        let summary = compute_stats_summary(&active_events, StatsRange::All, now_ms, 0);
        assert_eq!(summary.current_streak_days, 3);
        assert_eq!(summary.longest_streak_days, 4);
        assert_eq!(summary.peak_hour, Some(12));

        let broken_events = vec![
            build_listening_event(&t, 60, Some("b1"), Some(now_ms - 3 * day)).unwrap(),
            build_listening_event(&t, 60, Some("b2"), Some(now_ms - 4 * day)).unwrap(),
        ];
        let broken = compute_stats_summary(&broken_events, StatsRange::All, now_ms, 0);
        assert_eq!(broken.current_streak_days, 0);
        assert_eq!(broken.longest_streak_days, 2);
    }

    #[test]
    fn store_roundtrip_and_clear_persist_cleanly() {
        let (dir, store) = temp_store("roundtrip");
        let t = sample_track("dz_55", "Pulse", "Neon");
        let ev = build_listening_event(&t, 125, Some("s_persist"), Some(1_735_689_600_000)).unwrap();
        let count = record_event_in_store(&store, ev).expect("record");
        assert_eq!(count, 1);

        let loaded: ListeningStatsStore = store.read_strict(STATS_FILE_NAME).expect("read");
        assert_eq!(loaded.events.len(), 1);
        assert_eq!(loaded.events[0].listened_sec, 125);

        clear_stats_in_store(&store).expect("clear");
        let after_clear: ListeningStatsStore = store.read_strict(STATS_FILE_NAME).expect("read cleared");
        assert!(after_clear.events.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn range_parser_rejects_unknown_values() {
        assert_eq!(StatsRange::parse(Some("week")).unwrap(), StatsRange::Week);
        assert_eq!(StatsRange::parse(Some("month")).unwrap(), StatsRange::Month);
        assert_eq!(StatsRange::parse(Some("all")).unwrap(), StatsRange::All);
        assert!(StatsRange::parse(Some("decade")).is_err());
    }
}
