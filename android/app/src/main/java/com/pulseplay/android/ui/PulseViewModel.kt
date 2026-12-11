package com.pulseplay.android.ui

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.pulseplay.android.PulsePlayApp
import com.pulseplay.android.data.model.AlbumDetails
import com.pulseplay.android.data.model.ArtistProfile
import com.pulseplay.android.data.model.HomeFeed
import com.pulseplay.android.data.model.Playlist
import com.pulseplay.android.data.model.SavedAlbum
import com.pulseplay.android.data.model.SearchResponse
import com.pulseplay.android.data.model.StationDetails
import com.pulseplay.android.data.model.TopSearchResult
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.updater.AppUpdater
import com.pulseplay.android.data.updater.InstallLaunchOutcome
import com.pulseplay.android.data.updater.ParsedApkRelease
import com.pulseplay.android.data.updater.UpdateCheckStatus
import com.pulseplay.android.data.updater.UpdateNotifier
import com.pulseplay.android.data.updater.UpdateUiState
import com.pulseplay.android.playback.PulseAudioTelemetry
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

enum class MainTab { HOME, SEARCH, LIBRARY, THEMES }

sealed interface DetailRoute {
    data class Artist(val artistId: String?, val artistName: String) : DetailRoute
    data class Album(val albumId: String) : DetailRoute
    data class Station(val artistId: String, val kind: String) : DetailRoute
    data class PlaylistView(val playlist: Playlist) : DetailRoute
    data object Wrapped : DetailRoute
    data object Equalizer : DetailRoute
}

data class PulseUiState(
    val activeTab: MainTab = MainTab.HOME,
    val detailStack: List<DetailRoute> = emptyList(),
    val showNowPlaying: Boolean = false,
    val homeFeed: HomeFeed? = null,
    val isHomeLoading: Boolean = false,
    val homeError: String? = null,
    val searchQuery: String = "",
    val isSearching: Boolean = false,
    val searchResult: SearchResponse? = null,
    val artistProfile: ArtistProfile? = null,
    val isArtistLoading: Boolean = false,
    val albumDetails: AlbumDetails? = null,
    val isAlbumLoading: Boolean = false,
    val stationDetails: StationDetails? = null,
    val isStationLoading: Boolean = false,
    val isImporting: Boolean = false,
    val importStatus: String? = null,
    val cacheStats: Pair<Int, Int> = 0 to 0,
    val diskCacheStats: Pair<Int, Long> = 0 to 0L
)

class PulseViewModel(application: Application) : AndroidViewModel(application) {
    private val app = application as PulsePlayApp

    val library = app.store.library
    val history = app.store.history
    val settings = app.store.settings
    val listeningStats = app.store.listeningStats
    val playback = app.playbackController.state
    val beatTelemetry = PulseAudioTelemetry.state

    private val _ui = MutableStateFlow(
        PulseUiState(
            cacheStats = app.audioResolver.cacheStats(),
            diskCacheStats = app.audioResolver.diskCacheStats()
        )
    )
    val ui: StateFlow<PulseUiState> = _ui.asStateFlow()

    private val _updateState = MutableStateFlow(UpdateUiState())
    val updateState: StateFlow<UpdateUiState> = _updateState.asStateFlow()

    private val _toasts = MutableSharedFlow<String>(extraBufferCapacity = 8)
    val toasts: SharedFlow<String> = _toasts.asSharedFlow()

    private var searchJob: Job? = null
    private var searchPrefetchJob: Job? = null
    private var visibleSearchPrefetchJob: Job? = null
    private var updateJob: Job? = null
    private var periodicUpdateJob: Job? = null
    private var latestReleaseCandidate: ParsedApkRelease? = null
    private var pendingOpenUpdateDialog = false
    private var artistRequestToken = 0L
    private var albumRequestToken = 0L
    private var stationRequestToken = 0L

