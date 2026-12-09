use crate::models::{Library, Playlist, SavedAlbum, Session, Track, UserProfile};
use crate::store::JsonStore;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use futures_util::stream::{self, StreamExt};
use rand::RngCore;
use regex::Regex;
use reqwest::Client;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

const SPOTIFY_AUTH_URL: &str = "https://accounts.spotify.com/authorize";
const SPOTIFY_TOKEN_URL: &str = "https://accounts.spotify.com/api/token";
const SPOTIFY_API_BASE: &str = "https://api.spotify.com/v1";
const OAUTH_SCOPES: &str = "user-read-private user-read-email playlist-read-private playlist-read-collaborative user-library-read";

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn iso_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;

    // Howard Hinnant's civil-from-days algorithm (UTC Gregorian calendar)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

fn sha_short(input: &str, len: usize) -> String {
    let digest = Sha256::digest(input.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        hex.push_str(&format!("{b:02x}"));
    }
    hex.chars().take(len).collect()
}

#[derive(Clone)]
struct PendingPkce {
    state: String,
    verifier: String,
    client_id: String,
    created_at: u64,
}

pub struct SpotifyClient {
    http: Client,
    store: Arc<JsonStore>,
    redirect_uri: String,
    pending_pkce: Mutex<Option<PendingPkce>>,
}

impl SpotifyClient {
    pub fn new(http: Client, store: Arc<JsonStore>, redirect_uri: String) -> Self {
        Self {
            http,
            store,
            redirect_uri,
            pending_pkce: Mutex::new(None),
        }
    }

