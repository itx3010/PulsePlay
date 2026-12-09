use crate::models::{
    History, Library, Playlist, RecentTrack, SearchResponse, Session, Settings, TopResult, Track,
};
use crate::server::AppState;
use crate::spotify::{
    import_bulk_track_urls, import_public_spotify_url, import_spotify_export_file, iso_now,
    parse_spotify_url,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_IMPORT_FILE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_FAVORITE_GENRES: usize = 16;
const MAX_FAVORITE_ARTISTS: usize = 24;

pub const ONBOARDING_GENRES: &[&str] = &[
    "Arab Hits",
    "Hip-Hop & Rap",
    "Late Night R&B",
    "Pop Anthems",
    "Egyptian Trap",
    "Electronic / Club",
    "Chill / Lo-Fi",
    "Levantine Pop",
    "Indie & Rock",
    "Workout Energy",
];

pub const FALLBACK_ONBOARDING_ARTISTS: &[&str] = &[
    "AL SHAMI",
    "Amr Diab",
    "Siilawy",
    "Nassif Zeytoun",
    "Marwan Pablo",
    "Cairokee",
    "Sherine",
    "The Weeknd",
    "Eminem",
    "Drake",
    "Adele",
    "Billie Eilish",
];

fn now_unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

pub fn load_library(state: &Arc<AppState>) -> Library {
    state.store.read("library.json")
}

pub fn load_settings(state: &Arc<AppState>) -> Settings {
    state.store.read("settings.json")
}

pub fn load_history(state: &Arc<AppState>) -> History {
    state.store.read("history.json")
}

pub fn is_spotify_connected(state: &Arc<AppState>) -> bool {
    let session: Session = state.store.read("session.json");
    !session.access_token.is_empty()
}

fn merge_imported_playlists(library: &mut Library, incoming: Vec<Playlist>) {
    for pl in incoming {
        if let Some(existing) = library.playlists.iter_mut().find(|p| p.id == pl.id) {
            *existing = pl;
        } else {
            library.playlists.insert(0, pl);
        }
    }
    library.last_synced_at = Some(iso_now());
}

pub fn normalize_file_path_input(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        return trimmed[1..trimmed.len() - 1].trim().to_string();
    }
    trimmed.to_string()
}

pub fn extract_spotify_track_urls(raw: &str) -> Vec<String> {
    let mut urls = Vec::new();
    let mut seen = HashSet::new();
    for token in raw.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
        let cleaned = token.trim_matches(|c: char| {
            matches!(c, '"' | '\'' | '<' | '>' | '(' | ')' | '[' | ']')
        });
        if cleaned.is_empty() {
            continue;
        }
        if let Some((kind, id)) = parse_spotify_url(cleaned) {
            if kind == "track" && seen.insert(id) {
                urls.push(cleaned.to_string());
            }
        }
    }
    urls
}

pub async fn import_spotify_url(
    state: &Arc<AppState>,
    raw_url: &str,
) -> Result<(Playlist, Library), String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err("Paste a public Spotify playlist, album, or track link first.".to_string());
    }
    let playlist = import_public_spotify_url(&state.http, trimmed).await?;
    let _guard = state.store_lock.lock().await;
    let mut library: Library = state.store.read_strict("library.json")?;
    merge_imported_playlists(&mut library, vec![playlist.clone()]);
    state.store.write("library.json", &library)?;
    Ok((playlist, library))
}

pub async fn import_spotify_bulk_tracks(
    state: &Arc<AppState>,
    raw_text: &str,
) -> Result<(usize, usize, Library), String> {
    let urls = extract_spotify_track_urls(raw_text);
    if urls.is_empty() {
        return Err(
            "No valid Spotify track links found. Copy tracks in Spotify Desktop (Ctrl+A, Ctrl+C) and paste them here."
                .to_string(),
        );
    }
    let tracks = import_bulk_track_urls(&state.http, &urls).await?;
    let _guard = state.store_lock.lock().await;
    let mut library: Library = state.store.read_strict("library.json")?;
    let existing_ids: HashSet<String> = library.liked_tracks.iter().map(|t| t.id.clone()).collect();
    let imported_count = tracks.len();
    let mut added: Vec<Track> = tracks
        .into_iter()
        .filter(|t| !existing_ids.contains(&t.id))
        .collect();
    let added_count = added.len();
    added.extend(library.liked_tracks);
    library.liked_tracks = added;
    library.last_synced_at = Some(iso_now());
    state.store.write("library.json", &library)?;
    Ok((imported_count, added_count, library))
}

