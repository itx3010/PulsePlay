package com.pulseplay.android.data.store

import com.pulseplay.android.data.model.AppSettings
import com.pulseplay.android.data.model.AudioCacheSnapshot
import com.pulseplay.android.data.model.HistoryData
import com.pulseplay.android.data.model.LibraryData
import com.pulseplay.android.data.model.Playlist
import com.pulseplay.android.data.model.RecentTrack
import com.pulseplay.android.data.model.SavedAlbum
import com.pulseplay.android.data.model.Track
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json
import java.io.File

class PulseStore(private val baseDir: File) {

    private val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        prettyPrint = false
    }

    private val writeMutex = Mutex()

    private val libraryFile = File(baseDir, "library.json")
    private val historyFile = File(baseDir, "history.json")
    private val settingsFile = File(baseDir, "settings.json")
    private val audioCacheFile = File(baseDir, "audio_cache.json")

    private val _library = MutableStateFlow(readOrDefault(libraryFile, LibraryData.serializer(), LibraryData()))
    val library: StateFlow<LibraryData> = _library.asStateFlow()

    private val _history = MutableStateFlow(readOrDefault(historyFile, HistoryData.serializer(), HistoryData()))
    val history: StateFlow<HistoryData> = _history.asStateFlow()

    private val _settings = MutableStateFlow(readOrDefault(settingsFile, AppSettings.serializer(), AppSettings()))
    val settings: StateFlow<AppSettings> = _settings.asStateFlow()

    init {
        baseDir.mkdirs()
    }

    private fun <T> readOrDefault(file: File, serializer: KSerializer<T>, defaultValue: T): T {
        return runCatching {
            if (!file.exists()) return defaultValue
            val raw = file.readText(Charsets.UTF_8)
            if (raw.isBlank()) defaultValue else json.decodeFromString(serializer, raw)
        }.getOrDefault(defaultValue)
    }

    private suspend fun <T> atomicWrite(file: File, serializer: KSerializer<T>, value: T) {
        withContext(Dispatchers.IO) {
            writeMutex.withLock {
                baseDir.mkdirs()
                val tmp = File(baseDir, "${file.name}.tmp")
                tmp.writeText(json.encodeToString(serializer, value), Charsets.UTF_8)
                if (!tmp.renameTo(file)) {
                    file.writeText(tmp.readText(Charsets.UTF_8), Charsets.UTF_8)
                    tmp.delete()
                }
            }
        }
    }

    suspend fun toggleLikeTrack(track: Track): Boolean {
        val current = _library.value
        val exists = current.likedTracks.any { it.id == track.id }
        val updated = if (exists) {
            current.copy(likedTracks = current.likedTracks.filterNot { it.id == track.id })
        } else {
            current.copy(likedTracks = listOf(track) + current.likedTracks)
        }
        _library.value = updated
        atomicWrite(libraryFile, LibraryData.serializer(), updated)
        return !exists
    }

    suspend fun addLikedTracks(tracks: List<Track>): Int {
        if (tracks.isEmpty()) return 0
        val current = _library.value
        val existingIds = current.likedTracks.mapTo(HashSet()) { it.id }
        val fresh = tracks.filter { existingIds.add(it.id) }
        if (fresh.isEmpty()) return 0
        val updated = current.copy(likedTracks = fresh + current.likedTracks)
        _library.value = updated
        atomicWrite(libraryFile, LibraryData.serializer(), updated)
        return fresh.size
    }

    suspend fun upsertPlaylists(playlists: List<Playlist>) {
        if (playlists.isEmpty()) return
        val current = _library.value
        val byId = LinkedHashMap<String, Playlist>()
        playlists.forEach { byId[it.id] = it }
        current.playlists.forEach { if (!byId.containsKey(it.id)) byId[it.id] = it }
        val updated = current.copy(playlists = byId.values.toList())
        _library.value = updated
        atomicWrite(libraryFile, LibraryData.serializer(), updated)
    }

    suspend fun deletePlaylist(playlistId: String) {
        val current = _library.value
        val updated = current.copy(playlists = current.playlists.filterNot { it.id == playlistId })
        _library.value = updated
        atomicWrite(libraryFile, LibraryData.serializer(), updated)
    }

    suspend fun toggleSaveAlbum(album: SavedAlbum): Boolean {
        val current = _library.value
        val exists = current.savedAlbums.any { it.id == album.id }
        val updated = if (exists) {
            current.copy(savedAlbums = current.savedAlbums.filterNot { it.id == album.id })
        } else {
            current.copy(savedAlbums = listOf(album) + current.savedAlbums)
        }
        _library.value = updated
        atomicWrite(libraryFile, LibraryData.serializer(), updated)
        return !exists
    }

    suspend fun recordPlayedTrack(track: Track) {
        val entry = RecentTrack(
            id = track.id,
            title = track.title,
            artist = track.artist,
            artistId = track.artistId,
            image = track.image,
            durationMs = track.durationMs,
            youtubeId = track.youtubeId,
            playedAtMs = System.currentTimeMillis()
        )
        val current = _history.value.recentTracks
        val deduped = (listOf(entry) + current.filterNot { it.id == track.id }).take(80)
        val updated = HistoryData(recentTracks = deduped)
        _history.value = updated
        atomicWrite(historyFile, HistoryData.serializer(), updated)
    }

    suspend fun setTheme(themeId: String) {
        val updated = _settings.value.copy(themeId = themeId)
        _settings.value = updated
        atomicWrite(settingsFile, AppSettings.serializer(), updated)
    }

    suspend fun setLiveMotionEnabled(enabled: Boolean) {
        val updated = _settings.value.copy(liveMotionEnabled = enabled)
        _settings.value = updated
        atomicWrite(settingsFile, AppSettings.serializer(), updated)
    }

    suspend fun toggleFavoriteArtist(artistName: String): Boolean {
        val clean = artistName.trim()
        if (clean.isEmpty()) return false
        val current = _settings.value
        val exists = current.favoriteArtists.any { it.equals(clean, ignoreCase = true) }
        val updatedList = if (exists) {
            current.favoriteArtists.filterNot { it.equals(clean, ignoreCase = true) }
        } else {
            (listOf(clean) + current.favoriteArtists).take(24)
        }
        val updated = current.copy(favoriteArtists = updatedList)
        _settings.value = updated
        atomicWrite(settingsFile, AppSettings.serializer(), updated)
        return !exists
    }

    fun readAudioCache(): AudioCacheSnapshot =
        readOrDefault(audioCacheFile, AudioCacheSnapshot.serializer(), AudioCacheSnapshot())

    suspend fun writeAudioCache(snapshot: AudioCacheSnapshot) {
        atomicWrite(audioCacheFile, AudioCacheSnapshot.serializer(), snapshot)
    }
}