    pub fn create_auth_url(&self, client_id: &str) -> Result<String, String> {
        let clean_id = client_id.trim();
        if clean_id.is_empty() {
            return Err("Enter your Spotify Client ID first.".to_string());
        }

        let mut verifier_bytes = [0u8; 64];
        let mut state_bytes = [0u8; 24];
        rand::thread_rng().fill_bytes(&mut verifier_bytes);
        rand::thread_rng().fill_bytes(&mut state_bytes);

        let verifier = URL_SAFE_NO_PAD.encode(verifier_bytes);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = URL_SAFE_NO_PAD.encode(state_bytes);

        if let Ok(mut guard) = self.pending_pkce.lock() {
            *guard = Some(PendingPkce {
                state: state.clone(),
                verifier,
                client_id: clean_id.to_string(),
                created_at: now_ms(),
            });
        }

        let mut u = Url::parse(SPOTIFY_AUTH_URL).map_err(|e| e.to_string())?;
        u.query_pairs_mut()
            .append_pair("client_id", clean_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", &self.redirect_uri)
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", &challenge)
            .append_pair("state", &state)
            .append_pair("scope", OAUTH_SCOPES)
            .append_pair("show_dialog", "true");
        Ok(u.to_string())
    }

    pub async fn exchange_code(&self, code: &str, state: &str) -> Result<Session, String> {
        let pkce = {
            let mut guard = self
                .pending_pkce
                .lock()
                .map_err(|_| "Lock poisoned".to_string())?;
            let Some(current) = guard.as_ref() else {
                return Err(
                    "No active Spotify login session. Start login again from PulsePlay."
                        .to_string(),
                );
            };
            if now_ms().saturating_sub(current.created_at) > 15 * 60 * 1000 {
                *guard = None;
                return Err("Spotify login session expired. Try connecting again.".to_string());
            }
            if state.is_empty() || state != current.state {
                // Do not wipe pending_pkce on forged/mismatched state
                return Err("OAuth state mismatch.".to_string());
            }
            guard.take().unwrap()
        };

        let res = self
            .http
            .post(SPOTIFY_TOKEN_URL)
            .form(&[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("redirect_uri", self.redirect_uri.as_str()),
                ("client_id", pkce.client_id.as_str()),
                ("code_verifier", pkce.verifier.as_str()),
            ])
            .send()
            .await
            .map_err(|e| format!("Token request failed: {e}"))?;

        let status = res.status();
        let raw = res.text().await.unwrap_or_default();
        let data: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
        let access_token = data
            .get("access_token")
            .and_then(Value::as_str)
            .unwrap_or("");
        if !status.is_success() || access_token.is_empty() {
            let err_msg = data
                .get("error_description")
                .or_else(|| data.get("error"))
                .and_then(Value::as_str)
                .unwrap_or(raw.trim());
            return Err(if err_msg.is_empty() {
                format!("Token exchange failed ({status})")
            } else {
                err_msg.to_string()
            });
        }

        let expires_in = data
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(3600)
            .saturating_sub(60)
            .max(60);
        let session = Session {
            access_token: access_token.to_string(),
            refresh_token: data
                .get("refresh_token")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            expires_at: now_ms() + expires_in * 1000,
            scope: data
                .get("scope")
                .and_then(Value::as_str)
                .unwrap_or(OAUTH_SCOPES)
                .to_string(),
        };
        self.store.write("session.json", &session)?;
        Ok(session)
    }

    pub async fn get_valid_access_token(&self, client_id: &str) -> Option<String> {
        let session: Session = self.store.read("session.json");
        if session.access_token.is_empty() {
            return None;
        }
        if now_ms() < session.expires_at {
            return Some(session.access_token);
        }
        if session.refresh_token.is_empty() || client_id.trim().is_empty() {
            return None;
        }

        let res = self
            .http
            .post(SPOTIFY_TOKEN_URL)
            .form(&[
                ("grant_type", "refresh_token"),
                ("refresh_token", session.refresh_token.as_str()),
                ("client_id", client_id.trim()),
            ])
            .send()
            .await
            .ok()?;

        if !res.status().is_success() {
            return None;
        }
        let data: Value = res.json().await.ok()?;
        let access_token = data.get("access_token")?.as_str()?.to_string();
        let expires_in = data
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(3600)
            .saturating_sub(60)
            .max(60);
        let updated = Session {
            access_token: access_token.clone(),
            refresh_token: data
                .get("refresh_token")
                .and_then(Value::as_str)
                .map(|s| s.to_string())
                .unwrap_or(session.refresh_token),
            expires_at: now_ms() + expires_in * 1000,
            scope: data
                .get("scope")
                .and_then(Value::as_str)
                .map(|s| s.to_string())
                .unwrap_or(session.scope),
        };
        let _ = self.store.write("session.json", &updated);
        Some(access_token)
    }

    async fn api_get(&self, endpoint: &str, token: &str) -> Result<Value, String> {
        let url = if endpoint.starts_with("https://api.spotify.com/") {
            endpoint.to_string()
        } else if endpoint.starts_with('/') {
            format!("{SPOTIFY_API_BASE}{endpoint}")
        } else {
            return Err("Disallowed Spotify API endpoint URL.".to_string());
        };

        for attempt in 0..2 {
            let res = self
                .http
                .get(&url)
                .bearer_auth(token)
                .send()
                .await
                .map_err(|e| format!("Spotify request error: {e}"))?;

            if res.status().as_u16() == 429 && attempt == 0 {
                let wait_secs = res
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(2)
                    .min(5);
                tokio::time::sleep(Duration::from_secs(wait_secs)).await;
                continue;
            }

            let status = res.status();
            let raw = res.text().await.unwrap_or_default();
            let parsed: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
            if !status.is_success() {
                let msg = parsed
                    .pointer("/error/message")
                    .and_then(Value::as_str)
                    .map(|s| s.to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| {
                        let trimmed = raw.trim();
                        if trimmed.is_empty() {
                            format!("Spotify API error {}", status.as_u16())
                        } else {
                            trimmed.to_string()
                        }
                    });
                return Err(format!("Spotify API {}: {msg}", status.as_u16()));
            }
            return Ok(parsed);
        }

        Err("Spotify API rate-limited".to_string())
    }

    pub async fn sync_account(&self, client_id: &str) -> Result<Library, String> {
        let token = self
            .get_valid_access_token(client_id)
            .await
            .ok_or_else(|| "Not connected to Spotify. Connect via Spotify OAuth first.".to_string())?;

        let me = self.api_get("/me", &token).await?;
        let profile = UserProfile {
            id: me.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
            display_name: me
                .get("display_name")
                .or_else(|| me.get("id"))
                .and_then(Value::as_str)
                .unwrap_or("Spotify User")
                .to_string(),
            email: me.get("email").and_then(Value::as_str).unwrap_or("").to_string(),
            image: me
                .pointer("/images/0/url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            product: me
                .get("product")
                .and_then(Value::as_str)
                .unwrap_or("free")
                .to_string(),
        };

        // Liked tracks (up to 500)
        let mut liked_tracks = Vec::new();
        let mut liked_url = Some("/me/tracks?limit=50".to_string());
        for _ in 0..10 {
            let Some(next) = liked_url else { break };
            let data = self.api_get(&next, &token).await?;
            if let Some(items) = data.get("items").and_then(Value::as_array) {
                for item in items {
                    if let Some(t) = item.get("track").and_then(|v| normalize_spotify_track(v, "")) {
                        liked_tracks.push(t);
                    }
                }
            }
            liked_url = data.get("next").and_then(Value::as_str).map(|s| s.to_string());
        }

        // Playlists (up to 50)
        let mut playlists = Vec::new();
        let mut pl_url = Some("/me/playlists?limit=50".to_string());
        for _ in 0..2 {
            let Some(next) = pl_url else { break };
            let data = self.api_get(&next, &token).await?;
            if let Some(items) = data.get("items").and_then(Value::as_array) {
                for pl in items {
                    let Some(pl_id) = pl.get("id").and_then(Value::as_str) else {
                        continue;
                    };
                    if !pl_id.bytes().all(|b| b.is_ascii_alphanumeric()) {
                        continue;
                    }
                    let mut tracks = Vec::new();
                    let mut tr_url = Some(format!("/playlists/{pl_id}/tracks?limit=100"));
                    for _ in 0..3 {
                        let Some(tu) = tr_url else { break };
                        match self.api_get(&tu, &token).await {
                            Ok(td) => {
                                if let Some(t_items) = td.get("items").and_then(Value::as_array) {
                                    for ti in t_items {
                                        if let Some(t) = ti.get("track").and_then(|v| normalize_spotify_track(v, "")) {
                                            tracks.push(t);
                                        }
                                    }
                                }
                                tr_url = td.get("next").and_then(Value::as_str).map(|s| s.to_string());
                            }
                            Err(_) => break,
                        }
                    }
                    playlists.push(Playlist {
                        id: format!("sp_{pl_id}"),
                        name: pl
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or("Untitled Playlist")
                            .to_string(),
                        description: pl
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        owner: pl
                            .pointer("/owner/display_name")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        image: pl
                            .pointer("/images/0/url")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                        origin: "spotify-oauth".to_string(),
                        tracks,
                    });
                }
            }
            pl_url = data.get("next").and_then(Value::as_str).map(|s| s.to_string());
        }

        // Saved albums (optional)
        let mut albums = Vec::new();
        if let Ok(alb_data) = self.api_get("/me/albums?limit=50", &token).await {
            if let Some(items) = alb_data.get("items").and_then(Value::as_array) {
                for item in items {
                    let Some(alb) = item.get("album") else { continue };
                    let alb_id = alb.get("id").and_then(Value::as_str).unwrap_or("");
                    let cover = alb.pointer("/images/0/url").and_then(Value::as_str).unwrap_or("");
                    let alb_name = alb.get("name").and_then(Value::as_str).unwrap_or("Untitled Album");
                    let artist_str = alb
                        .get("artists")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|a| a.get("name").and_then(Value::as_str))
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .unwrap_or_default();
                    let tracks = alb
                        .pointer("/tracks/items")
                        .and_then(Value::as_array)
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|t| {
                                    let mut tr = normalize_spotify_track(t, cover)?;
                                    if tr.album.is_empty() {
                                        tr.album = alb_name.to_string();
                                    }
                                    Some(tr)
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    albums.push(SavedAlbum {
                        id: format!("alb_{alb_id}"),
                        name: alb_name.to_string(),
                        artist: artist_str,
                        image: cover.to_string(),
                        tracks,
                    });
                }
            }
        }

        Ok(Library {
            profile: Some(profile),
            liked_tracks,
            playlists,
            albums,
            last_synced_at: Some(iso_now()),
        })
    }

    pub async fn search_spotify(&self, query: &str, client_id: &str) -> Option<Vec<Track>> {
        let token = self.get_valid_access_token(client_id).await?;
        let mut u = Url::parse(&format!("{SPOTIFY_API_BASE}/search")).ok()?;
        u.query_pairs_mut()
            .append_pair("type", "track")
            .append_pair("limit", "20")
            .append_pair("q", query);
        let data = self.api_get(u.as_str(), &token).await.ok()?;
        let tracks = data
            .pointer("/tracks/items")
            .and_then(Value::as_array)?
            .iter()
            .filter_map(|t| normalize_spotify_track(t, ""))
            .collect();
        Some(tracks)
    }
}

pub fn normalize_spotify_track(raw: &Value, fallback_image: &str) -> Option<Track> {
    let title = raw
        .get("name")
        .or_else(|| raw.get("title"))
        .and_then(Value::as_str)?
        .trim();
    if title.is_empty() {
        return None;
    }

    let artist = if let Some(arr) = raw.get("artists").and_then(Value::as_array) {
        let names: Vec<&str> = arr
            .iter()
            .filter_map(|a| a.as_str().or_else(|| a.get("name").and_then(Value::as_str)))
            .collect();
        if names.is_empty() {
            "Unknown Artist".to_string()
        } else {
            names.join(", ")
        }
    } else if let Some(a) = raw.get("artist").and_then(Value::as_str) {
        let trimmed = a.trim();
        if trimmed.is_empty() {
            "Unknown Artist".to_string()
        } else {
            trimmed.to_string()
        }
    } else {
        "Unknown Artist".to_string()
    };

    let album = raw
        .get("album")
        .and_then(|a| a.as_str().or_else(|| a.get("name").and_then(Value::as_str)))
        .unwrap_or("")
        .trim()
        .to_string();

    let image = raw
        .get("image")
        .and_then(Value::as_str)
        .or_else(|| raw.pointer("/album/images/1/url").and_then(Value::as_str))
        .or_else(|| raw.pointer("/album/images/0/url").and_then(Value::as_str))
        .unwrap_or(fallback_image)
        .to_string();

    let id = raw
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("trk_{}", sha_short(&format!("{artist}::{title}::{album}"), 12)));

    let duration_ms = raw
        .get("duration_ms")
        .or_else(|| raw.get("durationMs"))
        .and_then(Value::as_u64)
        .unwrap_or(0);

    Some(Track {
        id,
        title: title.to_string(),
        artist,
        artist_id: String::new(),
        artist_image: String::new(),
        album,
        album_id: String::new(),
        duration_ms,
        image,
        spotify_uri: raw
            .get("uri")
            .or_else(|| raw.get("spotifyUri"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        preview_url: raw
            .get("preview_url")
            .or_else(|| raw.get("previewUrl"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        youtube_id: String::new(),
        source: "spotify".to_string(),
    })
}

pub fn parse_spotify_url(raw_url: &str) -> Option<(String, String)> {
    static URI_RE: OnceLock<Regex> = OnceLock::new();
    static PATH_RE: OnceLock<Regex> = OnceLock::new();

    let text = raw_url.trim();
    let uri_re = URI_RE.get_or_init(|| {
        Regex::new(r"(?i)^spotify:(playlist|album|track):([A-Za-z0-9]{10,40})$").unwrap()
    });
    if let Some(cap) = uri_re.captures(text) {
        return Some((cap[1].to_lowercase(), cap[2].to_string()));
    }

    let u = Url::parse(text).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let host = u.host_str()?.to_lowercase();
    if host != "spotify.com" && !host.ends_with(".spotify.com") {
        return None;
    }
    let path_re = PATH_RE
        .get_or_init(|| Regex::new(r"(?i)/(playlist|album|track)/([A-Za-z0-9]{10,40})").unwrap());
    let cap = path_re.captures(u.path())?;
    Some((cap[1].to_lowercase(), cap[2].to_string()))
}

pub async fn import_public_spotify_url(http: &Client, raw_url: &str) -> Result<Playlist, String> {
    if raw_url.to_lowercase().contains("open.spotify.com/collection/tracks") {
        return Err(
            "Liked Songs (/collection/tracks) is private. In Spotify Desktop open Liked Songs, press Ctrl+A then Ctrl+C, and paste the copied track links here."
                .to_string(),
        );
    }

    let (kind, id) = parse_spotify_url(raw_url).ok_or_else(|| {
        "Invalid Spotify URL. Paste a playlist, album, or track link from open.spotify.com."
            .to_string()
    })?;

    let embed_url = format!("https://open.spotify.com/embed/{kind}/{id}");
    let res = http
        .get(&embed_url)
        .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36")
        .header("Accept-Language", "en-US,en;q=0.9")
        .send()
        .await
        .map_err(|e| format!("Failed fetching Spotify embed: {e}"))?;

    if !res.status().is_success() {
        return Err(format!(
            "Could not load Spotify {kind} (HTTP {}). Make sure it is public.",
            res.status().as_u16()
        ));
    }

    let html = res.text().await.map_err(|e| format!("Failed reading Spotify embed: {e}"))?;
    static NEXT_RE: OnceLock<Regex> = OnceLock::new();
    let re = NEXT_RE.get_or_init(|| {
        Regex::new(r#"(?is)<script\s+id="__NEXT_DATA__"\s+type="application/json">(.*?)</script>"#)
            .unwrap()
    });
    let json_str = re
        .captures(&html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .ok_or_else(|| {
            "Could not parse public Spotify embed metadata. Try Exportify CSV instead.".to_string()
        })?;

    let next_data: Value =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid embed JSON: {e}"))?;
    let entity = next_data
        .pointer("/props/pageProps/state/data/entity")
        .ok_or_else(|| "Spotify returned no public tracks for this URL (it may be private).".to_string())?;

    let cover = entity
        .pointer("/visualIdentity/image/0/url")
        .or_else(|| entity.pointer("/coverArt/sources/0/url"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    let title = entity
        .get("name")
        .or_else(|| entity.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("Imported Spotify Playlist")
        .to_string();

    let subtitle = entity
        .get("subtitle")
        .and_then(Value::as_str)
        .unwrap_or("Spotify")
        .to_string();

    let mut tracks = Vec::new();
    if kind == "track" {
        let artist_str = entity
            .get("artists")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| a.get("name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| subtitle.clone());

        tracks.push(Track {
            id: entity
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_string(),
            title: title.clone(),
            artist: artist_str,
            artist_id: String::new(),
            artist_image: String::new(),
            album: entity
                .pointer("/albumOfTrack/name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            album_id: String::new(),
            duration_ms: entity.get("duration").and_then(Value::as_u64).unwrap_or(0),
            image: cover.clone(),
            spotify_uri: entity
                .get("uri")
                .and_then(Value::as_str)
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("spotify:track:{id}")),
            preview_url: entity
                .pointer("/audioPreview/url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            youtube_id: String::new(),
            source: "spotify".to_string(),
        });
    } else if let Some(list) = entity.get("trackList").and_then(Value::as_array) {
        for item in list {
            let t_title = item
                .get("title")
                .or_else(|| item.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim();
            if t_title.is_empty() {
                continue;
            }
            let uri = item.get("uri").and_then(Value::as_str).unwrap_or("");
            let t_id = item
                .get("uid")
                .and_then(Value::as_str)
                .or_else(|| uri.rsplit(':').next())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("trk_{}", sha_short(&format!("{t_title}::{uri}"), 12)));
            let t_artist = item
                .get("subtitle")
                .and_then(Value::as_str)
                .unwrap_or("Unknown Artist")
                .trim()
                .to_string();

            tracks.push(Track {
                id: t_id,
                title: t_title.to_string(),
                artist: t_artist,
                artist_id: String::new(),
                artist_image: String::new(),
                album: if kind == "album" { title.clone() } else { String::new() },
                album_id: String::new(),
                duration_ms: item.get("duration").and_then(Value::as_u64).unwrap_or(0),
                image: cover.clone(),
                spotify_uri: uri.to_string(),
                preview_url: item
                    .pointer("/audioPreview/url")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                youtube_id: String::new(),
                source: "spotify".to_string(),
            });
        }
    }

    if tracks.is_empty() {
        return Err("No playable track entries found in this Spotify URL.".to_string());
    }

    Ok(Playlist {
        id: format!("url_{kind}_{id}"),
        name: title,
        description: format!("Imported from {kind} URL"),
        owner: subtitle,
        image: cover,
        origin: "spotify-url".to_string(),
        tracks,
    })
}

pub async fn import_bulk_track_urls(http: &Client, urls: &[String]) -> Result<Vec<Track>, String> {
    let mut track_ids = Vec::new();
    let mut seen = HashSet::new();
    for raw in urls {
        if let Some((kind, id)) = parse_spotify_url(raw) {
            if kind == "track" && seen.insert(id.clone()) {
                track_ids.push(id);
            }
        }
        if track_ids.len() >= 500 {
            break;
        }
    }
    if track_ids.is_empty() {
        return Err("No valid Spotify track links found.".to_string());
    }

    let results: Vec<Option<Track>> = stream::iter(track_ids.into_iter().map(|tid| {
        let client = http.clone();
        async move {
            let u = format!("https://open.spotify.com/track/{tid}");
            import_public_spotify_url(&client, &u)
                .await
                .ok()
                .and_then(|mut pl| pl.tracks.drain(..).next())
        }
    }))
    .buffered(6)
    .collect()
    .await;

    let tracks: Vec<Track> = results.into_iter().flatten().collect();
    if tracks.is_empty() {
        return Err("Could not load metadata for any of the pasted Spotify tracks.".to_string());
    }
    Ok(tracks)
}

pub fn parse_csv_rows(text: &str) -> Vec<Vec<String>> {
    let clean = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let chars: Vec<char> = clean.chars().collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if in_quotes {
            if ch == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    field.push('"');
                    i += 1;
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
        } else if ch == ',' {
            row.push(std::mem::take(&mut field));
        } else if ch == '\r' {
            if i + 1 < chars.len() && chars[i + 1] == '\n' {
                i += 1;
            }
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else if ch == '\n' {
            row.push(std::mem::take(&mut field));
            rows.push(std::mem::take(&mut row));
        } else {
            field.push(ch);
        }
        i += 1;
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }

    rows.into_iter()
        .filter(|r| r.iter().any(|c| !c.trim().is_empty()))
        .collect()
}

pub fn import_spotify_export_file(filename: &str, content: &str) -> Result<Vec<Playlist>, String> {
    let clean_name = if filename.trim().is_empty() {
        "Imported Playlist"
    } else {
        filename
    };
    let lower_name = clean_name.to_lowercase();
    let base_name = clean_name
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(clean_name);

    let trimmed = content.strip_prefix('\u{FEFF}').unwrap_or(content).trim();
    if lower_name.ends_with(".json") || trimmed.starts_with('{') || trimmed.starts_with('[') {
        let parsed: Value =
            serde_json::from_str(trimmed).map_err(|e| format!("Invalid JSON file: {e}"))?;
        let mut playlists = Vec::new();

        if let Some(arr) = parsed.get("playlists").and_then(Value::as_array) {
            for (idx, pl) in arr.iter().enumerate() {
                let pl_name = pl
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Imported Playlist");
                let mut tracks = Vec::new();
                if let Some(items) = pl.get("items").and_then(Value::as_array) {
                    for it in items {
                        let t = it.get("track").unwrap_or(it);
                        let title = t
                            .get("trackName")
                            .or_else(|| t.get("name"))
                            .or_else(|| t.get("title"))
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim();
                        if title.is_empty() {
                            continue;
                        }
                        let artist = t
                            .get("artistName")
                            .or_else(|| t.get("artist"))
                            .and_then(Value::as_str)
                            .unwrap_or("Unknown Artist")
                            .trim();
                        let album = t
                            .get("albumName")
                            .or_else(|| t.get("album"))
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .trim();
                        let uri = t
                            .get("trackUri")
                            .or_else(|| t.get("uri"))
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        tracks.push(Track {
                            id: format!("trk_{}", sha_short(&format!("{artist}::{title}::{album}"), 12)),
                            title: title.to_string(),
                            artist: artist.to_string(),
                            album: album.to_string(),
                            duration_ms: t
                                .get("durationMs")
                                .or_else(|| t.get("duration_ms"))
                                .and_then(Value::as_u64)
                                .unwrap_or(0),
                            spotify_uri: uri.to_string(),
                            source: "spotify".to_string(),
                            ..Track::default()
                        });
                    }
                }
                if !tracks.is_empty() {
                    playlists.push(Playlist {
                        id: format!("json_{}", sha_short(&format!("{pl_name}:{idx}"), 10)),
                        name: pl_name.to_string(),
                        description: "Imported from Spotify JSON".to_string(),
                        owner: "Imported".to_string(),
                        image: String::new(),
                        origin: "spotify-json".to_string(),
                        tracks,
                    });
                }
            }
        } else if let Some(arr) = parsed.get("tracks").and_then(Value::as_array) {
            let mut tracks = Vec::new();
            for t in arr {
                let title = t
                    .get("track")
                    .or_else(|| t.get("trackName"))
                    .or_else(|| t.get("name"))
                    .or_else(|| t.get("title"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                if title.is_empty() {
                    continue;
                }
                let artist = t
                    .get("artist")
                    .or_else(|| t.get("artistName"))
                    .and_then(Value::as_str)
                    .unwrap_or("Unknown Artist")
                    .trim();
                let album = t
                    .get("album")
                    .or_else(|| t.get("albumName"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let uri = t
                    .get("uri")
                    .or_else(|| t.get("trackUri"))
                    .and_then(Value::as_str)
                    .unwrap_or("");
                tracks.push(Track {
                    id: format!("trk_{}", sha_short(&format!("{artist}::{title}::{album}"), 12)),
                    title: title.to_string(),
                    artist: artist.to_string(),
                    album: album.to_string(),
                    duration_ms: t
                        .get("durationMs")
                        .or_else(|| t.get("duration_ms"))
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                    spotify_uri: uri.to_string(),
                    source: "spotify".to_string(),
                    ..Track::default()
                });
            }
            if !tracks.is_empty() {
                playlists.push(Playlist {
                    id: format!("json_{}", sha_short(base_name, 10)),
                    name: base_name.to_string(),
                    description: "Imported from Spotify YourLibrary.json".to_string(),
                    owner: "Imported".to_string(),
                    image: String::new(),
                    origin: "spotify-json".to_string(),
                    tracks,
                });
            }
        }

        if playlists.is_empty() {
            return Err("No recognized Spotify tracks found in this JSON file.".to_string());
        }
        return Ok(playlists);
    }

    // Exportify CSV
    let rows = parse_csv_rows(content);
    if rows.len() < 2 {
        return Err("CSV file has no track rows.".to_string());
    }
    let headers: Vec<String> = rows[0].iter().map(|h| h.trim().to_lowercase()).collect();
    let find_col = |candidates: &[&str]| -> Option<usize> {
        for c in candidates {
            if let Some(idx) = headers.iter().position(|h| h == c || h.contains(c)) {
                return Some(idx);
            }
        }
        None
    };

    let col_title = find_col(&["track name", "title", "song", "track"])
        .ok_or_else(|| "CSV is missing a Track Name / Title column.".to_string())?;
    let col_artist = find_col(&["artist name(s)", "artist name", "artists", "artist"]);
    let col_album = find_col(&["album name", "album"]);
    let col_dur = find_col(&["duration (ms)", "track duration (ms)", "duration_ms", "duration"]);
    let col_uri = find_col(&["track uri", "spotify uri", "uri"]);
    let col_img = find_col(&["album image url", "image url", "image"]);

    let mut tracks = Vec::new();
    for r in rows.iter().skip(1) {
        let title = r.get(col_title).map(|s| s.trim()).unwrap_or("");
        if title.is_empty() {
            continue;
        }
        let artist = col_artist
            .and_then(|c| r.get(c))
            .map(|s| s.replace(';', ", ").trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Unknown Artist".to_string());
        let album = col_album
            .and_then(|c| r.get(c))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let dur = col_dur
            .and_then(|c| r.get(c))
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let uri = col_uri
            .and_then(|c| r.get(c))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let image = col_img
            .and_then(|c| r.get(c))
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        tracks.push(Track {
            id: format!("trk_{}", sha_short(&format!("{artist}::{title}::{album}"), 12)),
            title: title.to_string(),
            artist,
            album,
            duration_ms: dur,
            image,
            spotify_uri: uri,
            source: "spotify".to_string(),
            ..Track::default()
        });
    }

    if tracks.is_empty() {
        return Err("No valid track rows found in CSV.".to_string());
    }

    let cover = tracks
        .iter()
        .find(|t| !t.image.is_empty())
        .map(|t| t.image.clone())
        .unwrap_or_default();

    Ok(vec![Playlist {
        id: format!("csv_{}", sha_short(&format!("{base_name}:{}", tracks.len()), 10)),
        name: base_name.to_string(),
        description: format!("Imported from {clean_name}"),
        owner: "CSV Import".to_string(),
        image: cover,
        origin: "spotify-csv".to_string(),
        tracks,
    }])
}