pub async fn import_spotify_file_path(
    state: &Arc<AppState>,
    raw_path: &str,
) -> Result<(Vec<Playlist>, Library), String> {
    let clean_path = normalize_file_path_input(raw_path);
    if clean_path.is_empty() {
        return Err("Enter the path to an Exportify .csv or Spotify .json file.".to_string());
    }
    let path = PathBuf::from(&clean_path);
    let read_result = tokio::task::spawn_blocking(move || -> Result<(String, String), String> {
        let meta = std::fs::metadata(&path)
            .map_err(|_| format!("File not found: {}", path.display()))?;
        if !meta.is_file() {
            return Err("Path must point to a .csv or .json file, not a folder.".to_string());
        }
        if meta.len() > MAX_IMPORT_FILE_BYTES {
            return Err("Export file exceeds the 16 MB limit.".to_string());
        }
        let content = std::fs::read_to_string(&path)
            .map_err(|e| format!("Could not read export file as UTF-8 text: {e}"))?;
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("Imported.csv")
            .to_string();
        Ok((filename, content))
    })
    .await
    .map_err(|e| format!("Failed reading file: {e}"))??;

    let (filename, content) = read_result;
    let playlists = import_spotify_export_file(&filename, &content)?;
    let _guard = state.store_lock.lock().await;
    let mut library: Library = state.store.read_strict("library.json")?;
    merge_imported_playlists(&mut library, playlists.clone());
    state.store.write("library.json", &library)?;
    Ok((playlists, library))
}

pub async fn save_spotify_client_id(
    state: &Arc<AppState>,
    client_id: &str,
) -> Result<Settings, String> {
    let clean = client_id.trim().to_string();
    let _guard = state.store_lock.lock().await;
    let mut settings: Settings = state.store.read_strict("settings.json")?;
    settings.spotify_client_id = clean;
    state.store.write("settings.json", &settings)?;
    Ok(settings)
}

pub async fn start_spotify_oauth(
    state: &Arc<AppState>,
    client_id: &str,
) -> Result<(Settings, String), String> {
    let settings = {
        let _guard = state.store_lock.lock().await;
        let mut settings: Settings = state.store.read_strict("settings.json")?;
        let requested = client_id.trim();
        let cid = if !requested.is_empty() {
            requested.to_string()
        } else {
            settings.spotify_client_id.trim().to_string()
        };
        if cid.is_empty() {
            return Err("Enter your Spotify Client ID first.".to_string());
        }
        if cid != settings.spotify_client_id {
            settings.spotify_client_id = cid;
            state.store.write("settings.json", &settings)?;
        }
        settings
    };
    let auth_url = state
        .spotify
        .create_auth_url(&settings.spotify_client_id)?;
    Ok((settings, auth_url))
}

pub async fn sync_spotify_account(state: &Arc<AppState>) -> Result<Library, String> {
    let settings = load_settings(state);
    let mut synced = state
        .spotify
        .sync_account(&settings.spotify_client_id)
        .await?;
    let _guard = state.store_lock.lock().await;
    let existing: Library = state.store.read_strict("library.json")?;
    let manual: Vec<Playlist> = existing
        .playlists
        .into_iter()
        .filter(|p| p.origin != "spotify-oauth")
        .collect();
    synced.playlists.extend(manual);
    state.store.write("library.json", &synced)?;
    Ok(synced)
}