    internal companion object {
        internal const val PERIODIC_UPDATE_CHECK_MS = 4L * 60L * 60L * 1000L
        internal const val MAX_SEARCH_PREFETCH_COUNT = 5
        internal const val MAX_VISIBLE_SEARCH_PREFETCH_COUNT = 3
        internal const val SEARCH_PREFETCH_SETTLE_MS = 320L
        internal const val VISIBLE_SEARCH_PREFETCH_SETTLE_MS = 280L

        internal fun isHomeFeedEmpty(feed: HomeFeed): Boolean =
            feed.topMixes.isEmpty() &&
                feed.stations.isEmpty() &&
                feed.favoriteArtists.isEmpty() &&
                feed.arabTrending.isEmpty() &&
                feed.recommendedToday.isEmpty() &&
                feed.madeForYou.isEmpty() &&
                feed.globalTracks.isEmpty() &&
                feed.globalAlbums.isEmpty()

        internal fun shouldApplyDetailResult(
            requestToken: Long,
            latestToken: Long,
            activeRoute: DetailRoute?,
            expectedRoute: DetailRoute
        ): Boolean = requestToken == latestToken && activeRoute == expectedRoute
    }

    init {
        app.playbackController.connectIfNeeded()
        loadHomeFeed()
        checkForUpdates(silent = true)
        startPeriodicUpdateChecks()
    }

    private fun startPeriodicUpdateChecks() {
        periodicUpdateJob?.cancel()
        periodicUpdateJob = viewModelScope.launch {
            while (true) {
                delay(PERIODIC_UPDATE_CHECK_MS)
                checkForUpdates(silent = true)
            }
        }
    }

    fun emitToast(message: String) {
        _toasts.tryEmit(message)
    }

    fun selectTab(tab: MainTab) {
        if (tab != MainTab.SEARCH) {
            cancelSearchPrefetch()
        }
        _ui.update {
            it.copy(
                activeTab = tab,
                detailStack = emptyList(),
                cacheStats = app.audioResolver.cacheStats(),
                diskCacheStats = app.audioResolver.diskCacheStats()
            )
        }
    }

    fun setNowPlayingVisible(visible: Boolean) {
        _ui.update { it.copy(showNowPlaying = visible) }
    }

    fun popDetail(): Boolean {
        val stack = _ui.value.detailStack
        if (stack.isEmpty()) return false
        val nextStack = stack.dropLast(1)
        _ui.update { it.copy(detailStack = nextStack) }
        nextStack.lastOrNull()?.let { reloadRoute(it) }
        return true
    }

    fun loadHomeFeed(force: Boolean = false) {
        if (_ui.value.isHomeLoading) return
        if (!force && _ui.value.homeFeed != null) return
        viewModelScope.launch {
            _ui.update { it.copy(isHomeLoading = true, homeError = null) }
            runCatching {
                app.catalog.getHomeFeed(
                    favoriteArtists = settings.value.favoriteArtists,
                    history = history.value,
                    library = library.value
                )
            }.onSuccess { feed ->
                if (isHomeFeedEmpty(feed)) {
                    _ui.update {
                        it.copy(
                            isHomeLoading = false,
                            homeError = "Unable to load home feed. Check your connection and try again."
                        )
                    }
                } else {
                    _ui.update { it.copy(homeFeed = feed, isHomeLoading = false, homeError = null) }
                }
            }.onFailure { err ->
                _ui.update { it.copy(isHomeLoading = false, homeError = err.localizedMessage ?: "Network error") }
            }
        }
    }

    fun cancelSearchPrefetch() {
        searchPrefetchJob?.cancel()
        searchPrefetchJob = null
        visibleSearchPrefetchJob?.cancel()
        visibleSearchPrefetchJob = null
    }

    fun onSearchQueryChange(newQuery: String) {
        _ui.update { it.copy(searchQuery = newQuery) }
        searchJob?.cancel()
        cancelSearchPrefetch()
        if (newQuery.isBlank()) {
            _ui.update { it.copy(searchResult = null, isSearching = false) }
            return
        }
        searchJob = viewModelScope.launch {
            delay(360L)
            executeSearch(newQuery)
        }
    }

