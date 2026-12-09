use crate::models::{History, Library, Playlist, RecentTrack, SearchResponse, Settings, TopResult, Track};
use crate::server::AppState;
use crate::spotify::iso_now;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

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

pub async fn record_history(state: &Arc<AppState>, track: Track) -> Result<(), String> {
    if track.title.is_empty() || track.artist.is_empty() {
        return Ok(());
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
            image: track.image,
            played_at: iso_now(),
        },
    );
    history.recent_tracks.truncate(80);
    state.store.write("history.json", &history)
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
}