pub async fn disconnect_spotify(state: &Arc<AppState>) -> Result<(), String> {
    let _guard = state.store_lock.lock().await;
    state.store.write("session.json", &Session::default())
}

pub async fn save_minimize_to_tray(
    state: &Arc<AppState>,
    enabled: bool,
) -> Result<Settings, String> {
    let _guard = state.store_lock.lock().await;
    let mut settings: Settings = state.store.read_strict("settings.json")?;
    settings.minimize_to_tray = enabled;
    state.store.write("settings.json", &settings)?;
    state.minimize_to_tray.store(enabled, Ordering::Relaxed);
    Ok(settings)
}

pub fn filter_tracks(tracks: &[Track], query: &str) -> Vec<Track> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|t| t.to_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    if tokens.is_empty() {
        return tracks.to_vec();
    }
    tracks
        .iter()
        .filter(|track| {
            let haystack = format!(
                "{} {} {}",
                track.title.to_lowercase(),
                track.artist.to_lowercase(),
                track.album.to_lowercase()
            );
            tokens.iter().all(|tok| haystack.contains(tok))
        })
        .cloned()
        .collect()
}

pub fn move_queue_item(
    queue: &mut Vec<Track>,
    queue_index: &mut Option<usize>,
    from: usize,
    to: usize,
) -> bool {
    if from >= queue.len() || to >= queue.len() || from == to {
        return false;
    }
    let item = queue.remove(from);
    queue.insert(to, item);
    if let Some(cur) = *queue_index {
        *queue_index = Some(if cur == from {
            to
        } else if from < to && cur > from && cur <= to {
            cur - 1
        } else if to < from && cur >= to && cur < from {
            cur + 1
        } else {
            cur
        });
    }
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueRemoveOutcome {
    NoOp,
    KeepPlaying,
    PlayCurrent,
    StopPlayback,
}

pub fn remove_queue_item(
    queue: &mut Vec<Track>,
    queue_index: &mut Option<usize>,
    idx: usize,
) -> QueueRemoveOutcome {
    if idx >= queue.len() {
        return QueueRemoveOutcome::NoOp;
    }
    queue.remove(idx);
    if queue.is_empty() {
        *queue_index = None;
        return QueueRemoveOutcome::StopPlayback;
    }
    match *queue_index {
        Some(cur) if cur == idx => {
            if idx < queue.len() {
                QueueRemoveOutcome::PlayCurrent
            } else {
                *queue_index = None;
                QueueRemoveOutcome::StopPlayback
            }
        }
        Some(cur) if idx < cur => {
            *queue_index = Some(cur - 1);
            QueueRemoveOutcome::KeepPlaying
        }
        _ => QueueRemoveOutcome::KeepPlaying,
    }
}

pub async fn toggle_liked_track(
    state: &Arc<AppState>,
    track: Track,
) -> Result<(bool, Library), String> {
    if track.id.is_empty() || track.title.is_empty() {
        return Err("Invalid track payload.".to_string());
    }
    let _guard = state.store_lock.lock().await;
    let mut library: Library = state.store.read_strict("library.json")?;
    let liked = if let Some(idx) = library.liked_tracks.iter().position(|t| t.id == track.id) {
        library.liked_tracks.remove(idx);
        false
    } else {
        library.liked_tracks.insert(0, track);
        true
    };
    state.store.write("library.json", &library)?;
    Ok((liked, library))
}

pub async fn create_playlist(
    state: &Arc<AppState>,
    raw_name: &str,
    raw_description: &str,
    initial_track: Option<Track>,
) -> Result<(bool, bool, Playlist, Library), String> {
    let name = raw_name.trim().to_string();
    if name.is_empty() {
        return Err("Playlist name is required.".to_string());
    }
    let _guard = state.store_lock.lock().await;
    let mut library: Library = state.store.read_strict("library.json")?;

    if let Some(track) = initial_track.clone() {
        let lower = name.to_lowercase();
        if let Some(existing) = library
            .playlists
            .iter_mut()
            .find(|p| p.name.trim().to_lowercase() == lower)
        {
            let mut added = false;
            if !track.id.is_empty() && !existing.tracks.iter().any(|t| t.id == track.id) {
                if existing.image.is_empty() && !track.image.is_empty() {
                    existing.image = track.image.clone();
                }
                existing.tracks.insert(0, track);
                added = true;
            }
            let pl_clone = existing.clone();
            state.store.write("library.json", &library)?;
            return Ok((false, added, pl_clone, library));
        }
    }

    let mut tracks = Vec::new();
    let mut image = String::new();
    if let Some(track) = initial_track {
        if !track.image.is_empty() {
            image = track.image.clone();
        }
        tracks.push(track);
    }

    let playlist = Playlist {
        id: format!("pl_custom_{}_{}", now_unix_ms(), library.playlists.len()),
        name,
        description: raw_description.trim().to_string(),
        owner: "PulsePlay".to_string(),
        image,
        origin: "custom".to_string(),
        tracks,
    };
    let has_track = !playlist.tracks.is_empty();
    library.playlists.insert(0, playlist.clone());
    state.store.write("library.json", &library)?;
    Ok((true, has_track, playlist, library))
}

pub async fn add_track_to_playlist(
    state: &Arc<AppState>,
    playlist_id: &str,
    mut track: Track,
) -> Result<(bool, Playlist, Library), String> {
    if playlist_id.trim().is_empty() {
        return Err("playlistId is required.".to_string());
    }
    if track.title.trim().is_empty() {
        return Err("Track title is required.".to_string());
    }
    let _guard = state.store_lock.lock().await;
    let mut library: Library = state.store.read_strict("library.json")?;
    let Some(pl) = library.playlists.iter_mut().find(|p| p.id == playlist_id) else {
        return Err("Playlist not found.".to_string());
    };
    if track.id.trim().is_empty() {
        track.id = format!("tr_{}", now_unix_ms());
    }
    let already = pl.tracks.iter().any(|t| t.id == track.id);
    if !already {
        if pl.image.is_empty() && !track.image.is_empty() {
            pl.image = track.image.clone();
        }
        pl.tracks.insert(0, track);
    }
    let pl_clone = pl.clone();
    state.store.write("library.json", &library)?;
    Ok((!already, pl_clone, library))
}

pub async fn remove_track_from_playlist(
    state: &Arc<AppState>,
    playlist_id: &str,
    track_id: &str,
) -> Result<(Playlist, Library), String> {
    let _guard = state.store_lock.lock().await;
    let mut library: Library = state.store.read_strict("library.json")?;
    let Some(pl) = library.playlists.iter_mut().find(|p| p.id == playlist_id) else {
        return Err("Playlist not found.".to_string());
    };
    pl.tracks.retain(|t| t.id != track_id);
    let pl_clone = pl.clone();
    state.store.write("library.json", &library)?;
    Ok((pl_clone, library))
}

pub async fn update_playlist_details(
    state: &Arc<AppState>,
    playlist_id: &str,
    raw_name: &str,
    raw_description: &str,
) -> Result<(Playlist, Library), String> {
    let name = raw_name.trim().to_string();
    if name.is_empty() {
        return Err("Playlist name is required.".to_string());
    }
    let _guard = state.store_lock.lock().await;
    let mut library: Library = state.store.read_strict("library.json")?;
    let Some(pl) = library.playlists.iter_mut().find(|p| p.id == playlist_id) else {
        return Err("Playlist not found.".to_string());
    };
    pl.name = name;
    pl.description = raw_description.trim().to_string();
    let pl_clone = pl.clone();
    state.store.write("library.json", &library)?;
    Ok((pl_clone, library))
}

pub async fn delete_playlist(
    state: &Arc<AppState>,
    playlist_id: &str,
) -> Result<Library, String> {
    let _guard = state.store_lock.lock().await;
    let mut library: Library = state.store.read_strict("library.json")?;
    library.playlists.retain(|p| p.id != playlist_id);
    state.store.write("library.json", &library)?;
    Ok(library)
}

pub async fn record_history(state: &Arc<AppState>, track: Track) -> Result<History, String> {
    if track.title.is_empty() || track.artist.is_empty() {
        return Ok(load_history(state));
    }
    let _guard = state.store_lock.lock().await;
    let mut history: History = state.store.read_strict("history.json")?;
    history.recent_tracks.retain(|t| t.id != track.id);
    history.recent_tracks.insert(
        0,
        RecentTrack {
            id: track.id,
            title: track.title,
            artist: track.artist,
            artist_id: track.artist_id,
            album: track.album,
            duration_ms: track.duration_ms,
            image: track.image,
            youtube_id: track.youtube_id,
            source: track.source,
            played_at: iso_now(),
        },
    );
    history.recent_tracks.truncate(80);
    state.store.write("history.json", &history)?;
    Ok(history)
}

pub async fn clear_history(state: &Arc<AppState>) -> Result<History, String> {
    let _guard = state.store_lock.lock().await;
    let empty = History::default();
    state.store.write("history.json", &empty)?;
    Ok(empty)
}

fn sanitize_taste_list(raw: Vec<String>, limit: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in raw {
        let clean = item.trim().to_string();
        if clean.is_empty() {
            continue;
        }
        let key = clean.to_lowercase();
        if seen.insert(key) {
            out.push(clean);
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

pub async fn save_taste_preferences(
    state: &Arc<AppState>,
    genres: Vec<String>,
    artists: Vec<String>,
    onboarding_complete: bool,
) -> Result<Settings, String> {
    let clean_genres = sanitize_taste_list(genres, MAX_FAVORITE_GENRES);
    let clean_artists = sanitize_taste_list(artists, MAX_FAVORITE_ARTISTS);
    let _guard = state.store_lock.lock().await;
    let mut settings: Settings = state.store.read_strict("settings.json")?;
    settings.favorite_genres = clean_genres;
    settings.favorite_artists = clean_artists;
    settings.onboarding_complete = onboarding_complete;
    state.store.write("settings.json", &settings)?;
    Ok(settings)
}

pub async fn mark_onboarding_complete(state: &Arc<AppState>) -> Result<Settings, String> {
    let _guard = state.store_lock.lock().await;
    let mut settings: Settings = state.store.read_strict("settings.json")?;
    settings.onboarding_complete = true;
    state.store.write("settings.json", &settings)?;
    Ok(settings)
}

pub async fn save_theme(state: &Arc<AppState>, theme_id: &str) -> Result<Settings, String> {
    let _guard = state.store_lock.lock().await;
    let mut settings: Settings = state.store.read_strict("settings.json")?;
    settings.theme = theme_id.trim().to_string();
    state.store.write("settings.json", &settings)?;
    Ok(settings)
}

pub async fn save_volume(state: &Arc<AppState>, volume: f64) -> Result<Settings, String> {
    let _guard = state.store_lock.lock().await;
    let mut settings: Settings = state.store.read_strict("settings.json")?;
    settings.volume = volume.clamp(0.0, 1.0);
    state.store.write("settings.json", &settings)?;
    Ok(settings)
}

pub async fn save_local_music_dir(
    state: &Arc<AppState>,
    dir: &str,
) -> Result<(Settings, usize), String> {
    let clean = dir.trim().to_string();
    let _guard = state.store_lock.lock().await;
    let mut settings: Settings = state.store.read_strict("settings.json")?;
    settings.local_music_dir = clean.clone();
    state.store.write("settings.json", &settings)?;
    let count = state.audio.index_local_folder(&clean);
    Ok((settings, count))
}

pub async fn search_all(state: &Arc<AppState>, query: &str) -> Result<SearchResponse, String> {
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

    if let Ok(cat) = state.catalog.search_catalog(q).await {
        if !cat.tracks.is_empty() || !cat.artists.is_empty() || !cat.albums.is_empty() {
            return Ok(cat);
        }
    }

    let settings = load_settings(state);
    if let Some(sp_tracks) = state
        .spotify
        .search_spotify(q, &settings.spotify_client_id)
        .await
    {
        if !sp_tracks.is_empty() {
            let top = serde_json::to_value(&sp_tracks[0]).ok().map(|item| TopResult {
                kind: "track".to_string(),
                item,
            });
            return Ok(SearchResponse {
                source: "spotify".to_string(),
                top_result: top,
                tracks: sp_tracks,
                artists: Vec::new(),
                albums: Vec::new(),
            });
        }
    }

    let yt_tracks = state.audio.search_tracks_yt_dlp(q, 12).await?;
    let top = yt_tracks
        .first()
        .and_then(|t| serde_json::to_value(t).ok())
        .map(|item| TopResult {
            kind: "track".to_string(),
            item,
        });
    Ok(SearchResponse {
        source: "youtube".to_string(),
        top_result: top,
        tracks: yt_tracks,
        artists: Vec::new(),
        albums: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(id: &str, title: &str) -> Track {
        Track {
            id: id.to_string(),
            title: title.to_string(),
            artist: "Test Artist".to_string(),
            album: "Test Album".to_string(),
            image: "https://cdn-images.dzcdn.net/images/cover/abc/250x250-000000-80-0-0.jpg"
                .to_string(),
            duration_ms: 180_000,
            ..Track::default()
        }
    }

    fn temp_root(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pulseplay_test_{}_{}_{}",
            tag,
            std::process::id(),
            now_unix_ms()
        ));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    #[tokio::test]
    async fn test_playlist_crud_and_liked_toggle() {
        let root = temp_root("lib_ops");
        let state = AppState::new(&root, 43899).expect("AppState init");
        let t1 = sample_track("tr_1", "First Song");
        let t2 = sample_track("tr_2", "Second Song");

        let (liked, lib) = toggle_liked_track(&state, t1.clone()).await.expect("like");
        assert!(liked);
        assert_eq!(lib.liked_tracks.len(), 1);

        let (liked_again, lib) = toggle_liked_track(&state, t1.clone())
            .await
            .expect("unlike");
        assert!(!liked_again);
        assert!(lib.liked_tracks.is_empty());

        let (created, added, pl, _) =
            create_playlist(&state, "Road Trip", "Night drive", Some(t1.clone()))
                .await
                .expect("create");
        assert!(created);
        assert!(added);
        assert_eq!(pl.tracks.len(), 1);

        let (created_dup, added_dup, pl_dup, _) =
            create_playlist(&state, "road trip", "", Some(t2.clone()))
                .await
                .expect("merge existing");
        assert!(!created_dup);
        assert!(added_dup);
        assert_eq!(pl_dup.tracks[0].id, "tr_2");
        assert_eq!(pl_dup.tracks.len(), 2);

        let (pl_after_rm, _) = remove_track_from_playlist(&state, &pl.id, "tr_1")
            .await
            .expect("remove track");
        assert_eq!(pl_after_rm.tracks.len(), 1);

        let lib_after_del = delete_playlist(&state, &pl.id)
            .await
            .expect("delete playlist");
        assert!(lib_after_del.playlists.is_empty());

        let settings = save_theme(&state, "cyber-rain").await.expect("save theme");
        assert_eq!(settings.theme, "cyber-rain");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_extract_spotify_track_urls_and_path_normalization() {
        let raw = r#"
            https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT?si=abc,
            "spotify:track:7qiZfU4dY1lWllzX7mPBI3"
            https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M
            https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT
            not-a-url
        "#;
        let urls = extract_spotify_track_urls(raw);
        assert_eq!(urls.len(), 2);
        assert!(urls[0].contains("4cOdK2wGLETKBW3PvgPWqT"));
        assert_eq!(urls[1], "spotify:track:7qiZfU4dY1lWllzX7mPBI3");

        assert_eq!(
            normalize_file_path_input(r#"  "C:\Users\test\playlist.csv"  "#),
            r"C:\Users\test\playlist.csv"
        );
        assert_eq!(
            normalize_file_path_input("'D:\\exports\\YourLibrary.json'"),
            r"D:\exports\YourLibrary.json"
        );
    }

    #[tokio::test]
    async fn test_spotify_file_import_and_oauth_helpers() {
        let root = temp_root("spotify_ops");
        let state = AppState::new(&root, 43898).expect("AppState init");

        let missing = import_spotify_file_path(&state, &root.join("missing.csv").to_string_lossy()).await;
        assert!(missing.is_err());

        let dir_err = import_spotify_file_path(&state, &root.to_string_lossy()).await;
        assert!(dir_err.is_err());

        let csv_path = root.join("Night_Drive.csv");
        let csv_body = "Track Name,Artist Name(s),Album Name,Duration (ms),Track URI\nMidnight City,M83,Hurry Up,243000,spotify:track:1eyzqe2QqGZUmfcPZtrIyt\nStarboy,The Weeknd;Daft Punk,Starboy,230000,spotify:track:7MXVkk9YMctZqd1Srtv4MB\n";
        std::fs::write(&csv_path, csv_body).expect("write csv");

        let quoted_csv = format!("\"{}\"", csv_path.display());
        let (imported_csv, lib_csv) = import_spotify_file_path(&state, &quoted_csv)
            .await
            .expect("import csv");
        assert_eq!(imported_csv.len(), 1);
        assert_eq!(imported_csv[0].tracks.len(), 2);
        assert_eq!(lib_csv.playlists.len(), 1);

        let json_path = root.join("Playlist1.json");
        let json_body = r#"{"playlists":[{"name":"GDPR Mix","items":[{"track":{"trackName":"Get Lucky","artistName":"Daft Punk","albumName":"RAM"}}]}]}"#;
        std::fs::write(&json_path, json_body).expect("write json");

        let (imported_json, lib_json) =
            import_spotify_file_path(&state, &json_path.to_string_lossy())
                .await
                .expect("import json");
        assert_eq!(imported_json.len(), 1);
        assert_eq!(imported_json[0].name, "GDPR Mix");
        assert_eq!(lib_json.playlists.len(), 2);

        let empty_oauth = start_spotify_oauth(&state, "   ").await;
        assert!(empty_oauth.is_err());

        let (settings, auth_url) = start_spotify_oauth(&state, "demo_client_123")
            .await
            .expect("start oauth");
        assert_eq!(settings.spotify_client_id, "demo_client_123");
        assert!(auth_url.starts_with("https://accounts.spotify.com/authorize?"));
        assert!(auth_url.contains("client_id=demo_client_123"));
        assert!(!is_spotify_connected(&state));

        let updated_tray = save_minimize_to_tray(&state, false).await.expect("tray off");
        assert!(!updated_tray.minimize_to_tray);
        assert!(!state.minimize_to_tray.load(Ordering::Relaxed));

        disconnect_spotify(&state).await.expect("disconnect");
        assert!(!is_spotify_connected(&state));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn test_filter_tracks_and_queue_reorder_and_remove() {
        let mut t1 = sample_track("1", "Get Lucky");
        t1.artist = "Daft Punk".to_string();
        t1.album = "Random Access Memories".to_string();
        let mut t2 = sample_track("2", "Midnight City");
        t2.artist = "M83".to_string();
        t2.album = "Hurry Up".to_string();
        let mut t3 = sample_track("3", "Instant Crush");
        t3.artist = "Daft Punk".to_string();
        t3.album = "Random Access Memories".to_string();

        let tracks = vec![t1.clone(), t2.clone(), t3.clone()];
        assert_eq!(filter_tracks(&tracks, "").len(), 3);
        assert_eq!(filter_tracks(&tracks, "daft").len(), 2);
        assert_eq!(filter_tracks(&tracks, "daft lucky").len(), 1);
        assert_eq!(filter_tracks(&tracks, "hurry").len(), 1);
        assert!(filter_tracks(&tracks, "nonexistent").is_empty());

        let mut queue = tracks.clone();
        let mut qidx = Some(1);
        assert!(move_queue_item(&mut queue, &mut qidx, 1, 0));
        assert_eq!(queue[0].id, "2");
        assert_eq!(qidx, Some(0));

        assert!(move_queue_item(&mut queue, &mut qidx, 2, 0));
        assert_eq!(queue[0].id, "3");
        assert_eq!(qidx, Some(1));

        assert!(!move_queue_item(&mut queue, &mut qidx, 0, 0));
        assert!(!move_queue_item(&mut queue, &mut qidx, 0, 99));

        assert_eq!(
            remove_queue_item(&mut queue, &mut qidx, 0),
            QueueRemoveOutcome::KeepPlaying
        );
        assert_eq!(qidx, Some(0));
        assert_eq!(queue[0].id, "2");

        assert_eq!(
            remove_queue_item(&mut queue, &mut qidx, 0),
            QueueRemoveOutcome::PlayCurrent
        );
        assert_eq!(qidx, Some(0));
        assert_eq!(queue[0].id, "1");

        assert_eq!(
            remove_queue_item(&mut queue, &mut qidx, 0),
            QueueRemoveOutcome::StopPlayback
        );
        assert_eq!(qidx, None);
        assert!(queue.is_empty());
    }

    #[tokio::test]
    async fn test_playlist_edit_history_and_taste_preferences() {
        let root = temp_root("phase3_ops");
        let state = AppState::new(&root, 43897).expect("AppState init");
        let t1 = sample_track("tr_h1", "Midnight City");
        let t2 = sample_track("tr_h2", "Starboy");

        let (_, _, pl, _) = create_playlist(&state, "Original", "Old desc", Some(t1.clone()))
            .await
            .expect("create playlist");

        assert!(update_playlist_details(&state, &pl.id, "   ", "desc")
            .await
            .is_err());
        assert!(update_playlist_details(&state, "unknown_pl", "New", "desc")
            .await
            .is_err());

        let (updated, lib) =
            update_playlist_details(&state, &pl.id, "  Night Drive  ", "  Synthwave  ")
                .await
                .expect("update details");
        assert_eq!(updated.name, "Night Drive");
        assert_eq!(updated.description, "Synthwave");
        assert_eq!(lib.playlists[0].name, "Night Drive");
        assert_eq!(lib.playlists[0].description, "Synthwave");

        let hist1 = record_history(&state, t1.clone()).await.expect("hist 1");
        assert_eq!(hist1.recent_tracks.len(), 1);
        assert_eq!(hist1.recent_tracks[0].album, "Test Album");
        assert_eq!(hist1.recent_tracks[0].duration_ms, 180_000);
        assert_eq!(hist1.recent_tracks[0].to_track().title, "Midnight City");

        let hist2 = record_history(&state, t2.clone()).await.expect("hist 2");
        assert_eq!(hist2.recent_tracks.len(), 2);
        assert_eq!(hist2.recent_tracks[0].id, "tr_h2");

        let hist3 = record_history(&state, t1.clone()).await.expect("hist dedup");
        assert_eq!(hist3.recent_tracks.len(), 2);
        assert_eq!(hist3.recent_tracks[0].id, "tr_h1");

        let cleared = clear_history(&state).await.expect("clear history");
        assert!(cleared.recent_tracks.is_empty());

        let settings = save_taste_preferences(
            &state,
            vec![
                " Arab Hits ".to_string(),
                "arab hits".to_string(),
                "".to_string(),
                "Electronic / Club".to_string(),
            ],
            vec![
                "Amr Diab".to_string(),
                "amr diab".to_string(),
                "The Weeknd".to_string(),
            ],
            true,
        )
        .await
        .expect("save taste");
        assert!(settings.onboarding_complete);
        assert_eq!(settings.favorite_genres, vec!["Arab Hits", "Electronic / Club"]);
        assert_eq!(settings.favorite_artists, vec!["Amr Diab", "The Weeknd"]);

        let _ = std::fs::remove_dir_all(&root);
    }
}