    fun submitSearch() {
        val q = _ui.value.searchQuery
        if (q.isBlank()) return
        searchJob?.cancel()
        cancelSearchPrefetch()
        searchJob = viewModelScope.launch { executeSearch(q) }
    }

    private suspend fun executeSearch(query: String) {
        cancelSearchPrefetch()
        _ui.update { it.copy(isSearching = true) }
        val deezer = runCatching { app.catalog.searchCatalog(query) }.getOrNull()
        val hasDeezerHits = deezer != null &&
            (deezer.tracks.isNotEmpty() || deezer.artists.isNotEmpty() || deezer.albums.isNotEmpty())

        val finalResult = if (hasDeezerHits && deezer != null) {
            deezer
        } else {
            val ytTracks = app.audioResolver.searchTracks(query, limit = 14)
            SearchResponse(
                source = "youtube",
                topResult = ytTracks.firstOrNull()?.let { TopSearchResult.TrackHit(it) },
                tracks = ytTracks
            )
        }
        _ui.update { it.copy(searchResult = finalResult, isSearching = false) }
        if (finalResult.tracks.isNotEmpty()) {
            scheduleSearchPrefetch(query, finalResult.tracks)
        }
    }

    private fun scheduleSearchPrefetch(query: String, tracks: List<Track>) {
        searchPrefetchJob?.cancel()
        searchPrefetchJob = viewModelScope.launch {
            app.audioResolver.prefetchTracksSerially(
                tracks = tracks,
                maxCount = MAX_SEARCH_PREFETCH_COUNT,
                settleDelayMs = SEARCH_PREFETCH_SETTLE_MS,
                shouldContinue = {
                    _ui.value.activeTab == MainTab.SEARCH &&
                        _ui.value.searchQuery == query &&
                        !playback.value.isResolving
                }
            )
        }
    }

    fun onVisibleSearchTracksChanged(tracks: List<Track>) {
        visibleSearchPrefetchJob?.cancel()
        if (tracks.isEmpty() || _ui.value.activeTab != MainTab.SEARCH || playback.value.isResolving) {
            return
        }
        val query = _ui.value.searchQuery
        val uncached = tracks.filterNot { app.audioResolver.isCached(it) }
        if (uncached.isEmpty()) return
        visibleSearchPrefetchJob = viewModelScope.launch {
            app.audioResolver.prefetchTracksSerially(
                tracks = uncached,
                maxCount = MAX_VISIBLE_SEARCH_PREFETCH_COUNT,
                settleDelayMs = VISIBLE_SEARCH_PREFETCH_SETTLE_MS,
                shouldContinue = {
                    _ui.value.activeTab == MainTab.SEARCH &&
                        _ui.value.searchQuery == query &&
                        !playback.value.isResolving
                }
            )
        }
    }

    fun openArtist(artistId: String?, artistName: String) {
        val route = DetailRoute.Artist(artistId, artistName)
        _ui.update { it.copy(detailStack = it.detailStack + route, artistProfile = null, isArtistLoading = true) }
        loadArtist(artistId, artistName)
    }

    private fun loadArtist(artistId: String?, artistName: String) {
        val expectedRoute = DetailRoute.Artist(artistId, artistName)
        val token = ++artistRequestToken
        viewModelScope.launch {
            _ui.update { it.copy(isArtistLoading = true) }
            val profile = runCatching { app.catalog.getArtistProfile(artistId, artistName) }.getOrNull()
            _ui.update { state ->
                if (shouldApplyDetailResult(token, artistRequestToken, state.detailStack.lastOrNull(), expectedRoute)) {
                    state.copy(artistProfile = profile, isArtistLoading = false)
                } else {
                    state
                }
            }
        }
    }

    fun openAlbum(albumId: String) {
        val route = DetailRoute.Album(albumId)
        _ui.update { it.copy(detailStack = it.detailStack + route, albumDetails = null, isAlbumLoading = true) }
        loadAlbum(albumId)
    }

