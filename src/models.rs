use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct UserProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub product: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub artist_id: String,
    #[serde(default)]
    pub artist_image: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub album_id: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub spotify_uri: String,
    #[serde(default)]
    pub preview_url: String,
    #[serde(default)]
    pub youtube_id: String,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SavedAlbum {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    #[serde(default)]
    pub profile: Option<UserProfile>,
    #[serde(default)]
    pub liked_tracks: Vec<Track>,
    #[serde(default)]
    pub playlists: Vec<Playlist>,
    #[serde(default)]
    pub albums: Vec<SavedAlbum>,
    #[serde(default)]
    pub last_synced_at: Option<String>,
}

pub const EQ_BAND_COUNT: usize = 10;
pub const EQ_MIN_DB: f64 = -12.0;
pub const EQ_MAX_DB: f64 = 12.0;
pub const MAX_CROSSFADE_SEC: u8 = 12;
pub const ALLOWED_EQ_PRESETS: &[&str] = &[
    "flat",
    "bass-boost",
    "vocal",
    "electronic",
    "acoustic",
    "late-night",
    "custom",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub spotify_client_id: String,
    #[serde(default)]
    pub local_music_dir: String,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default)]
    pub custom_css: String,
    #[serde(default = "default_volume")]
    pub volume: f64,
    #[serde(default)]
    pub onboarding_complete: bool,
    #[serde(default)]
    pub favorite_genres: Vec<String>,
    #[serde(default)]
    pub favorite_artists: Vec<String>,
    #[serde(default = "default_true")]
    pub minimize_to_tray: bool,
    #[serde(default)]
    pub eq_enabled: bool,
    #[serde(default = "default_eq_preset")]
    pub eq_preset: String,
    #[serde(default = "default_eq_bands")]
    pub eq_bands: Vec<f64>,
    #[serde(default)]
    pub crossfade_sec: u8,
    #[serde(default = "default_true")]
    pub discord_rpc_enabled: bool,
    #[serde(default)]
    pub discord_client_id: String,
    #[serde(default = "default_true")]
    pub autoplay_enabled: bool,
    #[serde(default = "default_true")]
    pub sponsorblock_enabled: bool,
    #[serde(default)]
    pub loudness_norm_enabled: bool,
}

fn default_true() -> bool {
    true
}

fn default_theme() -> String {
    "pulse-coral".to_string()
}

fn default_volume() -> f64 {
    0.85
}

fn default_eq_preset() -> String {
    "flat".to_string()
}

pub fn default_eq_bands() -> Vec<f64> {
    vec![0.0; EQ_BAND_COUNT]
}

pub fn is_valid_eq_preset(raw: &str) -> bool {
    let trimmed = raw.trim().to_ascii_lowercase();
    ALLOWED_EQ_PRESETS.iter().any(|p| *p == trimmed)
}

pub fn sanitize_eq_bands(bands: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(EQ_BAND_COUNT);
    for i in 0..EQ_BAND_COUNT {
        let val = bands.get(i).copied().unwrap_or(0.0);
        let clamped = if val.is_finite() {
            (val.clamp(EQ_MIN_DB, EQ_MAX_DB) * 10.0).round() / 10.0
        } else {
            0.0
        };
        out.push(clamped);
    }
    out
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            spotify_client_id: String::new(),
            local_music_dir: String::new(),
            theme: default_theme(),
            custom_css: String::new(),
            volume: default_volume(),
            onboarding_complete: false,
            favorite_genres: Vec::new(),
            favorite_artists: Vec::new(),
            minimize_to_tray: true,
            eq_enabled: false,
            eq_preset: default_eq_preset(),
            eq_bands: default_eq_bands(),
            crossfade_sec: 0,
            discord_rpc_enabled: true,
            discord_client_id: String::new(),
            autoplay_enabled: true,
            sponsorblock_enabled: true,
            loudness_norm_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    #[serde(default)]
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub expires_at: u64,
    #[serde(default)]
    pub scope: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RecentTrack {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub artist_id: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub youtube_id: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub played_at: String,
}

impl RecentTrack {
    pub fn to_track(&self) -> Track {
        Track {
            id: self.id.clone(),
            title: self.title.clone(),
            artist: self.artist.clone(),
            artist_id: self.artist_id.clone(),
            album: self.album.clone(),
            duration_ms: self.duration_ms,
            image: self.image.clone(),
            youtube_id: self.youtube_id.clone(),
            source: self.source.clone(),
            ..Track::default()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct History {
    #[serde(default)]
    pub recent_tracks: Vec<RecentTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Artist {
    pub id: String,
    pub name: String,
    pub image: String,
    pub fans: u64,
    pub album_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub image: String,
    pub release_date: String,
    pub track_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ArtistProfile {
    pub id: String,
    pub name: String,
    pub image: String,
    pub fans: u64,
    pub album_count: u64,
    pub top_tracks: Vec<Track>,
    pub albums: Vec<AlbumSummary>,
    pub related_artists: Vec<Artist>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AlbumDetails {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub artist_id: String,
    pub image: String,
    pub release_date: String,
    pub track_count: u64,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MixCard {
    pub id: String,
    pub artist_id: String,
    pub artist_name: String,
    pub title: String,
    pub subtitle: String,
    pub image: String,
    pub accent_color: String,
    pub region: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StationCard {
    pub id: String,
    pub artist_id: String,
    pub artist_name: String,
    pub title: String,
    pub subtitle: String,
    pub center_image: String,
    pub left_image: String,
    pub right_image: String,
    pub bg_color: String,
    pub region: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShowcaseCard {
    pub id: String,
    pub kind: String,
    pub artist_id: String,
    pub kicker: String,
    pub title: String,
    pub subtitle: String,
    pub image: String,
    pub accent_color: String,
    pub region: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StationDetails {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub artist_name: String,
    pub artist_id: String,
    pub image: String,
    pub related_images: Vec<String>,
    pub subtitle: String,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HomeFeed {
    pub top_mixes: Vec<MixCard>,
    pub stations: Vec<StationCard>,
    pub favorite_artists: Vec<Artist>,
    pub arab_trending: Vec<Track>,
    pub recommended_today: Vec<Track>,
    pub made_for_you: Vec<ShowcaseCard>,
    pub global_tracks: Vec<Track>,
    pub global_albums: Vec<AlbumSummary>,
    pub tracks: Vec<Track>,
    pub artists: Vec<Artist>,
    pub albums: Vec<AlbumSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopResult {
    pub kind: String,
    pub item: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub source: String,
    pub top_result: Option<TopResult>,
    pub tracks: Vec<Track>,
    pub artists: Vec<Artist>,
    pub albums: Vec<AlbumSummary>,
}
