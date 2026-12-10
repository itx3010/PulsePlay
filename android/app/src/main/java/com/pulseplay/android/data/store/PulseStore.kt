package com.pulseplay.android.data.store

import com.pulseplay.android.data.model.AppSettings
import com.pulseplay.android.data.model.AudioCacheSnapshot
import com.pulseplay.android.data.model.HistoryData
import com.pulseplay.android.data.model.LibraryData
import com.pulseplay.android.data.model.Playlist
import com.pulseplay.android.data.model.RecentTrack
import com.pulseplay.android.data.model.SavedAlbum
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.stats.ListeningEvent
import com.pulseplay.android.data.stats.ListeningStatsData
import com.pulseplay.android.data.stats.ListeningStatsEngine
import com.pulseplay.android.playback.AudioEqualizerEngine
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
    private val listeningStatsFile = File(baseDir, "listening_stats.json")

    private val _library = MutableStateFlow(readOrDefault(libraryFile, LibraryData.serializer(), LibraryData()))
    val library: StateFlow<LibraryData> = _library.asStateFlow()

    private val _history = MutableStateFlow(readOrDefault(historyFile, HistoryData.serializer(), HistoryData()))
    val history: StateFlow<HistoryData> = _history.asStateFlow()

    private val _settings = MutableStateFlow(readOrDefault(settingsFile, AppSettings.serializer(), AppSettings()))
    val settings: StateFlow<AppSettings> = _settings.asStateFlow()

    private val _listeningStats = MutableStateFlow(
        readOrDefault(listeningStatsFile, ListeningStatsData.serializer(), ListeningStatsData())
    )
    val listeningStats: StateFlow<ListeningStatsData> = _listeningStats.asStateFlow()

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

    private fun <T> writeFileAtomically(file: File, serializer: KSerializer<T>, value: T) {
        baseDir.mkdirs()
        val tmp = File(baseDir, "${file.name}.tmp")
        tmp.writeText(json.encodeToString(serializer, value), Charsets.UTF_8)
        if (!tmp.renameTo(file)) {
            file.writeText(tmp.readText(Charsets.UTF_8), Charsets.UTF_8)
            tmp.delete()
        }
    }

    private suspend fun <R> mutateLibrary(block: (LibraryData) -> Pair<LibraryData, R>): R {
        return withContext(Dispatchers.IO) {
            writeMutex.withLock {
                val current = _library.value
                val (updated, result) = block(current)
                if (updated != current) {
                    _library.value = updated
                    writeFileAtomically(libraryFile, LibraryData.serializer(), updated)
                }
                result
            }
        }
    }

    private suspend fun mutateHistory(block: (HistoryData) -> HistoryData) {
        withContext(Dispatchers.IO) {
            writeMutex.withLock {
                val current = _history.value
                val updated = block(current)
                _history.value = updated
                writeFileAtomically(historyFile, HistoryData.serializer(), updated)
            }
        }
    }

    private suspend fun <R> mutateSettings(block: (AppSettings) -> Pair<AppSettings, R>): R {
        return withContext(Dispatchers.IO) {
            writeMutex.withLock {
                val current = _settings.value
                val (updated, result) = block(current)
                if (updated != current) {
                    _settings.value = updated
                    writeFileAtomically(settingsFile, AppSettings.serializer(), updated)
                }
                result
            }
        }
    }

    suspend fun toggleLikeTrack(track: Track): Boolean = mutateLibrary { current ->
        val exists = current.likedTracks.any { it.id == track.id }
        val updated = if (exists) {
            current.copy(likedTracks = current.likedTracks.filterNot { it.id == track.id })
        } else {
            current.copy(likedTracks = listOf(track) + current.likedTracks)
        }
        updated to !exists
    }

    suspend fun addLikedTracks(tracks: List<Track>): Int {
        if (tracks.isEmpty()) return 0
        return mutateLibrary { current ->
            val existingIds = current.likedTracks.mapTo(HashSet()) { it.id }
            val fresh = tracks.filter { existingIds.add(it.id) }
            if (fresh.isEmpty()) {
                current to 0
            } else {
                current.copy(likedTracks = fresh + current.likedTracks) to fresh.size
            }
        }
    }

    suspend fun upsertPlaylists(playlists: List<Playlist>) {
        if (playlists.isEmpty()) return
        mutateLibrary { current ->
            val byId = LinkedHashMap<String, Playlist>()
            playlists.forEach { byId[it.id] = it }
            current.playlists.forEach { if (!byId.containsKey(it.id)) byId[it.id] = it }
            current.copy(playlists = byId.values.toList()) to Unit
        }
    }

    suspend fun deletePlaylist(playlistId: String) {
        mutateLibrary { current ->
            current.copy(playlists = current.playlists.filterNot { it.id == playlistId }) to Unit
        }
    }

    suspend fun toggleSaveAlbum(album: SavedAlbum): Boolean = mutateLibrary { current ->
        val exists = current.savedAlbums.any { it.id == album.id }
        val updated = if (exists) {
            current.copy(savedAlbums = current.savedAlbums.filterNot { it.id == album.id })
        } else {
            current.copy(savedAlbums = listOf(album) + current.savedAlbums)
        }
        updated to !exists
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
        mutateHistory { current ->
            val deduped = (listOf(entry) + current.recentTracks.filterNot { it.id == track.id }).take(80)
            HistoryData(recentTracks = deduped)
        }
    }

    suspend fun setTheme(themeId: String) {
        mutateSettings { current ->
            current.copy(themeId = themeId) to Unit
        }
    }

    suspend fun setLiveMotionEnabled(enabled: Boolean) {
        mutateSettings { current ->
            current.copy(liveMotionEnabled = enabled) to Unit
        }
    }

    suspend fun setAutoplayEnabled(enabled: Boolean) {
        mutateSettings { current ->
            current.copy(autoplayEnabled = enabled) to Unit
        }
    }

    suspend fun setSponsorblockEnabled(enabled: Boolean) {
        mutateSettings { current ->
            current.copy(sponsorblockEnabled = enabled) to Unit
        }
    }

    suspend fun setLoudnessNormEnabled(enabled: Boolean) {
        mutateSettings { current ->
            current.copy(loudnessNormEnabled = enabled) to Unit
        }
    }

    suspend fun setEqEnabled(enabled: Boolean) {
        mutateSettings { current ->
            current.copy(eqEnabled = enabled) to Unit
        }
    }

    suspend fun setEqPreset(presetId: String) {
        val clean = AudioEqualizerEngine.sanitizeEqPreset(presetId)
        val presetCurve = AudioEqualizerEngine.presetBands(clean)
        mutateSettings { current ->
            val updatedBands = presetCurve ?: AudioEqualizerEngine.sanitizeEqBands(current.eqBands)
            val enable = if (clean == "flat") current.eqEnabled else true
            current.copy(
                eqEnabled = enable,
                eqPreset = clean,
                eqBands = updatedBands
            ) to Unit
        }
    }

    suspend fun setEqBand(index: Int, gainDb: Float) {
        if (index !in AudioEqualizerEngine.EQ_FREQUENCIES_HZ.indices) return
        mutateSettings { current ->
            val mutable = AudioEqualizerEngine.sanitizeEqBands(current.eqBands).toMutableList()
            mutable[index] = gainDb
            current.copy(
                eqEnabled = true,
                eqPreset = "custom",
                eqBands = AudioEqualizerEngine.sanitizeEqBands(mutable)
            ) to Unit
        }
    }

    suspend fun setBassBoostPercent(percent: Int) {
        val safe = AudioEqualizerEngine.sanitizeBassBoostPercent(percent)
        mutateSettings { current ->
            current.copy(bassBoostPercent = safe) to Unit
        }
    }

    suspend fun setAudioBoostDb(db: Float) {
        val safe = AudioEqualizerEngine.sanitizeAudioBoostDb(db)
        mutateSettings { current ->
            current.copy(audioBoostDb = safe) to Unit
        }
    }

    suspend fun resetAudioEffects() {
        mutateSettings { current ->
            current.copy(
                eqEnabled = false,
                eqPreset = "flat",
                eqBands = AudioEqualizerEngine.FLAT_BANDS,
                bassBoostPercent = 0,
                audioBoostDb = 0f
            ) to Unit
        }
    }

    suspend fun recordListeningEvent(event: ListeningEvent) {
        withContext(Dispatchers.IO) {
            writeMutex.withLock {
                val updated = ListeningStatsEngine.upsertEvent(_listeningStats.value, event)
                _listeningStats.value = updated
                writeFileAtomically(listeningStatsFile, ListeningStatsData.serializer(), updated)
            }
        }
    }

    suspend fun clearListeningStats() {
        withContext(Dispatchers.IO) {
            writeMutex.withLock {
                val empty = ListeningStatsData()
                _listeningStats.value = empty
                writeFileAtomically(listeningStatsFile, ListeningStatsData.serializer(), empty)
            }
        }
    }

    suspend fun toggleFavoriteArtist(artistName: String): Boolean {
        val clean = artistName.trim()
        if (clean.isEmpty()) return false
        return mutateSettings { current ->
            val exists = current.favoriteArtists.any { it.equals(clean, ignoreCase = true) }
            val updatedList = if (exists) {
                current.favoriteArtists.filterNot { it.equals(clean, ignoreCase = true) }
            } else {
                (listOf(clean) + current.favoriteArtists).take(24)
            }
            current.copy(favoriteArtists = updatedList) to !exists
        }
    }

    fun readAudioCache(): AudioCacheSnapshot =
        readOrDefault(audioCacheFile, AudioCacheSnapshot.serializer(), AudioCacheSnapshot())

    suspend fun writeAudioCache(snapshot: AudioCacheSnapshot) {
        withContext(Dispatchers.IO) {
            writeMutex.withLock {
                writeFileAtomically(audioCacheFile, AudioCacheSnapshot.serializer(), snapshot)
            }
        }
    }
}