    private fun loadAlbum(albumId: String) {
        val expectedRoute = DetailRoute.Album(albumId)
        val token = ++albumRequestToken
        viewModelScope.launch {
            _ui.update { it.copy(isAlbumLoading = true) }
            val details = runCatching { app.catalog.getAlbumDetails(albumId) }.getOrNull()
            _ui.update { state ->
                if (shouldApplyDetailResult(token, albumRequestToken, state.detailStack.lastOrNull(), expectedRoute)) {
                    state.copy(albumDetails = details, isAlbumLoading = false)
                } else {
                    state
                }
            }
        }
    }

    fun openStation(artistId: String, kind: String) {
        val route = DetailRoute.Station(artistId, kind)
        _ui.update { it.copy(detailStack = it.detailStack + route, stationDetails = null, isStationLoading = true) }
        loadStation(artistId, kind)
    }

    private fun loadStation(artistId: String, kind: String) {
        val expectedRoute = DetailRoute.Station(artistId, kind)
        val token = ++stationRequestToken
        viewModelScope.launch {
            _ui.update { it.copy(isStationLoading = true) }
            val details = runCatching { app.catalog.getArtistRadio(artistId, kind) }.getOrNull()
            _ui.update { state ->
                if (shouldApplyDetailResult(token, stationRequestToken, state.detailStack.lastOrNull(), expectedRoute)) {
                    state.copy(stationDetails = details, isStationLoading = false)
                } else {
                    state
                }
            }
        }
    }

    fun openPlaylist(playlist: Playlist) {
        val route = DetailRoute.PlaylistView(playlist)
        _ui.update { it.copy(detailStack = it.detailStack + route) }
    }

    fun openWrapped() {
        val route = DetailRoute.Wrapped
        _ui.update { it.copy(detailStack = it.detailStack + route) }
    }

    fun openEqualizer() {
        val route = DetailRoute.Equalizer
        _ui.update { it.copy(detailStack = it.detailStack + route) }
    }

    private fun reloadRoute(route: DetailRoute) {
        when (route) {
            is DetailRoute.Artist -> loadArtist(route.artistId, route.artistName)
            is DetailRoute.Album -> loadAlbum(route.albumId)
            is DetailRoute.Station -> loadStation(route.artistId, route.kind)
            is DetailRoute.PlaylistView,
            DetailRoute.Wrapped,
            DetailRoute.Equalizer -> Unit
        }
    }

    fun playTracks(tracks: List<Track>, startIndex: Int = 0, shuffle: Boolean = false) {
        cancelSearchPrefetch()
        app.playbackController.playTrackList(tracks, startIndex, shuffle)
    }

    fun startTrackRadio(track: Track) {
        cancelSearchPrefetch()
        _toasts.tryEmit("Starting radio based on \"${track.title}\"...")
        app.playbackController.startTrackRadio(track) { count ->
            if (count > 0) {
                _toasts.tryEmit("Queued $count radio tracks for \"${track.title}\"")
            } else {
                _toasts.tryEmit("No additional radio tracks found")
            }
        }
    }

    fun addToQueue(track: Track) {
        app.playbackController.addToQueue(track)
        _toasts.tryEmit("Added \"${track.title}\" to queue")
    }

    fun togglePlayPause() = app.playbackController.togglePlayPause()
    fun skipNext() = app.playbackController.skipNext()
    fun skipPrevious() = app.playbackController.skipPrevious()
    fun seekTo(ms: Long) = app.playbackController.seekTo(ms)
    fun toggleShuffle() = app.playbackController.toggleShuffle()
    fun cycleRepeat() = app.playbackController.cycleRepeatMode()
    fun selectQueueIndex(idx: Int) = app.playbackController.playFromQueueIndex(idx)
    fun undoLastSponsorSkip() = app.playbackController.undoLastSponsorSkip()
    fun dismissSponsorSkipNotice() = app.playbackController.dismissSponsorSkipNotice()
    fun retryCurrentTrackFullStream() = app.playbackController.retryCurrentTrackFullStream()

