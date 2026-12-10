use crate::models::{
    is_valid_eq_preset, sanitize_eq_bands, History, Library, Playlist, RecentTrack, SavedAlbum,
    Settings, Track, EQ_BAND_COUNT, MAX_CROSSFADE_SEC,
};
use crate::spotify::iso_now;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const BACKUP_SCHEMA_VERSION: u32 = 1;
pub const MAX_BACKUP_PLAYLISTS: usize = 500;
pub const MAX_BACKUP_LIKED_TRACKS: usize = 5000;
pub const MAX_BACKUP_TRACKS_PER_PLAYLIST: usize = 5000;
pub const MAX_BACKUP_ALBUMS: usize = 1000;
pub const MAX_BACKUP_HISTORY: usize = 500;
pub const MAX_BACKUP_CUSTOM_CSS_LEN: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupSettings {
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub custom_css: String,
    #[serde(default)]
    pub volume: Option<f64>,
    #[serde(default)]
    pub onboarding_complete: Option<bool>,
    #[serde(default)]
    pub favorite_genres: Vec<String>,
    #[serde(default)]
    pub favorite_artists: Vec<String>,
    #[serde(default)]
    pub eq_enabled: Option<bool>,
    #[serde(default)]
    pub eq_preset: Option<String>,
    #[serde(default)]
    pub eq_bands: Option<Vec<f64>>,
    #[serde(default)]
    pub crossfade_sec: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BackupLibrary {
    #[serde(default)]
    pub liked_tracks: Vec<Track>,
    #[serde(default)]
    pub playlists: Vec<Playlist>,
    #[serde(default)]
    pub albums: Vec<SavedAlbum>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupBundle {
    pub schema_version: u32,
    #[serde(default)]
    pub exported_at: String,
    #[serde(default = "default_app_name")]
    pub app: String,
    #[serde(default)]
    pub library: BackupLibrary,
    #[serde(default)]
    pub settings: Option<BackupSettings>,
    #[serde(default)]
    pub history: Vec<RecentTrack>,
}

fn default_app_name() -> String {
    "PulsePlay".to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportMode {
    Merge,
    Replace,
}

impl Default for ImportMode {
    fn default() -> Self {
        Self::Merge
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub mode: ImportMode,
    pub liked_tracks: usize,
    pub playlists: usize,
    pub albums: usize,
    pub history: usize,
}

pub fn build_backup_bundle(library: &Library, settings: &Settings, history: &History) -> BackupBundle {
    BackupBundle {
        schema_version: BACKUP_SCHEMA_VERSION,
        exported_at: iso_now(),
        app: default_app_name(),
        library: BackupLibrary {
            liked_tracks: library.liked_tracks.clone(),
            playlists: library.playlists.clone(),
            albums: library.albums.clone(),
        },
        settings: Some(BackupSettings {
            theme: settings.theme.clone(),
            custom_css: settings.custom_css.clone(),
            volume: Some(settings.volume),
            onboarding_complete: Some(settings.onboarding_complete),
            favorite_genres: settings.favorite_genres.clone(),
            favorite_artists: settings.favorite_artists.clone(),
            eq_enabled: Some(settings.eq_enabled),
            eq_preset: Some(settings.eq_preset.clone()),
            eq_bands: Some(sanitize_eq_bands(&settings.eq_bands)),
            crossfade_sec: Some(settings.crossfade_sec.min(MAX_CROSSFADE_SEC)),
        }),
        history: history.recent_tracks.clone(),
    }
}

pub fn validate_backup_bundle(bundle: &BackupBundle) -> Result<(), String> {
    if bundle.schema_version != BACKUP_SCHEMA_VERSION {
        return Err(format!(
            "Unsupported backup schema version {} (expected {}).",
            bundle.schema_version, BACKUP_SCHEMA_VERSION
        ));
    }
    if bundle.library.liked_tracks.len() > MAX_BACKUP_LIKED_TRACKS {
        return Err("Backup exceeds maximum liked tracks limit.".to_string());
    }
    if bundle.library.playlists.len() > MAX_BACKUP_PLAYLISTS {
        return Err("Backup exceeds maximum playlists limit.".to_string());
    }
    for pl in &bundle.library.playlists {
        if pl.tracks.len() > MAX_BACKUP_TRACKS_PER_PLAYLIST {
            return Err(format!(
                "Playlist '{}' exceeds maximum track limit.",
                pl.name
            ));
        }
    }
    if bundle.library.albums.len() > MAX_BACKUP_ALBUMS {
        return Err("Backup exceeds maximum albums limit.".to_string());
    }
    if bundle.history.len() > MAX_BACKUP_HISTORY {
        return Err("Backup exceeds maximum history limit.".to_string());
    }
    if let Some(ref s) = bundle.settings {
        if s.custom_css.len() > MAX_BACKUP_CUSTOM_CSS_LEN {
            return Err("Backup customCss exceeds size limit.".to_string());
        }
        if let Some(ref preset) = s.eq_preset {
            if !preset.trim().is_empty() && !is_valid_eq_preset(preset) {
                return Err("Backup contains an invalid EQ preset.".to_string());
            }
        }
        if let Some(ref bands) = s.eq_bands {
            if bands.len() != EQ_BAND_COUNT || bands.iter().any(|v| !v.is_finite()) {
                return Err("Backup EQ bands must contain 10 finite values.".to_string());
            }
        }
        if let Some(cf) = s.crossfade_sec {
            if cf > MAX_CROSSFADE_SEC {
                return Err("Backup crossfadeSec must be between 0 and 12.".to_string());
            }
        }
    }
    Ok(())
}

fn track_dedupe_key(track: &Track) -> String {
    let id = track.id.trim();
    if !id.is_empty() {
        return format!("id:{}", id.to_ascii_lowercase());
    }
    format!(
        "meta:{}::{}",
        track.artist.trim().to_ascii_lowercase(),
        track.title.trim().to_ascii_lowercase()
    )
}

fn album_dedupe_key(album: &SavedAlbum) -> String {
    let id = album.id.trim();
    if !id.is_empty() {
        return format!("id:{}", id.to_ascii_lowercase());
    }
    format!(
        "meta:{}::{}",
        album.artist.trim().to_ascii_lowercase(),
        album.name.trim().to_ascii_lowercase()
    )
}

fn merge_track_vec(existing: &mut Vec<Track>, incoming: Vec<Track>, max_len: usize) {
    let mut seen: HashSet<String> = existing.iter().map(track_dedupe_key).collect();
    for track in incoming {
        if existing.len() >= max_len {
            break;
        }
        if track.title.trim().is_empty() && track.id.trim().is_empty() {
            continue;
        }
        let key = track_dedupe_key(&track);
        if seen.insert(key) {
            existing.push(track);
        }
    }
}

pub fn apply_backup_bundle(
    bundle: BackupBundle,
    mode: ImportMode,
    library: &mut Library,
    settings: &mut Settings,
    history: &mut History,
) -> Result<ImportSummary, String> {
    validate_backup_bundle(&bundle)?;

    match mode {
        ImportMode::Replace => {
            library.liked_tracks = bundle.library.liked_tracks;
            library.playlists = bundle.library.playlists;
            library.albums = bundle.library.albums;
            history.recent_tracks = bundle.history.into_iter().take(120).collect();
        }
        ImportMode::Merge => {
            merge_track_vec(
                &mut library.liked_tracks,
                bundle.library.liked_tracks,
                MAX_BACKUP_LIKED_TRACKS,
            );

            for pl in bundle.library.playlists {
                if let Some(existing) = library.playlists.iter_mut().find(|p| {
                    (!pl.id.trim().is_empty() && p.id == pl.id)
                        || (pl.id.trim().is_empty()
                            && !pl.name.trim().is_empty()
                            && p.name.eq_ignore_ascii_case(&pl.name))
                }) {
                    merge_track_vec(
                        &mut existing.tracks,
                        pl.tracks,
                        MAX_BACKUP_TRACKS_PER_PLAYLIST,
                    );
                    if existing.image.is_empty() && !pl.image.is_empty() {
                        existing.image = pl.image;
                    }
                } else if library.playlists.len() < MAX_BACKUP_PLAYLISTS {
                    library.playlists.push(pl);
                }
            }

            let mut seen_albums: HashSet<String> =
                library.albums.iter().map(album_dedupe_key).collect();
            for album in bundle.library.albums {
                if library.albums.len() >= MAX_BACKUP_ALBUMS {
                    break;
                }
                let key = album_dedupe_key(&album);
                if seen_albums.insert(key) {
                    library.albums.push(album);
                }
            }

            let mut seen_hist: HashSet<String> = history
                .recent_tracks
                .iter()
                .map(|r| r.id.to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect();
            for item in bundle.history {
                if history.recent_tracks.len() >= 120 {
                    break;
                }
                let key = item.id.to_ascii_lowercase();
                if key.is_empty() || seen_hist.insert(key) {
                    history.recent_tracks.push(item);
                }
            }
        }
    }

    if let Some(s) = bundle.settings {
        if !s.theme.trim().is_empty() {
            settings.theme = s.theme.trim().to_string();
        }
        if mode == ImportMode::Replace || !s.custom_css.is_empty() {
            settings.custom_css = s.custom_css;
        }
        if let Some(v) = s.volume {
            if v.is_finite() {
                settings.volume = v.clamp(0.0, 1.0);
            }
        }
        if let Some(v) = s.onboarding_complete {
            settings.onboarding_complete = v;
        }
        if !s.favorite_genres.is_empty() || mode == ImportMode::Replace {
            settings.favorite_genres = s
                .favorite_genres
                .into_iter()
                .map(|g| g.trim().to_string())
                .filter(|g| !g.is_empty())
                .take(16)
                .collect();
        }
        if !s.favorite_artists.is_empty() || mode == ImportMode::Replace {
            settings.favorite_artists = s
                .favorite_artists
                .into_iter()
                .map(|a| a.trim().to_string())
                .filter(|a| !a.is_empty())
                .take(24)
                .collect();
        }
        if let Some(v) = s.eq_enabled {
            settings.eq_enabled = v;
        }
        if let Some(p) = s.eq_preset {
            if !p.trim().is_empty() {
                settings.eq_preset = p.trim().to_ascii_lowercase();
            }
        }
        if let Some(bands) = s.eq_bands {
            settings.eq_bands = sanitize_eq_bands(&bands);
        }
        if let Some(cf) = s.crossfade_sec {
            settings.crossfade_sec = cf.min(MAX_CROSSFADE_SEC);
        }
    }

    library.last_synced_at = Some(iso_now());

    Ok(ImportSummary {
        mode,
        liked_tracks: library.liked_tracks.len(),
        playlists: library.playlists.len(),
        albums: library.albums.len(),
        history: history.recent_tracks.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(id: &str, title: &str, artist: &str) -> Track {
        Track {
            id: id.to_string(),
            title: title.to_string(),
            artist: artist.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn test_backup_export_excludes_sensitive_fields() {
        let library = Library {
            liked_tracks: vec![sample_track("dz_1", "Song A", "Artist A")],
            ..Default::default()
        };
        let settings = Settings {
            spotify_client_id: "secret-client-id-123".to_string(),
            local_music_dir: "C:\\Private\\Music".to_string(),
            theme: "cyber-rain".to_string(),
            eq_enabled: true,
            eq_preset: "bass-boost".to_string(),
            crossfade_sec: 4,
            ..Default::default()
        };
        let history = History::default();

        let bundle = build_backup_bundle(&library, &settings, &history);
        let serialized = serde_json::to_string(&bundle).expect("serialize backup");
        assert!(!serialized.contains("secret-client-id-123"));
        assert!(!serialized.contains("spotifyClientId"));
        assert!(!serialized.contains("localMusicDir"));
        assert!(!serialized.contains("Private"));
        assert_eq!(bundle.schema_version, BACKUP_SCHEMA_VERSION);
        assert_eq!(bundle.settings.as_ref().unwrap().theme, "cyber-rain");
    }

    #[test]
    fn test_backup_import_merge_and_replace_preserve_local_secrets() {
        let mut library = Library {
            liked_tracks: vec![sample_track("dz_1", "Song A", "Artist A")],
            playlists: vec![Playlist {
                id: "pl_1".to_string(),
                name: "Chill".to_string(),
                tracks: vec![sample_track("dz_1", "Song A", "Artist A")],
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut settings = Settings {
            spotify_client_id: "keep-me".to_string(),
            local_music_dir: "D:\\Music".to_string(),
            theme: "pulse-coral".to_string(),
            ..Default::default()
        };
        let mut history = History::default();

        let incoming = BackupBundle {
            schema_version: 1,
            exported_at: "2026-12-10T00:00:00Z".to_string(),
            app: "PulsePlay".to_string(),
            library: BackupLibrary {
                liked_tracks: vec![
                    sample_track("dz_1", "Song A", "Artist A"),
                    sample_track("dz_2", "Song B", "Artist B"),
                ],
                playlists: vec![
                    Playlist {
                        id: "pl_1".to_string(),
                        name: "Chill".to_string(),
                        tracks: vec![
                            sample_track("dz_1", "Song A", "Artist A"),
                            sample_track("dz_2", "Song B", "Artist B"),
                        ],
                        ..Default::default()
                    },
                    Playlist {
                        id: "pl_2".to_string(),
                        name: "Workout".to_string(),
                        tracks: vec![sample_track("dz_3", "Song C", "Artist C")],
                        ..Default::default()
                    },
                ],
                albums: vec![],
            },
            settings: Some(BackupSettings {
                theme: "solar-ember".to_string(),
                eq_enabled: Some(true),
                eq_preset: Some("vocal".to_string()),
                crossfade_sec: Some(5),
                ..Default::default()
            }),
            history: vec![],
        };

        let summary = apply_backup_bundle(
            incoming.clone(),
            ImportMode::Merge,
            &mut library,
            &mut settings,
            &mut history,
        )
        .expect("merge backup");
        assert_eq!(summary.liked_tracks, 2);
        assert_eq!(summary.playlists, 2);
        assert_eq!(library.playlists[0].tracks.len(), 2);
        assert_eq!(settings.theme, "solar-ember");
        assert_eq!(settings.spotify_client_id, "keep-me");
        assert_eq!(settings.local_music_dir, "D:\\Music");

        let replace_bundle = BackupBundle {
            schema_version: 1,
            exported_at: "2026-12-10T00:00:00Z".to_string(),
            app: "PulsePlay".to_string(),
            library: BackupLibrary {
                liked_tracks: vec![sample_track("dz_9", "Only One", "Solo")],
                playlists: vec![],
                albums: vec![],
            },
            settings: None,
            history: vec![],
        };
        let rep_summary = apply_backup_bundle(
            replace_bundle,
            ImportMode::Replace,
            &mut library,
            &mut settings,
            &mut history,
        )
        .expect("replace backup");
        assert_eq!(rep_summary.liked_tracks, 1);
        assert_eq!(rep_summary.playlists, 0);
        assert_eq!(settings.spotify_client_id, "keep-me");
    }

    #[test]
    fn test_backup_rejects_bad_schema_and_invalid_eq() {
        let mut library = Library::default();
        let mut settings = Settings::default();
        let mut history = History::default();

        let bad_ver = BackupBundle {
            schema_version: 99,
            exported_at: String::new(),
            app: "PulsePlay".to_string(),
            library: BackupLibrary::default(),
            settings: None,
            history: vec![],
        };
        assert!(apply_backup_bundle(bad_ver, ImportMode::Merge, &mut library, &mut settings, &mut history).is_err());

        let bad_cf = BackupBundle {
            schema_version: 1,
            exported_at: String::new(),
            app: "PulsePlay".to_string(),
            library: BackupLibrary::default(),
            settings: Some(BackupSettings {
                crossfade_sec: Some(20),
                ..Default::default()
            }),
            history: vec![],
        };
        assert!(apply_backup_bundle(bad_cf, ImportMode::Merge, &mut library, &mut settings, &mut history).is_err());
    }
}
