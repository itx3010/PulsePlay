package com.pulseplay.android.data.model

import kotlinx.serialization.Serializable

@Serializable
data class Track(
    val id: String,
    val title: String,
    val artist: String,
    val artistId: String = "",
    val artistImage: String = "",
    val album: String = "",
    val albumId: String = "",
    val durationMs: Long = 0L,
    val image: String = "",
    val spotifyUri: String = "",
    val previewUrl: String = "",
    val youtubeId: String = "",
    val source: String = "catalog" // "catalog" | "spotify" | "youtube"
)

@Serializable
data class Playlist(
    val id: String,
    val name: String,
    val description: String = "",
    val owner: String = "PulsePlay",
    val image: String = "",
    val origin: String = "custom", // "spotify-url" | "spotify-json" | "spotify-csv" | "custom"
    val tracks: List<Track> = emptyList()
)

@Serializable
data class SavedAlbum(
    val id: String,
    val name: String,
    val artist: String,
    val artistId: String = "",
    val image: String = "",
    val releaseDate: String = "",
    val tracks: List<Track> = emptyList()
)

@Serializable
data class RecentTrack(
    val id: String,
    val title: String,
    val artist: String,
    val artistId: String = "",
    val image: String = "",
    val durationMs: Long = 0L,
    val youtubeId: String = "",
    val playedAtMs: Long = System.currentTimeMillis()
) {
    fun toTrack(): Track = Track(
        id = id,
        title = title,
        artist = artist,
        artistId = artistId,
        image = image,
        durationMs = durationMs,
        youtubeId = youtubeId
    )
}

@Serializable
data class LibraryData(
    val likedTracks: List<Track> = emptyList(),
    val playlists: List<Playlist> = emptyList(),
    val savedAlbums: List<SavedAlbum> = emptyList()
)

@Serializable
data class HistoryData(
    val recentTracks: List<RecentTrack> = emptyList()
)

@Serializable
data class AppSettings(
    val themeId: String = "cosmic-drift",
    val liveMotionEnabled: Boolean = true,
    val favoriteArtists: List<String> = emptyList(),
    val autoplayEnabled: Boolean = true,
    val sponsorblockEnabled: Boolean = true,
    val loudnessNormEnabled: Boolean = false,
    val eqEnabled: Boolean = false,
    val eqPreset: String = "flat",
    val eqBands: List<Float> = listOf(0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f),
    val bassBoostPercent: Int = 0,
    val audioBoostDb: Float = 0f
)

@Serializable
data class Artist(
    val id: String,
    val name: String,
    val image: String = "",
    val fans: Long = 0L,
    val albumCount: Long = 0L
)

@Serializable
data class AlbumSummary(
    val id: String,
    val title: String,
    val artist: String,
    val artistId: String = "",
    val image: String = "",
    val releaseDate: String = "",
    val trackCount: Int = 0
)

@Serializable
data class ArtistProfile(
    val id: String,
    val name: String,
    val image: String = "",
    val fans: Long = 0L,
    val albumCount: Long = 0L,
    val topTracks: List<Track> = emptyList(),
    val albums: List<AlbumSummary> = emptyList(),
    val relatedArtists: List<Artist> = emptyList()
)

@Serializable
data class AlbumDetails(
    val id: String,
    val title: String,
    val artist: String,
    val artistId: String = "",
    val image: String = "",
    val releaseDate: String = "",
    val trackCount: Int = 0,
    val tracks: List<Track> = emptyList()
)

@Serializable
data class MixCard(
    val id: String,
    val artistId: String,
    val artistName: String,
    val title: String,
    val subtitle: String,
    val image: String,
    val accentColorHex: String,
    val region: String // "arab" | "global"
)

@Serializable
data class StationCard(
    val id: String,
    val artistId: String,
    val artistName: String,
    val title: String,
    val subtitle: String,
    val centerImage: String,
    val leftImage: String,
    val rightImage: String,
    val bgColorHex: String,
    val region: String
)

@Serializable
data class ShowcaseCard(
    val id: String,
    val kind: String, // "mix" | "radio"
    val artistId: String,
    val kicker: String,
    val title: String,
    val subtitle: String,
    val image: String,
    val accentColorHex: String,
    val region: String
)

@Serializable
data class StationDetails(
    val id: String,
    val kind: String,
    val title: String,
    val artistName: String,
    val artistId: String,
    val image: String,
    val relatedImages: List<String> = emptyList(),
    val subtitle: String = "",
    val tracks: List<Track> = emptyList()
)

@Serializable
data class HomeFeed(
    val topMixes: List<MixCard> = emptyList(),
    val stations: List<StationCard> = emptyList(),
    val favoriteArtists: List<Artist> = emptyList(),
    val arabTrending: List<Track> = emptyList(),
    val recommendedToday: List<Track> = emptyList(),
    val madeForYou: List<ShowcaseCard> = emptyList(),
    val globalTracks: List<Track> = emptyList(),
    val globalAlbums: List<AlbumSummary> = emptyList()
)

sealed interface TopSearchResult {
    data class ArtistHit(val artist: Artist) : TopSearchResult
    data class TrackHit(val track: Track) : TopSearchResult
}

data class SearchResponse(
    val source: String, // "deezer" | "youtube"
    val topResult: TopSearchResult? = null,
    val tracks: List<Track> = emptyList(),
    val artists: List<Artist> = emptyList(),
    val albums: List<AlbumSummary> = emptyList()
)

@Serializable
data class ResolvedAudioStream(
    val videoId: String,
    val streamUrl: String,
    val mimeType: String = "audio/mp4",
    val bitrateKbps: Int = 128,
    val durationSec: Long = 0L,
    val title: String = "",
    val expiresAtMs: Long
)

@Serializable
data class AudioCacheSnapshot(
    val ytMap: Map<String, String> = emptyMap(),
    val streamCache: Map<String, ResolvedAudioStream> = emptyMap()
)

enum class RepeatMode {
    OFF, ALL, ONE
}