    fun toggleLike(track: Track) {
        viewModelScope.launch {
            val liked = app.store.toggleLikeTrack(track)
            _toasts.tryEmit(if (liked) "Saved to Liked Songs" else "Removed from Liked Songs")
        }
    }

    fun toggleSaveAlbum(album: AlbumDetails) {
        viewModelScope.launch {
            val saved = app.store.toggleSaveAlbum(
                SavedAlbum(
                    id = album.id,
                    name = album.title,
                    artist = album.artist,
                    artistId = album.artistId,
                    image = album.image,
                    releaseDate = album.releaseDate,
                    tracks = album.tracks
                )
            )
            _toasts.tryEmit(if (saved) "Saved album to Library" else "Removed album from Library")
        }
    }

    fun deletePlaylist(playlistId: String) {
        viewModelScope.launch {
            app.store.deletePlaylist(playlistId)
            _toasts.tryEmit("Playlist deleted")
        }
    }

    fun toggleFavoriteArtist(artistName: String) {
        viewModelScope.launch {
            val added = app.store.toggleFavoriteArtist(artistName)
            _toasts.tryEmit(if (added) "Following $artistName" else "Unfollowed $artistName")
        }
    }

    fun importSpotifyUrl(url: String) {
        viewModelScope.launch {
            _ui.update { it.copy(isImporting = true, importStatus = "Fetching public Spotify metadata...") }
            runCatching { app.spotifyImporter.importPublicSpotifyUrl(url) }
                .onSuccess { playlist ->
                    app.store.upsertPlaylists(listOf(playlist))
                    val msg = "Imported \"${playlist.name}\" (${playlist.tracks.size} tracks)"
                    _ui.update { it.copy(isImporting = false, importStatus = msg) }
                    _toasts.tryEmit(msg)
                }
                .onFailure { err ->
                    val msg = err.localizedMessage ?: "Spotify URL import failed"
                    _ui.update { it.copy(isImporting = false, importStatus = msg) }
                    _toasts.tryEmit(msg)
                }
        }
    }

    fun importBulkSpotifyLinks(rawText: String) {
        viewModelScope.launch {
            _ui.update { it.copy(isImporting = true, importStatus = "Importing Spotify track links...") }
            runCatching { app.spotifyImporter.importBulkTrackUrls(rawText) }
                .onSuccess { res ->
                    val added = app.store.addLikedTracks(res.tracks)
                    val msg = "Added $added tracks to Liked Songs (${res.tracks.size}/${res.requestedCount} resolved)"
                    _ui.update { it.copy(isImporting = false, importStatus = msg) }
                    _toasts.tryEmit(msg)
                }
                .onFailure { err ->
                    val msg = err.localizedMessage ?: "Bulk import failed"
                    _ui.update { it.copy(isImporting = false, importStatus = msg) }
                    _toasts.tryEmit(msg)
                }
        }
    }

    fun importExportFile(fileName: String, content: String) {
        viewModelScope.launch {
            _ui.update { it.copy(isImporting = true, importStatus = "Parsing $fileName...") }
            runCatching {
                withContext(Dispatchers.IO) {
                    app.spotifyImporter.importExportFile(fileName, content)
                }
            }
                .onSuccess { playlists ->
                    app.store.upsertPlaylists(playlists)
                    val totalTracks = playlists.sumOf { it.tracks.size }
                    val msg = "Imported ${playlists.size} playlist(s) · $totalTracks tracks"
                    _ui.update { it.copy(isImporting = false, importStatus = msg) }
                    _toasts.tryEmit(msg)
                }
                .onFailure { err ->
                    val msg = err.localizedMessage ?: "File import failed"
                    _ui.update { it.copy(isImporting = false, importStatus = msg) }
                    _toasts.tryEmit(msg)
                }
        }
    }

    fun selectTheme(themeId: String) {
        viewModelScope.launch { app.store.setTheme(themeId) }
    }

    fun setLiveMotionEnabled(enabled: Boolean) {
        viewModelScope.launch { app.store.setLiveMotionEnabled(enabled) }
    }

