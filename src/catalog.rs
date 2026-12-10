use crate::models::{
    AlbumDetails, AlbumSummary, Artist, ArtistProfile, History, HomeFeed, Library, MixCard,
    SearchResponse, Settings, ShowcaseCard, StationCard, StationDetails, TopResult, Track,
};

use futures_util::future::join_all;
use reqwest::Client;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::RwLock;
use std::time::{Duration, Instant};
use url::Url;

const DEEZER_API: &str = "https://api.deezer.com";

const ARAB_SEED_ARTISTS: &[&str] = &[
    "AL SHAMI",
    "Amr Diab",
    "Siilawy",
    "Nassif Zeytoun",
    "Amjad Jomaa",
    "Marwan Pablo",
    "Cairokee",
    "Ramy Sabry",
    "TUL8TE",
    "Sherine",
    "Elissa",
    "Tamer Hosny",
];

const GLOBAL_SEED_ARTISTS: &[&str] = &[
    "The Weeknd",
    "Eminem",
    "Drake",
    "Adele",
    "Travis Scott",
    "Billie Eilish",
];

const MIX_ACCENTS: &[&str] = &[
    "#4ade80", "#c084fc", "#fb7185", "#38bdf8", "#facc15", "#fb923c", "#2dd4bf", "#a78bfa",
];

const RADIO_PASTELS: &[&str] = &[
    "#b8b8ff", "#ff99c8", "#c7a4ff", "#f896d8", "#ffe047", "#7bdcb5", "#ffb385", "#90dbf4",
];

struct CacheItem {
    value: Value,
    expires_at: Instant,
}

pub struct CatalogClient {
    http: Client,
    cache: RwLock<HashMap<String, CacheItem>>,
}

impl CatalogClient {
    pub fn new(http: Client) -> Self {
        Self {
            http,
            cache: RwLock::new(HashMap::new()),
        }
    }

    fn get_cache<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T> {
        let guard = self.cache.read().ok()?;
        let item = guard.get(key)?;
        if Instant::now() >= item.expires_at {
            return None;
        }
        serde_json::from_value(item.value.clone()).ok()
    }

    fn set_cache<T: serde::Serialize>(&self, key: String, val: &T, ttl: Duration) {
        if let Ok(json) = serde_json::to_value(val) {
            if let Ok(mut guard) = self.cache.write() {
                let now = Instant::now();
                if guard.len() > 600 {
                    guard.retain(|_, v| v.expires_at > now);
                }
                if guard.len() > 600 {
                    if let Some(first) = guard.keys().next().cloned() {
                        guard.remove(&first);
                    }
                }
                guard.insert(
                    key,
                    CacheItem {
                        value: json,
                        expires_at: now + ttl,
                    },
                );
            }
        }
    }