    fun setAutoplayEnabled(enabled: Boolean) {
        viewModelScope.launch {
            app.store.setAutoplayEnabled(enabled)
            _toasts.tryEmit(if (enabled) "Endless Radio Autoplay enabled" else "Endless Radio Autoplay off")
        }
    }

    fun setSponsorblockEnabled(enabled: Boolean) {
        viewModelScope.launch {
            app.store.setSponsorblockEnabled(enabled)
            _toasts.tryEmit(if (enabled) "SponsorBlock auto-skip enabled" else "SponsorBlock auto-skip off")
        }
    }

    fun setLoudnessNormEnabled(enabled: Boolean) {
        viewModelScope.launch {
            app.store.setLoudnessNormEnabled(enabled)
            _toasts.tryEmit(if (enabled) "Volume normalization enabled" else "Volume normalization off")
        }
    }

    fun setEqEnabled(enabled: Boolean) {
        viewModelScope.launch {
            app.store.setEqEnabled(enabled)
        }
    }

    fun selectEqPreset(presetId: String) {
        viewModelScope.launch {
            app.store.setEqPreset(presetId)
        }
    }

    fun setEqBand(index: Int, gainDb: Float) {
        viewModelScope.launch {
            app.store.setEqBand(index, gainDb)
        }
    }

    fun setBassBoostPercent(percent: Int) {
        viewModelScope.launch {
            app.store.setBassBoostPercent(percent)
        }
    }

    fun setAudioBoostDb(db: Float) {
        viewModelScope.launch {
            app.store.setAudioBoostDb(db)
        }
    }

    fun resetAudioEffects() {
        viewModelScope.launch {
            app.store.resetAudioEffects()
            _toasts.tryEmit("Equalizer and audio boost reset")
        }
    }

    fun clearListeningStats() {
        viewModelScope.launch {
            app.store.clearListeningStats()
            _toasts.tryEmit("Cleared local listening stats")
        }
    }

    fun clearAudioCache() {
        viewModelScope.launch {
            app.audioResolver.clearCaches()
            _ui.update {
                it.copy(
                    cacheStats = app.audioResolver.cacheStats(),
                    diskCacheStats = app.audioResolver.diskCacheStats()
                )
            }
            _toasts.tryEmit("Cleared audio cache")
        }
    }

    fun checkForUpdates(silent: Boolean = false) {
        if (_updateState.value.status == UpdateCheckStatus.DOWNLOADING) return
        updateJob?.cancel()
        updateJob = viewModelScope.launch {
            val currentVer = AppUpdater.cleanCurrentVersion()
            if (!silent) {
                _updateState.update {
                    it.copy(
                        currentVersion = currentVer,
                        status = UpdateCheckStatus.CHECKING,
                        errorMessage = null
                    )
                }
            }
            app.appUpdater.fetchLatestRelease(currentVer)
                .onSuccess { candidate ->
                    latestReleaseCandidate = candidate
                    if (candidate == null) {
                        pendingOpenUpdateDialog = false
                        _updateState.update {
                            it.copy(
                                currentVersion = currentVer,
                                status = UpdateCheckStatus.UP_TO_DATE,
                                latestVersion = null,
                                forceShowDialog = false,
                                errorMessage = null
                            )
                        }
                        if (!silent) _toasts.tryEmit("PulsePlay v$currentVer is up to date")
                    } else {
                        val openNow = !silent || pendingOpenUpdateDialog
                        pendingOpenUpdateDialog = false
                        _updateState.update {
                            it.copy(
                                currentVersion = currentVer,
                                status = UpdateCheckStatus.AVAILABLE,
                                latestVersion = candidate.version,
                                releaseUrl = candidate.releaseUrl,
                                releaseNotes = candidate.releaseNotes,
                                assetSizeBytes = candidate.assetSizeBytes,
                                downloadedBytes = 0L,
                                forceShowDialog = openNow || it.forceShowDialog,
                                errorMessage = null
                            )
                        }
                        UpdateNotifier.notifyIfNewVersion(app, candidate.version, candidate.releaseNotes)
                        if (!silent) _toasts.tryEmit("Update v${candidate.version} available")
                    }
                }
                .onFailure { err ->
                    if (!silent) {
                        val msg = err.localizedMessage ?: "Update check failed"
                        _updateState.update {
                            it.copy(
                                currentVersion = currentVer,
                                status = UpdateCheckStatus.ERROR,
                                errorMessage = msg
                            )
                        }
                        _toasts.tryEmit(msg)
                    }
                }
        }
    }

    fun downloadAndInstallUpdate() {
        val candidate = latestReleaseCandidate
        if (candidate == null) {
            checkForUpdates(silent = false)
            return
        }
        if (_updateState.value.status == UpdateCheckStatus.DOWNLOADING) return
        UpdateNotifier.cancelNotification(app)
        updateJob?.cancel()
        updateJob = viewModelScope.launch {
            _updateState.update {
                it.copy(
                    status = UpdateCheckStatus.DOWNLOADING,
                    downloadedBytes = 0L,
                    assetSizeBytes = candidate.assetSizeBytes,
                    errorMessage = null
                )
            }
            val result = app.appUpdater.downloadVerifiedApk(candidate) { downloaded, total ->
                _updateState.update {
                    it.copy(
                        downloadedBytes = downloaded,
                        assetSizeBytes = if (total > 0L) total else it.assetSizeBytes
                    )
                }
            }
            result.onSuccess { apkFile ->
                _updateState.update {
                    it.copy(
                        status = UpdateCheckStatus.READY_TO_INSTALL,
                        downloadedApkPath = apkFile.absolutePath,
                        downloadedBytes = apkFile.length(),
                        assetSizeBytes = apkFile.length(),
                        errorMessage = null
                    )
                }
                installDownloadedUpdate()
            }.onFailure { err ->
                val msg = err.localizedMessage ?: "Update download failed"
                _updateState.update {
                    it.copy(
                        status = UpdateCheckStatus.ERROR,
                        errorMessage = msg
                    )
                }
                _toasts.tryEmit(msg)
            }
        }
    }

    fun installDownloadedUpdate() {
        val path = _updateState.value.downloadedApkPath ?: return
        val file = File(path)
        when (app.appUpdater.launchApkInstaller(file)) {
            InstallLaunchOutcome.LAUNCHED -> {
                _updateState.update { it.copy(status = UpdateCheckStatus.READY_TO_INSTALL, errorMessage = null) }
            }
            InstallLaunchOutcome.NEEDS_PERMISSION -> {
                _updateState.update {
                    it.copy(
                        status = UpdateCheckStatus.NEEDS_INSTALL_PERMISSION,
                        errorMessage = "Allow \"Install unknown apps\" for PulsePlay, then tap Install."
                    )
                }
                app.appUpdater.openInstallPermissionSettings()
            }
            InstallLaunchOutcome.FAILED -> {
                val msg = "Could not open Android package installer"
                _updateState.update { it.copy(status = UpdateCheckStatus.ERROR, errorMessage = msg) }
                _toasts.tryEmit(msg)
            }
        }
    }

    fun openInstallPermissionSettings() {
        app.appUpdater.openInstallPermissionSettings()
    }

    fun openUpdateDialog() {
        if (_updateState.value.hasActiveUpdate) {
            _updateState.update { it.copy(forceShowDialog = true) }
        } else {
            pendingOpenUpdateDialog = true
            checkForUpdates(silent = false)
        }
    }

    fun dismissUpdateDialog() {
        val version = _updateState.value.latestVersion
        _updateState.update {
            it.copy(
                dismissedDialogVersion = version ?: it.dismissedDialogVersion,
                dismissedBannerVersion = version ?: it.dismissedBannerVersion,
                forceShowDialog = false
            )
        }
    }

    fun dismissUpdateBanner() {
        val version = _updateState.value.latestVersion ?: return
        _updateState.update { it.copy(dismissedBannerVersion = version) }
    }
}