    async fn dz_get(&self, path_and_query: &str) -> Result<Value, String> {
        let url = format!("{DEEZER_API}{path_and_query}");
        let res = self
            .http
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("Catalog request error: {e}"))?;
        if !res.status().is_success() {
            return Err(format!("Catalog HTTP {}", res.status().as_u16()));
        }
        let data: Value = res.json().await.map_err(|e| format!("Catalog JSON error: {e}"))?;
        if let Some(err) = data.get("error") {
            let msg = err
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("Catalog API error");
            return Err(msg.to_string());
        }
        Ok(data)
    }

    async fn dz_search(&self, kind: &str, query: &str, limit: usize) -> Result<Value, String> {
        let mut u = Url::parse(&format!("{DEEZER_API}/search/{kind}")).map_err(|e| e.to_string())?;
        u.query_pairs_mut()
            .append_pair("q", query)
            .append_pair("limit", &limit.to_string());
        let res = self
            .http
            .get(u)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("Catalog search error: {e}"))?;
        if !res.status().is_success() {
            return Err(format!("Catalog HTTP {}", res.status().as_u16()));
        }
        res.json().await.map_err(|e| format!("Catalog JSON error: {e}"))
    }

    async fn resolve_artist_basic_by_name(&self, name: &str) -> Option<Artist> {
        let clean = name.split(',').next().unwrap_or("").trim();
        if clean.is_empty() {
            return None;
        }
        let key = format!("basic-artist:{}", clean.to_lowercase());
        if let Some(hit) = self.get_cache::<Option<Artist>>(&key) {
            return hit;
        }
        let res = self.dz_search("artist", clean, 3).await.ok()?;
        let list = res.get("data").and_then(Value::as_array)?;
        let pick = list
            .iter()
            .find(|a| {
                a.get("name")
                    .and_then(Value::as_str)
                    .map(|s| s.eq_ignore_ascii_case(clean))
                    .unwrap_or(false)
            })
            .or_else(|| list.first())
            .and_then(map_dz_artist);
        self.set_cache(key, &pick, Duration::from_secs(3600));
        pick
    }

    async fn get_related_artists(&self, artist_id: &str, limit: usize) -> Vec<Artist> {
        if !is_valid_deezer_id(artist_id) {
            return Vec::new();
        }
        let key = format!("related:{artist_id}:{limit}");
        if let Some(hit) = self.get_cache::<Vec<Artist>>(&key) {
            return hit;
        }
        let list = match self.dz_get(&format!("/artist/{artist_id}/related?limit={limit}")).await {
            Ok(data) => data
                .get("data")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(map_dz_artist).collect())
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        self.set_cache(key, &list, Duration::from_secs(3600));
        list
    }

    async fn get_artist_top_tracks(&self, artist_id: &str, limit: usize) -> Vec<Track> {
        if !is_valid_deezer_id(artist_id) {
            return Vec::new();
        }
        let key = format!("top:{artist_id}:{limit}");
        if let Some(hit) = self.get_cache::<Vec<Track>>(&key) {
            return hit;
        }
        let list = match self.dz_get(&format!("/artist/{artist_id}/top?limit={limit}")).await {
            Ok(data) => data
                .get("data")
                .and_then(Value::as_array)
                .map(|arr| arr.iter().filter_map(|t| map_dz_track(t, None)).collect())
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        self.set_cache(key, &list, Duration::from_secs(1800));
        list
    }

    pub async fn search_catalog(&self, query: &str) -> Result<SearchResponse, String> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(SearchResponse {
                source: "none".to_string(),
                top_result: None,
                tracks: Vec::new(),
                artists: Vec::new(),
                albums: Vec::new(),
            });
        }
        let key = format!("search:{}", q.to_lowercase());
        if let Some(hit) = self.get_cache::<SearchResponse>(&key) {
            return Ok(hit);
        }

        let (t_res, a_res, alb_res) = tokio::join!(
            self.dz_search("track", q, 20),
            self.dz_search("artist", q, 10),
            self.dz_search("album", q, 10),
        );

        let tracks: Vec<Track> = t_res
            .ok()
            .and_then(|v| v.get("data").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|t| map_dz_track(t, None))
            .collect();
        let artists: Vec<Artist> = a_res
            .ok()
            .and_then(|v| v.get("data").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(map_dz_artist)
            .collect();
        let albums: Vec<AlbumSummary> = alb_res
            .ok()
            .and_then(|v| v.get("data").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(map_dz_album)
            .collect();

        let ql = q.to_lowercase();
        let top_result = if let Some(a) = artists.first() {
            if a.name.to_lowercase() == ql || a.name.to_lowercase().starts_with(&ql) {
                serde_json::to_value(a).ok().map(|item| TopResult {
                    kind: "artist".to_string(),
                    item,
                })
            } else if let Some(t) = tracks.first() {
                serde_json::to_value(t).ok().map(|item| TopResult {
                    kind: "track".to_string(),
                    item,
                })
            } else {
                serde_json::to_value(a).ok().map(|item| TopResult {
                    kind: "artist".to_string(),
                    item,
                })
            }
        } else if let Some(t) = tracks.first() {
            serde_json::to_value(t).ok().map(|item| TopResult {
                kind: "track".to_string(),
                item,
            })
        } else {
            None
        };

        let resp = SearchResponse {
            source: "catalog".to_string(),
            top_result,
            tracks,
            artists,
            albums,
        };
        self.set_cache(key, &resp, Duration::from_secs(600));
        Ok(resp)
    }

    pub async fn get_artist_radio(
        &self,
        id: &str,
        name: &str,
        kind: &str,
    ) -> Result<StationDetails, String> {
        let mut artist_id = id.trim().to_string();
        let mut artist_opt = None;

        if artist_id.is_empty() && !name.trim().is_empty() {
            if let Some(a) = self.resolve_artist_basic_by_name(name).await {
                artist_id = a.id.clone();
                artist_opt = Some(a);
            }
        }
        if artist_id.is_empty() {
            return Err("Could not resolve artist for radio station.".to_string());
        }
        if !is_valid_deezer_id(&artist_id) {
            return Err("Invalid artist ID.".to_string());
        }

        let key = format!("radio:{kind}:{artist_id}");
        if let Some(hit) = self.get_cache::<StationDetails>(&key) {
            return Ok(hit);
        }

        if !artist_id.is_empty() && !is_valid_deezer_id(&artist_id) {
            return Err("Invalid artist ID.".to_string());
        }

        let artist = match artist_opt {
            Some(a) => a,
            None => {
                let info = self.dz_get(&format!("/artist/{artist_id}")).await?;
                map_dz_artist(&info).ok_or_else(|| "Artist not found".to_string())?
            }
        };

        let radio_path = format!("/artist/{}/radio?limit=25", artist.id);
        let (radio_res, top_res, related) = tokio::join!(
            self.dz_get(&radio_path),
            self.get_artist_top_tracks(&artist.id, 8),
            self.get_related_artists(&artist.id, 6),
        );

        let mut seen = HashSet::new();
        let mut tracks = Vec::new();
        let mut push_unique = |t: Track| {
            if seen.insert(t.id.clone()) {
                tracks.push(t);
            }
        };

        for t in top_res.iter().take(4).cloned() {
            push_unique(t);
        }
        if let Ok(radio_val) = radio_res {
            if let Some(arr) = radio_val.get("data").and_then(Value::as_array) {
                for raw in arr {
                    if let Some(t) = map_dz_track(raw, None) {
                        push_unique(t);
                    }
                }
            }
        }
        for t in top_res.into_iter().skip(4) {
            push_unique(t);
        }

        let rel_names: Vec<&str> = related.iter().take(3).map(|r| r.name.as_str()).collect();
        let subtitle = if !rel_names.is_empty() {
            format!("With {} and more", rel_names.join(", "))
        } else {
            format!("Non-stop {} radio", artist.name)
        };

        let details = StationDetails {
            id: format!("{kind}_{}", artist.id),
            kind: kind.to_string(),
            title: if kind == "mix" {
                format!("{} Mix", artist.name)
            } else {
                format!("{} Radio", artist.name)
            },
            artist_name: artist.name,
            artist_id: artist.id,
            image: artist.image,
            related_images: related
                .iter()
                .take(2)
                .map(|r| r.image.clone())
                .filter(|s| !s.is_empty())
                .collect(),
            subtitle,
            tracks,
        };
        self.set_cache(key, &details, Duration::from_secs(1200));
        Ok(details)
    }

    pub async fn get_autoplay_tracks(
        &self,
        seed_track_id: &str,
        seed_artist_id: &str,
        seed_artist_name: &str,
        seed_title: &str,
        exclude_ids: &[String],
        exclude_keys: &[String],
        limit: usize,
    ) -> Result<Vec<Track>, String> {
        let capped_limit = limit.clamp(1, 25);
        let dz_track_id = extract_deezer_numeric_id(seed_track_id);

        let mut artist_id = seed_artist_id.trim().to_string();
        if !is_valid_deezer_id(&artist_id) {
            artist_id.clear();
        }
        if artist_id.is_empty() && !seed_artist_name.trim().is_empty() {
            let primary = primary_artist_name(seed_artist_name);
            if !primary.is_empty() {
                if let Some(a) = self.resolve_artist_basic_by_name(&primary).await {
                    artist_id = a.id;
                }
            }
        }
        if artist_id.is_empty() && !seed_title.trim().is_empty() {
            let q = format!("{} {}", seed_artist_name.trim(), seed_title.trim());
            if let Ok(search) = self.search_catalog(q.trim()).await {
                if let Some(first) = search.tracks.first() {
                    if is_valid_deezer_id(&first.artist_id) {
                        artist_id = first.artist_id.clone();
                    }
                }
            }
        }

        let mut candidates: Vec<Track> = Vec::new();

        if let Some(ref tid) = dz_track_id {
            let related_path = format!("/track/{tid}/related?limit=20");
            if let Ok(val) = self.dz_get(&related_path).await {
                if let Some(arr) = val.get("data").and_then(Value::as_array) {
                    for raw in arr {
                        if let Some(t) = map_dz_track(raw, None) {
                            candidates.push(t);
                        }
                    }
                }
            }
        }

        if is_valid_deezer_id(&artist_id) {
            let radio_path = format!("/artist/{artist_id}/radio?limit=25");
            let (radio_res, top_res, related_artists) = tokio::join!(
                self.dz_get(&radio_path),
                self.get_artist_top_tracks(&artist_id, 15),
                self.get_related_artists(&artist_id, 4),
            );
            if let Ok(radio_val) = radio_res {
                if let Some(arr) = radio_val.get("data").and_then(Value::as_array) {
                    for raw in arr {
                        if let Some(t) = map_dz_track(raw, None) {
                            candidates.push(t);
                        }
                    }
                }
            }
            candidates.extend(top_res);

            if candidates.len() < capped_limit * 2 && !related_artists.is_empty() {
                let rel_futs = related_artists
                    .iter()
                    .take(2)
                    .map(|ra| self.get_artist_top_tracks(&ra.id, 8));
                for list in join_all(rel_futs).await {
                    candidates.extend(list);
                }
            }
        }

        let mut id_set: HashSet<String> = exclude_ids
            .iter()
            .take(250)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !seed_track_id.trim().is_empty() {
            id_set.insert(seed_track_id.trim().to_string());
        }
        let mut key_set: HashSet<String> = exclude_keys
            .iter()
            .take(250)
            .map(|s| normalize_autoplay_key(s))
            .filter(|s| !s.is_empty())
            .collect();
        if !seed_title.trim().is_empty() {
            key_set.insert(track_autoplay_key(seed_artist_name, seed_title));
        }

        Ok(dedupe_autoplay_candidates(
            candidates,
            &id_set,
            &key_set,
            capped_limit,
        ))
    }

    pub async fn get_home_feed(
        &self,
        library: &Library,
        history: &History,
        settings: &Settings,
    ) -> Result<HomeFeed, String> {
        let user_top_names = extract_user_top_artists(library, history, settings);
        let top_slice: Vec<String> = user_top_names.into_iter().take(8).collect();
        let feed_key = format!("homefeed:{}", top_slice.join("|").to_lowercase());
        if let Some(hit) = self.get_cache::<HomeFeed>(&feed_key) {
            return Ok(hit);
        }

        let mut desired_names = Vec::new();
        let mut seen_names = HashSet::new();
        let mut add_name = |n: &str| {
            let k = n.to_lowercase();
            if seen_names.insert(k) {
                desired_names.push(n.to_string());
            }
        };
        for n in &top_slice {
            add_name(n);
        }
        for n in ARAB_SEED_ARTISTS {
            add_name(n);
        }
        for n in GLOBAL_SEED_ARTISTS {
            add_name(n);
        }

        let artist_futs = desired_names
            .iter()
            .take(16)
            .map(|n| self.resolve_artist_basic_by_name(n));

        let (resolved_raw, global_chart, pop_chart, rap_chart) = tokio::join!(
            join_all(artist_futs),
            self.dz_get("/chart/0?limit=20"),
            self.dz_get("/chart/132?limit=12"),
            self.dz_get("/chart/116?limit=12"),
        );

        let mut resolved_artists = Vec::new();
        let mut seen_ids = HashSet::new();
        for a in resolved_raw.into_iter().flatten() {
            if !a.id.is_empty() && seen_ids.insert(a.id.clone()) {
                resolved_artists.push(a);
            }
        }

        let mix_seeds: Vec<Artist> = resolved_artists.iter().take(8).cloned().collect();
        let related_lists = join_all(mix_seeds.iter().map(|a| self.get_related_artists(&a.id, 4))).await;

        let is_arab_artist = |name: &str| {
            ARAB_SEED_ARTISTS
                .iter()
                .any(|seed| seed.eq_ignore_ascii_case(name))
        };

        let top_mixes: Vec<MixCard> = mix_seeds
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let rel = &related_lists[i];
                let rel_names: Vec<&str> = rel.iter().take(3).map(|r| r.name.as_str()).collect();
                MixCard {
                    id: format!("mix_{}", a.id),
                    artist_id: a.id.clone(),
                    artist_name: a.name.clone(),
                    title: format!("{} Mix", a.name),
                    subtitle: if rel_names.is_empty() {
                        format!("{} essentials", a.name)
                    } else {
                        format!("{} and more", rel_names.join(", "))
                    },
                    image: a.image.clone(),
                    accent_color: MIX_ACCENTS[i % MIX_ACCENTS.len()].to_string(),
                    region: if is_arab_artist(&a.name) { "arab" } else { "global" }.to_string(),
                }
            })
            .collect();

        let stations: Vec<StationCard> = mix_seeds
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let rel = &related_lists[i];
                let rel_names: Vec<&str> = rel.iter().take(3).map(|r| r.name.as_str()).collect();
                let left = rel
                    .first()
                    .map(|r| r.image.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| a.image.clone());
                let right = rel
                    .get(1)
                    .or_else(|| rel.first())
                    .map(|r| r.image.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| a.image.clone());
                StationCard {
                    id: format!("radio_{}", a.id),
                    artist_id: a.id.clone(),
                    artist_name: a.name.clone(),
                    title: a.name.clone(),
                    subtitle: if rel_names.is_empty() {
                        format!("Non-stop {} station", a.name)
                    } else {
                        format!("With {} and more", rel_names.join(", "))
                    },
                    center_image: a.image.clone(),
                    left_image: left,
                    right_image: right,
                    bg_color: RADIO_PASTELS[i % RADIO_PASTELS.len()].to_string(),
                    region: if is_arab_artist(&a.name) { "arab" } else { "global" }.to_string(),
                }
            })
            .collect();

        // Arab trending tracks
        let arab_artists: Vec<&Artist> = resolved_artists
            .iter()
            .filter(|a| is_arab_artist(&a.name))
            .take(8)
            .collect();
        let arab_batches = join_all(arab_artists.iter().map(|a| self.get_artist_top_tracks(&a.id, 3))).await;
        let mut arab_trending = Vec::new();
        let mut seen_arab = HashSet::new();
        for rank in 0..3 {
            for batch in &arab_batches {
                if let Some(t) = batch.get(rank) {
                    if seen_arab.insert(t.id.clone()) {
                        arab_trending.push(t.clone());
                    }
                }
            }
        }

        // Recommended for today
        let mut rec_artists = Vec::new();
        let mut seen_rec_artist = HashSet::new();
        for rel in related_lists.iter().take(4) {
            for ra in rel.iter().take(2) {
                if seen_rec_artist.insert(ra.id.clone()) {
                    rec_artists.push(ra.clone());
                }
            }
        }
        let rec_batches = join_all(rec_artists.iter().take(6).map(|a| self.get_artist_top_tracks(&a.id, 3))).await;
        let mut recommended_today = Vec::new();
        let mut seen_rec_track = HashSet::new();
        for rank in 0..3 {
            for batch in &rec_batches {
                if let Some(t) = batch.get(rank) {
                    if seen_rec_track.insert(t.id.clone()) {
                        recommended_today.push(t.clone());
                    }
                }
            }
        }

        // Global & English Pop/Rap charts interleaved
        let g_val = global_chart.unwrap_or(Value::Null);
        let p_val = pop_chart.unwrap_or(Value::Null);
        let r_val = rap_chart.unwrap_or(Value::Null);

        let g_list = g_val.pointer("/tracks/data").and_then(Value::as_array);
        let p_list = p_val.pointer("/tracks/data").and_then(Value::as_array);
        let r_list = r_val.pointer("/tracks/data").and_then(Value::as_array);

        let mut global_tracks = Vec::new();
        let mut seen_glob = HashSet::new();
        let mut push_glob = |raw: &Value| {
            if let Some(t) = map_dz_track(raw, None) {
                if seen_glob.insert(t.id.clone()) {
                    global_tracks.push(t);
                }
            }
        };
        for i in 0..16 {
            if let Some(v) = g_list.and_then(|a| a.get(i)) {
                push_glob(v);
            }
            if let Some(v) = p_list.and_then(|a| a.get(i)) {
                push_glob(v);
            }
            if let Some(v) = r_list.and_then(|a| a.get(i)) {
                push_glob(v);
            }
        }

        let global_artists: Vec<Artist> = g_val
            .pointer("/artists/data")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(map_dz_artist).collect())
            .unwrap_or_default();
        let global_albums: Vec<AlbumSummary> = g_val
            .pointer("/albums/data")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(map_dz_album).collect())
            .unwrap_or_default();

        let mut favorite_artists = resolved_artists;
        for ga in global_artists {
            if favorite_artists.len() >= 16 {
                break;
            }
            if seen_ids.insert(ga.id.clone()) {
                favorite_artists.push(ga);
            }
        }

        let mut made_for_you = Vec::new();
        if let Some(m) = top_mixes.first() {
            made_for_you.push(ShowcaseCard {
                id: m.id.clone(),
                kind: "mix".to_string(),
                artist_id: m.artist_id.clone(),
                kicker: "Made for you".to_string(),
                title: m.title.clone(),
                subtitle: m.subtitle.clone(),
                image: m.image.clone(),
                accent_color: m.accent_color.clone(),
                region: m.region.clone(),
            });
        }
        if let Some(s) = stations.get(1) {
            made_for_you.push(ShowcaseCard {
                id: s.id.clone(),
                kind: "radio".to_string(),
                artist_id: s.artist_id.clone(),
                kicker: format!("More like {}", s.artist_name),
                title: format!("{} Radio", s.artist_name),
                subtitle: s.subtitle.clone(),
                image: s.center_image.clone(),
                accent_color: s.bg_color.clone(),
                region: s.region.clone(),
            });
        }
        if let Some(m) = top_mixes.get(2) {
            made_for_you.push(ShowcaseCard {
                id: m.id.clone(),
                kind: "mix".to_string(),
                artist_id: m.artist_id.clone(),
                kicker: "Arab Spotlight".to_string(),
                title: m.title.clone(),
                subtitle: m.subtitle.clone(),
                image: m.image.clone(),
                accent_color: m.accent_color.clone(),
                region: "arab".to_string(),
            });
        }
        if let Some(s) = stations.get(4) {
            made_for_you.push(ShowcaseCard {
                id: s.id.clone(),
                kind: "radio".to_string(),
                artist_id: s.artist_id.clone(),
                kicker: "Global Radio".to_string(),
                title: format!("{} Radio", s.artist_name),
                subtitle: s.subtitle.clone(),
                image: s.center_image.clone(),
                accent_color: s.bg_color.clone(),
                region: "global".to_string(),
            });
        }

        let feed = HomeFeed {
            top_mixes,
            stations,
            tracks: global_tracks.clone(),
            artists: favorite_artists.clone(),
            albums: global_albums.clone(),
            favorite_artists,
            arab_trending,
            recommended_today,
            made_for_you,
            global_tracks,
            global_albums,
        };
        self.set_cache(feed_key, &feed, Duration::from_secs(900));
        Ok(feed)
    }

    pub async fn get_artist_profile(&self, id: &str, name: &str) -> Result<ArtistProfile, String> {
        let mut artist_id = id.trim().to_string();
        let artist_name = name.split(',').next().unwrap_or("").trim().to_string();
        if artist_id.is_empty() && artist_name.is_empty() {
            return Err("Provide an artist id or name.".to_string());
        }

        let key = if !artist_id.is_empty() {
            format!("artist:id:{artist_id}")
        } else {
            format!("artist:name:{}", artist_name.to_lowercase())
        };
        if let Some(hit) = self.get_cache::<ArtistProfile>(&key) {
            return Ok(hit);
        }

        let mut artist_opt = None;
        if artist_id.is_empty() {
            match self.resolve_artist_basic_by_name(&artist_name).await {
                Some(a) => {
                    artist_id = a.id.clone();
                    artist_opt = Some(a);
                }
                None => {
                    let empty = ArtistProfile {
                        name: artist_name,
                        ..ArtistProfile::default()
                    };
                    self.set_cache(key, &empty, Duration::from_secs(300));
                    return Ok(empty);
                }
            }
        }

        if !artist_id.is_empty() && !is_valid_deezer_id(&artist_id) {
            return Err("Invalid artist ID.".to_string());
        }

        let artist = match artist_opt {
            Some(a) => a,
            None => {
                let info = self.dz_get(&format!("/artist/{artist_id}")).await?;
                map_dz_artist(&info).ok_or_else(|| "Artist not found".to_string())?
            }
        };

        let top_path = format!("/artist/{}/top?limit=15", artist.id);
        let albums_path = format!("/artist/{}/albums?limit=12", artist.id);
        let (top_res, albums_res, related_artists) = tokio::join!(
            self.dz_get(&top_path),
            self.dz_get(&albums_path),
            self.get_related_artists(&artist.id, 8),
        );

        let top_tracks: Vec<Track> = top_res
            .ok()
            .and_then(|v| v.get("data").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|t| {
                let mut tr = map_dz_track(t, None)?;
                if tr.artist_image.is_empty() {
                    tr.artist_image = artist.image.clone();
                }
                if tr.artist_id.is_empty() {
                    tr.artist_id = artist.id.clone();
                }
                Some(tr)
            })
            .collect();

        let albums: Vec<AlbumSummary> = albums_res
            .ok()
            .and_then(|v| v.get("data").and_then(Value::as_array).cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|a| {
                let mut alb = map_dz_album(a)?;
                if alb.artist.is_empty() || alb.artist == "Various Artists" {
                    alb.artist = artist.name.clone();
                }
                if alb.artist_id.is_empty() {
                    alb.artist_id = artist.id.clone();
                }
                Some(alb)
            })
            .collect();

        let profile = ArtistProfile {
            id: artist.id.clone(),
            name: artist.name.clone(),
            image: artist.image,
            fans: artist.fans,
            album_count: artist.album_count,
            top_tracks,
            albums,
            related_artists,
        };
        self.set_cache(format!("artist:id:{}", artist.id), &profile, Duration::from_secs(1200));
        self.set_cache(
            format!("artist:name:{}", artist.name.to_lowercase()),
            &profile,
            Duration::from_secs(1200),
        );
        Ok(profile)
    }

    pub async fn get_album_details(&self, album_id: &str) -> Result<AlbumDetails, String> {
        let id = album_id.trim();
        if !is_valid_deezer_id(id) {
            return Err("Invalid or missing album ID.".to_string());
        }
        let key = format!("album:{id}");
        if let Some(hit) = self.get_cache::<AlbumDetails>(&key) {
            return Ok(hit);
        }

        let data = self.dz_get(&format!("/album/{id}")).await?;
        let summary = map_dz_album(&data).ok_or_else(|| "Album not found".to_string())?;
        let tracks = data
            .pointer("/tracks/data")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|t| map_dz_track(t, Some(&data)))
                    .collect()
            })
            .unwrap_or_default();

        let details = AlbumDetails {
            id: summary.id,
            title: summary.title,
            artist: summary.artist,
            artist_id: summary.artist_id,
            image: summary.image,
            release_date: summary.release_date,
            track_count: summary.track_count,
            tracks,
        };
        self.set_cache(key, &details, Duration::from_secs(1200));
        Ok(details)
    }
}

fn is_valid_deezer_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())
}

fn extract_user_top_artists(library: &Library, history: &History, settings: &Settings) -> Vec<String> {
    let mut counts: HashMap<String, (String, u32)> = HashMap::new();
    let mut bump = |raw: &str, weight: u32| {
        let primary = raw.split(',').next().unwrap_or("").trim();
        if primary.is_empty() || primary.eq_ignore_ascii_case("unknown artist") {
            return;
        }
        let key = primary.to_lowercase();
        let entry = counts.entry(key).or_insert_with(|| (primary.to_string(), 0));
        entry.1 += weight;
    };

    for a in &settings.favorite_artists {
        bump(a, 8);
    }
    for t in &history.recent_tracks {
        bump(&t.artist, 4);
    }
    for t in &library.liked_tracks {
        bump(&t.artist, 3);
    }
    for pl in &library.playlists {
        for t in pl.tracks.iter().take(40) {
            bump(&t.artist, 1);
        }
    }

    let mut pairs: Vec<(String, u32)> = counts.into_values().collect();
    pairs.sort_by_key(|item| std::cmp::Reverse(item.1));
    pairs.into_iter().map(|(name, _)| name).collect()
}

pub fn map_dz_track(t: &Value, fallback_album: Option<&Value>) -> Option<Track> {
    let title = t.get("title")?.as_str()?.trim();
    if title.is_empty() {
        return None;
    }
    let id = t.get("id").and_then(Value::as_u64).unwrap_or(0);
    let album = t.get("album").or(fallback_album);
    let artist = t.get("artist");

    let artist_name = artist
        .and_then(|a| a.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("Unknown Artist")
        .trim()
        .to_string();
    let artist_id = artist
        .and_then(|a| a.get("id"))
        .and_then(Value::as_u64)
        .map(|n| n.to_string())
        .unwrap_or_default();
    let artist_image = artist
        .and_then(|a| {
            a.get("picture_medium")
                .or_else(|| a.get("picture_big"))
                .or_else(|| a.get("picture"))
        })
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let album_title = album
        .and_then(|a| a.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let album_id = album
        .and_then(|a| a.get("id"))
        .and_then(Value::as_u64)
        .map(|n| n.to_string())
        .unwrap_or_default();
    let image = album
        .and_then(|a| {
            a.get("cover_big")
                .or_else(|| a.get("cover_medium"))
                .or_else(|| a.get("cover"))
        })
        .and_then(Value::as_str)
        .map(|s| s.to_string())
        .unwrap_or_else(|| artist_image.clone());

    let duration_sec = t.get("duration").and_then(Value::as_u64).unwrap_or(0);

    Some(Track {
        id: format!("dz_{id}"),
        title: title.to_string(),
        artist: artist_name,
        artist_id,
        artist_image,
        album: album_title,
        album_id,
        duration_ms: duration_sec * 1000,
        image,
        spotify_uri: String::new(),
        preview_url: t
            .get("preview")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        youtube_id: String::new(),
        source: "catalog".to_string(),
    })
}

pub fn map_dz_artist(a: &Value) -> Option<Artist> {
    let name = a.get("name")?.as_str()?.trim();
    if name.is_empty() {
        return None;
    }
    let id = a.get("id").and_then(Value::as_u64)?.to_string();
    let image = a
        .get("picture_big")
        .or_else(|| a.get("picture_xl"))
        .or_else(|| a.get("picture_medium"))
        .or_else(|| a.get("picture"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    Some(Artist {
        id,
        name: name.to_string(),
        image,
        fans: a.get("nb_fan").and_then(Value::as_u64).unwrap_or(0),
        album_count: a.get("nb_album").and_then(Value::as_u64).unwrap_or(0),
    })
}

pub fn map_dz_album(alb: &Value) -> Option<AlbumSummary> {
    let title = alb.get("title")?.as_str()?.trim();
    if title.is_empty() {
        return None;
    }
    let id = alb.get("id").and_then(Value::as_u64)?.to_string();
    let artist_name = alb
        .pointer("/artist/name")
        .and_then(Value::as_str)
        .unwrap_or("Various Artists")
        .trim()
        .to_string();
    let artist_id = alb
        .pointer("/artist/id")
        .and_then(Value::as_u64)
        .map(|n| n.to_string())
        .unwrap_or_default();
    let image = alb
        .get("cover_big")
        .or_else(|| alb.get("cover_medium"))
        .or_else(|| alb.get("cover"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    Some(AlbumSummary {
        id,
        title: title.to_string(),
        artist: artist_name,
        artist_id,
        image,
        release_date: alb
            .get("release_date")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        track_count: alb.get("nb_tracks").and_then(Value::as_u64).unwrap_or(0),
    })
}

pub fn extract_deezer_numeric_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix("dz_").unwrap_or(trimmed);
    if is_valid_deezer_id(stripped) {
        Some(stripped.to_string())
    } else {
        None
    }
}

pub fn primary_artist_name(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    let lower = s.to_ascii_lowercase();
    for sep in [",", "&", "feat.", "ft.", " x "] {
        if let Some(idx) = lower.find(sep) {
            if idx > 0 {
                s = s[..idx].trim().to_string();
                break;
            }
        }
    }
    s
}

pub fn normalize_autoplay_key(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn track_autoplay_key(artist: &str, title: &str) -> String {
    let clean_artist = primary_artist_name(artist).to_lowercase();
    let clean_title = title
        .split('(')
        .next()
        .unwrap_or(title)
        .split('[')
        .next()
        .unwrap_or(title)
        .trim()
        .to_lowercase();
    normalize_autoplay_key(&format!("{clean_artist}::{clean_title}"))
}

pub fn dedupe_autoplay_candidates(
    candidates: Vec<Track>,
    exclude_ids: &HashSet<String>,
    exclude_keys: &HashSet<String>,
    limit: usize,
) -> Vec<Track> {
    let mut seen_ids = exclude_ids.clone();
    let mut seen_keys = exclude_keys.clone();
    let mut out = Vec::with_capacity(limit.min(candidates.len()));
    for track in candidates {
        if track.id.trim().is_empty() || track.title.trim().is_empty() {
            continue;
        }
        let key = track_autoplay_key(&track.artist, &track.title);
        if seen_ids.contains(&track.id) || seen_keys.contains(&key) {
            continue;
        }
        seen_ids.insert(track.id.clone());
        seen_keys.insert(key);
        out.push(track);
        if out.len() >= limit {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_track(id: &str, artist: &str, title: &str) -> Track {
        Track {
            id: id.to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            ..Track::default()
        }
    }

    #[test]
    fn test_extract_deezer_numeric_id() {
        assert_eq!(extract_deezer_numeric_id("dz_123456"), Some("123456".to_string()));
        assert_eq!(extract_deezer_numeric_id("98765"), Some("98765".to_string()));
        assert_eq!(extract_deezer_numeric_id("sp_3n3Ppam7vgaVa1iaRUc9Lp"), None);
        assert_eq!(extract_deezer_numeric_id(""), None);
    }

    #[test]
    fn test_dedupe_autoplay_candidates_filters_ids_and_normalized_titles() {
        let candidates = vec![
            mk_track("dz_1", "Amr Diab", "Tamally Maak"),
            mk_track("dz_2", "Amr Diab", "Tamally Maak (Remastered)"),
            mk_track("dz_3", "Amr Diab feat. Guest", "Nour El Ein"),
            mk_track("dz_4", "Amr Diab", "Nour El Ein"),
            mk_track("dz_5", "Sherine", "Sabry Aalil"),
            mk_track("dz_6", "Elissa", "Ajmal Ihssas"),
        ];
        let mut excl_ids = HashSet::new();
        excl_ids.insert("dz_1".to_string());
        let mut excl_keys = HashSet::new();
        excl_keys.insert(track_autoplay_key("Amr Diab", "Tamally Maak"));

        let res = dedupe_autoplay_candidates(candidates, &excl_ids, &excl_keys, 2);
        assert_eq!(res.len(), 2);
        assert_eq!(res[0].id, "dz_3");
        assert_eq!(res[1].id, "dz_5");
    }
}
