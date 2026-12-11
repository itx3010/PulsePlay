package com.pulseplay.android.playback

import android.content.ComponentName
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import androidx.core.graphics.drawable.toBitmap
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import coil.ImageLoader
import coil.request.ImageRequest
import coil.request.SuccessResult
import com.pulseplay.android.data.audio.SkipSegment
import com.pulseplay.android.data.audio.SkippedSegmentNotice
import com.pulseplay.android.data.audio.SponsorBlockClient
import com.pulseplay.android.data.audio.YouTubeAudioResolver
import com.pulseplay.android.data.catalog.DeezerCatalogClient
import com.pulseplay.android.data.model.RepeatMode
import com.pulseplay.android.data.model.ResolvedAudioStream
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.stats.ListeningStatsEngine
import com.pulseplay.android.data.store.PulseStore
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.guava.await
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.util.UUID
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.random.Random

data class PlaybackUiState(
    val currentTrack: Track? = null,
    val queue: List<Track> = emptyList(),
    val currentIndex: Int = -1,
    val isPlaying: Boolean = false,
    val isBuffering: Boolean = false,
    val isResolving: Boolean = false,
    val isAutoplayLoading: Boolean = false,
    val positionMs: Long = 0L,
    val durationMs: Long = 0L,
    val shuffleEnabled: Boolean = false,
    val repeatMode: RepeatMode = RepeatMode.OFF,
    val errorMessage: String? = null,
    val isPreviewFallback: Boolean = false,
    val isAutoRetryingPreview: Boolean = false,
    val previewFallbackReason: String? = null,
    val dynamicAccentRgb: Triple<Int, Int, Int>? = null,
    val bitrateKbps: Int = 0,
    val skipSegments: List<SkipSegment> = emptyList(),
    val lastSkippedSegment: SkippedSegmentNotice? = null
)

class PlaybackController(
    private val context: Context,
    private val audioResolver: YouTubeAudioResolver,
    private val catalog: DeezerCatalogClient,
    private val sponsorBlockClient: SponsorBlockClient,
    private val store: PulseStore,
    private val imageLoader: ImageLoader
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private val _state = MutableStateFlow(PlaybackUiState())
    val state: StateFlow<PlaybackUiState> = _state.asStateFlow()

    private val connectMutex = Mutex()
    private var controller: MediaController? = null
    private var resolveJob: Job? = null
    private var previewAutoRetryJob: Job? = null
    private var upcomingPrefetchJob: Job? = null
    private var connectJob: Job? = null
    private var accentJob: Job? = null
    private var sponsorJob: Job? = null
    private var autoplayJob: Job? = null
    private var prebufferedNext: PrebufferedNextTrack? = null
    private var currentSourceIsPreview: Boolean = false
    private var hasRetriedStreamForCurrentTrack: Boolean = false
    private var playbackToken: Long = 0L
    private val ignoredSegmentUuids = HashSet<String>()

    private var statsSessionId: String = ""
    private var statsSessionTrack: Track? = null
    private var statsAccumulatedMs: Long = 0L
    private var statsLastTickWallMs: Long = 0L
    private var statsLastFlushedSec: Int = 0

    internal data class PrebufferedNextTrack(
        val queueIndex: Int,
        val track: Track,
        val streamUrl: String,
        val videoId: String,
        val bitrateKbps: Int,
        val durationMs: Long,
        val stream: ResolvedAudioStream? = null
    )

    internal companion object {
        private const val SKIP_NOTICE_DURATION_MS = 6_000L
        private const val STATS_CHECKPOINT_INTERVAL_SEC = 20
        internal const val PREVIEW_AUTO_RETRY_DELAY_MS = 2_500L
        internal const val MAX_PLAYLIST_PRELOAD_AHEAD = 3
        internal const val UPCOMING_PRELOAD_START_DELAY_MS = 1_200L
        internal const val UPCOMING_RESOLVE_GAP_MS = 450L

        internal const val REASON_YOUTUBE_SIGN_IN = "YouTube asked for sign-in verification"
        internal const val REASON_YOUTUBE_RATE_LIMIT = "YouTube temporarily limited requests"
        internal const val REASON_STREAM_UNREACHABLE = "Full audio stream couldn't be reached"
        internal const val REASON_NO_FULL_MATCH = "No full audio match was found"
        internal const val REASON_STREAM_UNAVAILABLE = "Full stream unavailable right now"

        internal fun computeUpcomingIndices(
            queueSize: Int,
            currentIndex: Int,
            repeatMode: RepeatMode,
            shuffleEnabled: Boolean,
            maxCount: Int = MAX_PLAYLIST_PRELOAD_AHEAD
        ): List<Int> {
            if (queueSize <= 1 || currentIndex !in 0 until queueSize || maxCount <= 0) return emptyList()
            if (repeatMode == RepeatMode.ONE || shuffleEnabled) return emptyList()
            val out = ArrayList<Int>(maxCount)
            for (offset in 1..maxCount) {
                val candidate = currentIndex + offset
                val resolvedIdx = when {
                    candidate < queueSize -> candidate
                    repeatMode == RepeatMode.ALL -> candidate % queueSize
                    else -> break
                }
                if (resolvedIdx == currentIndex || resolvedIdx in out) break
                out.add(resolvedIdx)
            }
            return out
        }

        internal fun shouldPromotePrebufferedNext(
            prebuffered: PrebufferedNextTrack?,
            targetIndex: Int,
            targetTrack: Track?,
            mediaItemCount: Int,
            currentMediaItemIndex: Int
        ): Boolean =
            prebuffered != null &&
                targetTrack != null &&
                prebuffered.queueIndex == targetIndex &&
                prebuffered.track.id == targetTrack.id &&
                mediaItemCount > 1 &&
                currentMediaItemIndex == 0

        internal fun selectPreviewFallbackUrl(
            track: Track?,
            currentSourceIsPreview: Boolean
        ): String? {
            if (track == null || currentSourceIsPreview) return null
            return track.previewUrl.takeIf { it.isNotBlank() }
        }

        internal fun shouldRetryFreshStreamResolution(
            track: Track?,
            currentSourceIsPreview: Boolean,
            hasRetriedStream: Boolean
        ): Boolean = track != null && !currentSourceIsPreview && !hasRetriedStream

        internal fun shouldAutoRetryPreviewFallback(
            track: Track?,
            isPreviewFallback: Boolean,
            hasRetriedStream: Boolean
        ): Boolean = track != null && isPreviewFallback && !hasRetriedStream

        internal fun computeUpgradeResumePositionMs(
            currentPositionMs: Long,
            fullDurationMs: Long
        ): Long {
            if (currentPositionMs <= 0L) return 0L
            if (fullDurationMs <= 0L) return currentPositionMs
            val safeMax = (fullDurationMs - 1_500L).coerceAtLeast(0L)
            return currentPositionMs.coerceIn(0L, safeMax)
        }

        internal fun classifyPreviewFallbackReason(error: Throwable?): String {
            val chain = generateSequence(error) { it.cause }.take(8).toList()
            val classNames = chain.joinToString(" ") { it::class.java.simpleName }.lowercase()
            val messages = chain.mapNotNull { it.message }.joinToString(" ").lowercase()

            return when {
                classNames.contains("signinconfirmnotbot") ||
                    classNames.contains("agerestricted") ||
                    messages.contains("not a bot") ||
                    messages.contains("login_required") ||
                    messages.contains("sign in to confirm") -> REASON_YOUTUBE_SIGN_IN
                messages.contains("429") ||
                    messages.contains("too many requests") ||
                    messages.contains("rate limit") -> REASON_YOUTUBE_RATE_LIMIT
                messages.contains("no matching youtube") ||
                    messages.contains("no direct playable") -> REASON_NO_FULL_MATCH
                chain.any { it is java.io.IOException } ||
                    messages.contains("timeout") ||
                    messages.contains("unable to resolve host") ||
                    messages.contains("http 403") ||
                    messages.contains("http 404") ||
                    messages.contains("http 410") ||
                    messages.contains("response code: 403") ||
                    messages.contains("response code: 404") ||
                    messages.contains("response code: 410") -> REASON_STREAM_UNREACHABLE
                else -> REASON_STREAM_UNAVAILABLE
            }
        }
    }

    private val playerListener = object : Player.Listener {
        override fun onIsPlayingChanged(isPlaying: Boolean) {
            if (!isPlaying) {
                statsLastTickWallMs = 0L
                flushListeningSession(force = true)
            }
            _state.update { it.copy(isPlaying = isPlaying) }
        }

        override fun onPlaybackStateChanged(playbackState: Int) {
            when (playbackState) {
                Player.STATE_BUFFERING -> _state.update { it.copy(isBuffering = true) }
                Player.STATE_READY -> {
                    val dur = controller?.duration?.takeIf { it > 0L } ?: _state.value.currentTrack?.durationMs ?: 0L
                    _state.update { it.copy(isBuffering = false, durationMs = dur) }
                }
                Player.STATE_ENDED -> {
                    _state.update { it.copy(isPlaying = false, isBuffering = false) }
                    onTrackEnded()
                }
                Player.STATE_IDLE -> _state.update { it.copy(isBuffering = false) }
            }
        }

        override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) {
            if (reason != Player.MEDIA_ITEM_TRANSITION_REASON_AUTO) return
            val promoted = prebufferedNext ?: return
            val mc = controller ?: return
            if (mediaItem?.mediaId != promoted.track.id) return
            promotePrebufferedNext(promoted, mc, seekToQueuedItem = false)
        }

        override fun onPlayerError(error: PlaybackException) {
            val promoted = prebufferedNext
            if (promoted != null && controller?.currentMediaItemIndex == 1) {
                prebufferedNext = null
                currentSourceIsPreview = false
                hasRetriedStreamForCurrentTrack = false
                _state.update {
                    it.copy(
                        currentTrack = promoted.track,
                        currentIndex = promoted.queueIndex,
                        positionMs = 0L,
                        durationMs = promoted.durationMs
                    )
                }
            }
            val track = _state.value.currentTrack
            val wasPreview = currentSourceIsPreview
            val token = playbackToken
            if (shouldRetryFreshStreamResolution(track, wasPreview, hasRetriedStreamForCurrentTrack)) {
                hasRetriedStreamForCurrentTrack = true
                retryFreshStreamOrFallback(track!!, token, error)
                return
            }
            if (track != null && !wasPreview) {
                scope.launch { audioResolver.invalidateCachedStream(track) }
            }
            val fallbackUrl = selectPreviewFallbackUrl(track, wasPreview)
            if (track != null && fallbackUrl != null) {
                playPreviewFallback(track, fallbackUrl, classifyPreviewFallbackReason(error), token)
                return
            }
            _state.update {
                it.copy(
                    isPlaying = false,
                    isBuffering = false,
                    isResolving = false,
                    isPreviewFallback = false,
                    isAutoRetryingPreview = false,
                    previewFallbackReason = null,
                    errorMessage = "Playback failed: ${error.localizedMessage ?: "Audio stream unavailable"}"
                )
            }
        }
    }

    init {
        startProgressTicker()
    }

    fun connectIfNeeded() {
        if (controller != null || connectJob?.isActive == true) return
        connectJob = scope.launch {
            runCatching { ensureController() }
        }
    }

    private suspend fun ensureController(): MediaController {
        controller?.let { return it }
        return connectMutex.withLock {
            controller?.let { return@withLock it }
            val token = SessionToken(context, ComponentName(context, PulsePlaybackService::class.java))
            val mc = MediaController.Builder(context, token).buildAsync().await()
            mc.addListener(playerListener)
            controller = mc
            mc
        }
    }

    fun playTrackList(tracks: List<Track>, startIndex: Int = 0, shuffle: Boolean = false) {
        if (tracks.isEmpty()) return
        autoplayJob?.cancel()
        clearPrebufferedNext(removeFromPlayer = true)
        val safeIdx = startIndex.coerceIn(0, tracks.lastIndex)
        _state.update {
            it.copy(
                queue = tracks,
                currentIndex = safeIdx,
                shuffleEnabled = shuffle,
                isAutoplayLoading = false,
                errorMessage = null
            )
        }
        loadAndPlayIndex(safeIdx)
    }

    fun playSingleTrack(track: Track) {
        val currentQueue = _state.value.queue
        val existingIdx = currentQueue.indexOfFirst { it.id == track.id }
        if (existingIdx >= 0) {
            loadAndPlayIndex(existingIdx)
        } else {
            val nextQueue = listOf(track) + currentQueue.take(49)
            playTrackList(nextQueue, startIndex = 0, shuffle = _state.value.shuffleEnabled)
        }
    }

    fun startTrackRadio(seed: Track, onComplete: (Int) -> Unit = {}) {
        playTrackList(listOf(seed), startIndex = 0, shuffle = false)
        val token = playbackToken
        autoplayJob?.cancel()
        _state.update { it.copy(isAutoplayLoading = true) }
        autoplayJob = scope.launch {
            val related = runCatching {
                catalog.getRelatedTracksForSeed(seed, listOf(seed), limit = 18)
            }.getOrDefault(emptyList())
            if (token != playbackToken) return@launch
            if (related.isNotEmpty()) {
                _state.update { current ->
                    val existingIds = current.queue.mapTo(HashSet()) { it.id }
                    val unique = related.filter { existingIds.add(it.id) }
                    current.copy(queue = current.queue + unique, isAutoplayLoading = false)
                }
                if (token == playbackToken && !_state.value.isResolving && !currentSourceIsPreview) {
                    scheduleUpcomingPreload(token)
                }
            } else {
                _state.update { it.copy(isAutoplayLoading = false) }
            }
            onComplete(related.size)
        }
    }

    fun addToQueue(track: Track) {
        val wasAtEnd = _state.value.let { it.currentIndex >= 0 && it.currentIndex == it.queue.lastIndex }
        _state.update { s ->
            if (s.queue.any { it.id == track.id }) s
            else s.copy(queue = s.queue + track)
        }
        if (wasAtEnd && !_state.value.isResolving && !currentSourceIsPreview) {
            scheduleUpcomingPreload(playbackToken)
        }
    }

    fun togglePlayPause() {
        val mc = controller
        val current = _state.value.currentTrack
        if (mc == null || mc.mediaItemCount == 0) {
            if (current != null && _state.value.currentIndex >= 0) {
                loadAndPlayIndex(_state.value.currentIndex)
            }
            return
        }
        if (mc.isPlaying) {
            mc.pause()
        } else {
            if (mc.playbackState == Player.STATE_ENDED) {
                mc.seekTo(0L)
            }
            mc.play()
        }
    }

    fun seekTo(positionMs: Long) {
        val mc = controller ?: return
        val maxDur = _state.value.durationMs.coerceAtLeast(1L)
        val clamped = positionMs.coerceIn(0L, maxDur)
        mc.seekTo(clamped)
        _state.update { it.copy(positionMs = clamped) }
    }

    fun undoLastSponsorSkip() {
        val notice = _state.value.lastSkippedSegment ?: return
        ignoredSegmentUuids.add(notice.uuid)
        seekTo(notice.fromPositionMs)
        _state.update { it.copy(lastSkippedSegment = null) }
    }

    fun dismissSponsorSkipNotice() {
        _state.update { it.copy(lastSkippedSegment = null) }
    }

    fun skipNext() {
        val s = _state.value
        if (s.queue.isEmpty()) return
        val nextIdx = computeNextIndex(s, manual = true) ?: return
        val mc = controller
        val promoted = prebufferedNext
        if (
            mc != null &&
            shouldPromotePrebufferedNext(
                prebuffered = promoted,
                targetIndex = nextIdx,
                targetTrack = s.queue.getOrNull(nextIdx),
                mediaItemCount = mc.mediaItemCount,
                currentMediaItemIndex = mc.currentMediaItemIndex
            )
        ) {
            promotePrebufferedNext(promoted!!, mc, seekToQueuedItem = true)
            return
        }
        loadAndPlayIndex(nextIdx)
    }

    fun skipPrevious() {
        val s = _state.value
        if (s.queue.isEmpty()) return
        if (s.positionMs > 3500L) {
            seekTo(0L)
            return
        }
        val prevIdx = if (s.currentIndex > 0) s.currentIndex - 1 else s.queue.lastIndex
        loadAndPlayIndex(prevIdx)
    }

    fun playFromQueueIndex(index: Int) {
        val s = _state.value
        if (index !in s.queue.indices) return
        loadAndPlayIndex(index)
    }

    fun toggleShuffle() {
        _state.update { it.copy(shuffleEnabled = !it.shuffleEnabled) }
        clearPrebufferedNext(removeFromPlayer = true)
        if (_state.value.currentTrack != null && !_state.value.isResolving && !currentSourceIsPreview) {
            scheduleUpcomingPreload(playbackToken)
        }
    }

    fun cycleRepeatMode() {
        _state.update { s ->
            val next = when (s.repeatMode) {
                RepeatMode.OFF -> RepeatMode.ALL
                RepeatMode.ALL -> RepeatMode.ONE
                RepeatMode.ONE -> RepeatMode.OFF
            }
            s.copy(repeatMode = next)
        }
        clearPrebufferedNext(removeFromPlayer = true)
        if (_state.value.currentTrack != null && !_state.value.isResolving && !currentSourceIsPreview) {
            scheduleUpcomingPreload(playbackToken)
        }
    }

    fun clearError() {
        _state.update { it.copy(errorMessage = null) }
    }

    fun retryCurrentTrackFullStream() {
        val s = _state.value
        val idx = s.currentIndex
        if (s.currentTrack == null || idx !in s.queue.indices) return
        loadAndPlayIndex(idx, forceRefreshStream = true)
    }

    private fun onTrackEnded() {
        statsLastTickWallMs = 0L
        flushListeningSession(force = true)
        val s = _state.value
        if (s.repeatMode == RepeatMode.ONE) {
            beginListeningSession(s.currentTrack)
            ignoredSegmentUuids.clear()
            seekTo(0L)
            controller?.play()
            return
        }
        val nextIdx = computeNextIndex(s, manual = false)
        if (nextIdx != null) {
            loadAndPlayIndex(nextIdx)
            return
        }
        val seed = s.currentTrack
        if (seed != null && store.settings.value.autoplayEnabled && !s.isAutoplayLoading) {
            triggerEndlessAutoplay(seed, s.queue)
        }
    }

    private fun triggerEndlessAutoplay(seed: Track, snapshotQueue: List<Track>) {
        val token = playbackToken
        autoplayJob?.cancel()
        _state.update { it.copy(isAutoplayLoading = true) }
        autoplayJob = scope.launch {
            val fresh = runCatching {
                catalog.getRelatedTracksForSeed(seed, snapshotQueue, limit = 15)
            }.getOrDefault(emptyList())
            if (token != playbackToken) return@launch
            if (fresh.isEmpty()) {
                _state.update { it.copy(isAutoplayLoading = false) }
                return@launch
            }
            val startIndex = _state.value.queue.size
            _state.update { current ->
                current.copy(queue = current.queue + fresh, isAutoplayLoading = false)
            }
            loadAndPlayIndex(startIndex)
        }
    }

    private fun computeNextIndex(s: PlaybackUiState, manual: Boolean): Int? {
        if (s.queue.isEmpty()) return null
        if (s.queue.size == 1) {
            return if (s.repeatMode != RepeatMode.OFF || manual) 0 else null
        }
        if (s.shuffleEnabled) {
            var pick = Random.nextInt(s.queue.size)
            if (pick == s.currentIndex) pick = (pick + 1) % s.queue.size
            return pick
        }
        val candidate = s.currentIndex + 1
        return when {
            candidate < s.queue.size -> candidate
            s.repeatMode == RepeatMode.ALL || manual -> 0
            else -> null
        }
    }

    private fun loadAndPlayIndex(index: Int, forceRefreshStream: Boolean = false) {
        val queue = _state.value.queue
        val track = queue.getOrNull(index) ?: return

        statsLastTickWallMs = 0L
        flushListeningSession(force = true)
        beginListeningSession(track)

        val token = ++playbackToken
        resolveJob?.cancel()
        previewAutoRetryJob?.cancel()
        sponsorJob?.cancel()
        clearPrebufferedNext(removeFromPlayer = true)
        ignoredSegmentUuids.clear()
        currentSourceIsPreview = false
        hasRetriedStreamForCurrentTrack = forceRefreshStream

        _state.update {
            it.copy(
                currentTrack = track,
                currentIndex = index,
                isResolving = true,
                isBuffering = true,
                positionMs = 0L,
                durationMs = track.durationMs,
                errorMessage = null,
                isPreviewFallback = false,
                isAutoRetryingPreview = false,
                previewFallbackReason = null,
                skipSegments = emptyList(),
                lastSkippedSegment = null
            )
        }

        extractAdaptiveAccent(track.image)

        resolveJob = scope.launch {
            val mc = runCatching { ensureController() }.getOrElse { err ->
                if (token != playbackToken) return@launch
                _state.update {
                    it.copy(
                        isResolving = false,
                        isBuffering = false,
                        isPreviewFallback = false,
                        previewFallbackReason = null,
                        errorMessage = "Could not start playback service: ${err.localizedMessage}"
                    )
                }
                return@launch
            }

            if (forceRefreshStream) {
                audioResolver.invalidateCachedStream(track)
            }
            val resolved = audioResolver.resolveTrack(track, forceRefresh = forceRefreshStream)
            var isPreviewFallback = false
            var previewReason: String? = null
            var resolvedVideoId: String? = null
            var resolvedStream: ResolvedAudioStream? = null
            val (streamUrl, bitrate, resolvedDurMs) = resolved.fold(
                onSuccess = { stream ->
                    resolvedVideoId = stream.videoId
                    resolvedStream = stream
                    Triple(
                        stream.streamUrl,
                        stream.bitrateKbps,
                        if (stream.durationSec > 0L) stream.durationSec * 1000L else track.durationMs
                    )
                },
                onFailure = { err ->
                    if (track.previewUrl.isNotBlank()) {
                        isPreviewFallback = true
                        previewReason = classifyPreviewFallbackReason(err)
                        Triple(track.previewUrl, 128, 30_000L)
                    } else {
                        if (token == playbackToken) {
                            _state.update {
                                it.copy(
                                    isResolving = false,
                                    isBuffering = false,
                                    isPreviewFallback = false,
                                    previewFallbackReason = null,
                                    errorMessage = err.localizedMessage ?: "Could not resolve audio stream"
                                )
                            }
                        }
                        return@launch
                    }
                }
            )

            if (token != playbackToken) return@launch
            prepareAndPlayMediaItem(
                mc = mc,
                track = track,
                streamUrl = streamUrl,
                bitrate = bitrate,
                durationMs = resolvedDurMs,
                isPreview = isPreviewFallback,
                previewReason = previewReason
            )

            val fullStream = resolvedStream
            if (!isPreviewFallback && fullStream != null) {
                audioResolver.cacheStreamInBackground(track, fullStream)
            }

            if (shouldAutoRetryPreviewFallback(track, isPreviewFallback, hasRetriedStreamForCurrentTrack)) {
                scheduleAutoRetryFromPreview(track, token)
            } else if (!isPreviewFallback) {
                scheduleUpcomingPreload(token)
            }

            val vid = resolvedVideoId
            if (!isPreviewFallback && !vid.isNullOrBlank() && store.settings.value.sponsorblockEnabled) {
                sponsorJob = launch {
                    val segments = sponsorBlockClient.getSegments(vid)
                    if (token == playbackToken) {
                        _state.update { it.copy(skipSegments = segments) }
                    }
                }
            }

            launch(Dispatchers.IO) { store.recordPlayedTrack(track) }
        }
    }

    private fun scheduleAutoRetryFromPreview(track: Track, token: Long) {
        previewAutoRetryJob?.cancel()
        hasRetriedStreamForCurrentTrack = true
        previewAutoRetryJob = scope.launch {
            delay(PREVIEW_AUTO_RETRY_DELAY_MS)
            if (token != playbackToken || !currentSourceIsPreview) return@launch
            _state.update { it.copy(isAutoRetryingPreview = true) }

            audioResolver.invalidateCachedStream(track)
            val resolved = audioResolver.resolveTrack(track, forceRefresh = true)
            if (token != playbackToken || !currentSourceIsPreview) return@launch

            resolved.fold(
                onSuccess = { stream ->
                    val mc = runCatching { ensureController() }.getOrNull()
                    if (mc == null || token != playbackToken || !currentSourceIsPreview) {
                        if (token == playbackToken) {
                            _state.update { it.copy(isAutoRetryingPreview = false) }
                        }
                        return@launch
                    }
                    val durMs = if (stream.durationSec > 0L) stream.durationSec * 1000L else track.durationMs
                    val resumeMs = computeUpgradeResumePositionMs(mc.currentPosition, durMs)
                    val wasPlaying = mc.isPlaying
                    prepareAndPlayMediaItem(
                        mc = mc,
                        track = track,
                        streamUrl = stream.streamUrl,
                        bitrate = stream.bitrateKbps,
                        durationMs = durMs,
                        isPreview = false,
                        previewReason = null,
                        startPositionMs = resumeMs,
                        playWhenReady = wasPlaying
                    )
                    audioResolver.cacheStreamInBackground(track, stream)
                    val vid = stream.videoId
                    if (vid.isNotBlank() && store.settings.value.sponsorblockEnabled) {
                        sponsorJob = launch {
                            val segments = sponsorBlockClient.getSegments(vid)
                            if (token == playbackToken) {
                                _state.update { it.copy(skipSegments = segments) }
                            }
                        }
                    }
                    scheduleUpcomingPreload(token)
                },
                onFailure = { err ->
                    if (token == playbackToken) {
                        _state.update {
                            it.copy(
                                isAutoRetryingPreview = false,
                                previewFallbackReason = classifyPreviewFallbackReason(err)
                            )
                        }
                    }
                }
            )
        }
    }

    private fun retryFreshStreamOrFallback(track: Track, token: Long, originalError: Throwable) {
        resolveJob?.cancel()
        previewAutoRetryJob?.cancel()
        sponsorJob?.cancel()
        _state.update {
            it.copy(
                isPlaying = false,
                isResolving = true,
                isBuffering = true,
                isPreviewFallback = false,
                isAutoRetryingPreview = false,
                previewFallbackReason = null,
                errorMessage = null,
                skipSegments = emptyList(),
                lastSkippedSegment = null
            )
        }
        resolveJob = scope.launch {
            audioResolver.invalidateCachedStream(track)
            val mc = runCatching { ensureController() }.getOrElse { err ->
                if (token != playbackToken) return@launch
                _state.update {
                    it.copy(
                        isPlaying = false,
                        isBuffering = false,
                        isResolving = false,
                        isPreviewFallback = false,
                        previewFallbackReason = null,
                        errorMessage = "Could not start playback service: ${err.localizedMessage}"
                    )
                }
                return@launch
            }

            val resolved = audioResolver.resolveTrack(track, forceRefresh = true)
            if (token != playbackToken) return@launch

            resolved.fold(
                onSuccess = { stream ->
                    val durMs = if (stream.durationSec > 0L) stream.durationSec * 1000L else track.durationMs
                    prepareAndPlayMediaItem(
                        mc = mc,
                        track = track,
                        streamUrl = stream.streamUrl,
                        bitrate = stream.bitrateKbps,
                        durationMs = durMs,
                        isPreview = false,
                        previewReason = null
                    )
                    audioResolver.cacheStreamInBackground(track, stream)
                    val vid = stream.videoId
                    if (vid.isNotBlank() && store.settings.value.sponsorblockEnabled) {
                        sponsorJob = launch {
                            val segments = sponsorBlockClient.getSegments(vid)
                            if (token == playbackToken) {
                                _state.update { it.copy(skipSegments = segments) }
                            }
                        }
                    }
                    scheduleUpcomingPreload(token)
                },
                onFailure = { retryErr ->
                    val fallbackUrl = selectPreviewFallbackUrl(track, currentSourceIsPreview = false)
                    if (fallbackUrl != null) {
                        prepareAndPlayMediaItem(
                            mc = mc,
                            track = track,
                            streamUrl = fallbackUrl,
                            bitrate = 128,
                            durationMs = 30_000L,
                            isPreview = true,
                            previewReason = classifyPreviewFallbackReason(retryErr)
                        )
                    } else {
                        _state.update {
                            it.copy(
                                isPlaying = false,
                                isBuffering = false,
                                isResolving = false,
                                isPreviewFallback = false,
                                previewFallbackReason = null,
                                errorMessage = retryErr.localizedMessage
                                    ?: originalError.localizedMessage
                                    ?: "Audio stream unavailable"
                            )
                        }
                    }
                }
            )
        }
    }

    private fun playPreviewFallback(
        track: Track,
        previewUrl: String,
        reason: String,
        expectedToken: Long = playbackToken
    ) {
        if (expectedToken != playbackToken) return
        resolveJob?.cancel()
        previewAutoRetryJob?.cancel()
        sponsorJob?.cancel()
        currentSourceIsPreview = true
        _state.update {
            it.copy(
                isResolving = false,
                isBuffering = true,
                positionMs = 0L,
                durationMs = 30_000L,
                errorMessage = null,
                isPreviewFallback = true,
                isAutoRetryingPreview = false,
                previewFallbackReason = reason,
                skipSegments = emptyList(),
                lastSkippedSegment = null
            )
        }
        resolveJob = scope.launch {
            val mc = runCatching { ensureController() }.getOrElse { err ->
                if (expectedToken != playbackToken) return@launch
                _state.update {
                    it.copy(
                        isPlaying = false,
                        isBuffering = false,
                        isResolving = false,
                        isPreviewFallback = false,
                        isAutoRetryingPreview = false,
                        previewFallbackReason = null,
                        errorMessage = "Playback failed: ${err.localizedMessage ?: "Audio stream unavailable"}"
                    )
                }
                return@launch
            }
            if (expectedToken != playbackToken) return@launch
            prepareAndPlayMediaItem(
                mc = mc,
                track = track,
                streamUrl = previewUrl,
                bitrate = 128,
                durationMs = 30_000L,
                isPreview = true,
                previewReason = reason
            )
        }
    }

    private fun buildMediaItem(track: Track, streamUrl: String): MediaItem {
        val metadata = MediaMetadata.Builder()
            .setTitle(track.title)
            .setArtist(track.artist)
            .setAlbumTitle(track.album)
            .apply {
                if (track.image.isNotBlank()) {
                    setArtworkUri(Uri.parse(track.image))
                }
            }
            .build()

        return MediaItem.Builder()
            .setMediaId(track.id)
            .setUri(streamUrl)
            .setMediaMetadata(metadata)
            .build()
    }

    private fun clearPrebufferedNext(removeFromPlayer: Boolean) {
        upcomingPrefetchJob?.cancel()
        upcomingPrefetchJob = null
        prebufferedNext = null
        if (!removeFromPlayer) return
        val mc = controller ?: return
        val keepUntil = mc.currentMediaItemIndex + 1
        if (mc.mediaItemCount > keepUntil) {
            mc.removeMediaItems(keepUntil, mc.mediaItemCount)
        }
    }

    private fun promotePrebufferedNext(
        promoted: PrebufferedNextTrack,
        mc: MediaController,
        seekToQueuedItem: Boolean
    ) {
        statsLastTickWallMs = 0L
        flushListeningSession(force = true)
        beginListeningSession(promoted.track)

        val token = ++playbackToken
        resolveJob?.cancel()
        previewAutoRetryJob?.cancel()
        sponsorJob?.cancel()
        upcomingPrefetchJob?.cancel()
        upcomingPrefetchJob = null
        prebufferedNext = null
        ignoredSegmentUuids.clear()
        currentSourceIsPreview = false
        hasRetriedStreamForCurrentTrack = false

        if (seekToQueuedItem) {
            mc.seekTo(1, 0L)
            mc.play()
        }
        if (mc.mediaItemCount > 1 && mc.currentMediaItemIndex > 0) {
            mc.removeMediaItem(0)
        }

        val durMs = mc.duration.takeIf { it > 0L } ?: promoted.durationMs
        _state.update {
            it.copy(
                currentTrack = promoted.track,
                currentIndex = promoted.queueIndex,
                isResolving = false,
                isBuffering = false,
                positionMs = 0L,
                durationMs = durMs,
                bitrateKbps = promoted.bitrateKbps,
                errorMessage = null,
                isPreviewFallback = false,
                isAutoRetryingPreview = false,
                previewFallbackReason = null,
                skipSegments = emptyList(),
                lastSkippedSegment = null
            )
        }

        promoted.stream?.let { audioResolver.cacheStreamInBackground(promoted.track, it) }
        extractAdaptiveAccent(promoted.track.image)
        if (promoted.videoId.isNotBlank() && store.settings.value.sponsorblockEnabled) {
            sponsorJob = scope.launch {
                val segments = sponsorBlockClient.getSegments(promoted.videoId)
                if (token == playbackToken) {
                    _state.update { it.copy(skipSegments = segments) }
                }
            }
        }
        scope.launch(Dispatchers.IO) { store.recordPlayedTrack(promoted.track) }
        scheduleUpcomingPreload(token)
    }

    private fun scheduleUpcomingPreload(token: Long) {
        upcomingPrefetchJob?.cancel()
        upcomingPrefetchJob = scope.launch {
            delay(UPCOMING_PRELOAD_START_DELAY_MS)
            val snapshot = _state.value
            if (token != playbackToken || snapshot.isResolving || currentSourceIsPreview) return@launch

            val upcomingIndices = computeUpcomingIndices(
                queueSize = snapshot.queue.size,
                currentIndex = snapshot.currentIndex,
                repeatMode = snapshot.repeatMode,
                shuffleEnabled = snapshot.shuffleEnabled,
                maxCount = MAX_PLAYLIST_PRELOAD_AHEAD
            )
            if (upcomingIndices.isEmpty()) {
                clearPrebufferedNext(removeFromPlayer = true)
                return@launch
            }

            val nextIndex = upcomingIndices.first()
            val nextTrack = snapshot.queue.getOrNull(nextIndex) ?: return@launch
            val alreadyQueued = prebufferedNext?.let {
                it.queueIndex == nextIndex && it.track.id == nextTrack.id
            } == true

            if (!alreadyQueued) {
                val resolved = audioResolver.resolveTrack(
                    track = nextTrack,
                    forceRefresh = false,
                    isBackgroundPrefetch = true
                )
                val stream = resolved.getOrNull()
                val latest = _state.value
                val mc = controller
                if (
                    stream != null &&
                    token == playbackToken &&
                    !latest.isResolving &&
                    !currentSourceIsPreview &&
                    latest.currentIndex == snapshot.currentIndex &&
                    latest.repeatMode == snapshot.repeatMode &&
                    latest.shuffleEnabled == snapshot.shuffleEnabled &&
                    latest.queue.getOrNull(nextIndex)?.id == nextTrack.id &&
                    mc != null &&
                    mc.mediaItemCount >= 1 &&
                    mc.currentMediaItemIndex == 0 &&
                    mc.currentMediaItem?.mediaId == latest.currentTrack?.id
                ) {
                    if (mc.mediaItemCount > 1) {
                        mc.removeMediaItems(1, mc.mediaItemCount)
                    }
                    val nextMediaItem = buildMediaItem(nextTrack, stream.streamUrl)
                    mc.addMediaItem(nextMediaItem)
                    val durMs = if (stream.durationSec > 0L) stream.durationSec * 1000L else nextTrack.durationMs
                    prebufferedNext = PrebufferedNextTrack(
                        queueIndex = nextIndex,
                        track = nextTrack,
                        streamUrl = stream.streamUrl,
                        videoId = stream.videoId,
                        bitrateKbps = stream.bitrateKbps,
                        durationMs = durMs,
                        stream = stream
                    )
                }
            }

            val laterTracks = upcomingIndices.drop(1).mapNotNull { _state.value.queue.getOrNull(it) }
            if (laterTracks.isNotEmpty() && token == playbackToken && !_state.value.isResolving) {
                audioResolver.prefetchTracksSerially(
                    tracks = laterTracks,
                    maxCount = laterTracks.size,
                    settleDelayMs = UPCOMING_RESOLVE_GAP_MS,
                    interTrackDelayMs = UPCOMING_RESOLVE_GAP_MS,
                    shouldContinue = { token == playbackToken && !_state.value.isResolving }
                )
            }
        }
    }

    private fun prepareAndPlayMediaItem(
        mc: MediaController,
        track: Track,
        streamUrl: String,
        bitrate: Int,
        durationMs: Long,
        isPreview: Boolean,
        previewReason: String? = null,
        startPositionMs: Long = 0L,
        playWhenReady: Boolean = true
    ) {
        currentSourceIsPreview = isPreview
        val mediaItem = buildMediaItem(track, streamUrl)

        if (startPositionMs > 0L) {
            mc.setMediaItem(mediaItem, startPositionMs)
        } else {
            mc.setMediaItem(mediaItem)
        }
        mc.prepare()
        if (playWhenReady) {
            mc.play()
        }

        _state.update {
            it.copy(
                isResolving = false,
                bitrateKbps = bitrate,
                durationMs = durationMs,
                positionMs = if (startPositionMs > 0L) startPositionMs else it.positionMs,
                isPreviewFallback = isPreview,
                isAutoRetryingPreview = false,
                previewFallbackReason = if (isPreview) previewReason else null
            )
        }
    }

    private fun beginListeningSession(track: Track?) {
        statsSessionId = UUID.randomUUID().toString()
        statsSessionTrack = track
        statsAccumulatedMs = 0L
        statsLastTickWallMs = 0L
        statsLastFlushedSec = 0
    }

    private fun flushListeningSession(force: Boolean) {
        val track = statsSessionTrack ?: return
        val sec = (statsAccumulatedMs / 1000L).toInt()
        if (sec < ListeningStatsEngine.MIN_FLUSH_SECONDS) return
        if (!force && statsLastFlushedSec > 0 && sec - statsLastFlushedSec < STATS_CHECKPOINT_INTERVAL_SEC) {
            return
        }
        if (sec <= statsLastFlushedSec) return
        statsLastFlushedSec = sec
        val sessionId = statsSessionId
        val event = ListeningStatsEngine.buildListeningEvent(track, sec, sessionId) ?: return
        scope.launch(Dispatchers.IO) {
            store.recordListeningEvent(event)
        }
    }

    private fun startProgressTicker() {
        scope.launch {
            while (isActive) {
                val nowWall = System.currentTimeMillis()
                val current = _state.value

                val notice = current.lastSkippedSegment
                if (notice != null && nowWall - notice.skippedAtMs >= SKIP_NOTICE_DURATION_MS) {
                    _state.update { it.copy(lastSkippedSegment = null) }
                }

                val mc = controller
                if (mc != null && mc.isPlaying) {
                    val pos = mc.currentPosition.coerceAtLeast(0L)
                    val dur = mc.duration.takeIf { it > 0L } ?: current.durationMs
                    _state.update { it.copy(positionMs = pos, durationMs = dur, isPlaying = true) }

                    if (current.currentTrack != null) {
                        if (statsLastTickWallMs > 0L) {
                            statsAccumulatedMs += (nowWall - statsLastTickWallMs).coerceIn(0L, 1_500L)
                        }
                        statsLastTickWallMs = nowWall
                        flushListeningSession(force = false)
                    }

                    if (store.settings.value.sponsorblockEnabled && current.skipSegments.isNotEmpty()) {
                        val activeSeg = SponsorBlockClient.findActiveSegment(
                            segments = current.skipSegments,
                            positionSec = pos / 1000.0,
                            ignoredUuids = ignoredSegmentUuids
                        )
                        if (activeSeg != null) {
                            ignoredSegmentUuids.add(activeSeg.uuid)
                            val targetMs = (activeSeg.endSec * 1000.0).toLong()
                            if (dur > 0L && targetMs >= dur - 500L) {
                                mc.pause()
                                onTrackEnded()
                            } else {
                                mc.seekTo(targetMs)
                                _state.update {
                                    it.copy(
                                        positionMs = targetMs,
                                        lastSkippedSegment = SkippedSegmentNotice(
                                            uuid = activeSeg.uuid,
                                            label = activeSeg.label,
                                            fromPositionMs = pos,
                                            toPositionMs = targetMs,
                                            skippedAtMs = nowWall
                                        )
                                    )
                                }
                            }
                        }
                    }
                } else {
                    if (statsLastTickWallMs > 0L) {
                        statsLastTickWallMs = 0L
                        flushListeningSession(force = true)
                    }
                    PulseAudioTelemetry.decayToIdle()
                }
                delay(250L)
            }
        }
    }

    private fun extractAdaptiveAccent(imageUrl: String) {
        accentJob?.cancel()
        if (imageUrl.isBlank()) {
            _state.update { it.copy(dynamicAccentRgb = null) }
            return
        }
        accentJob = scope.launch(Dispatchers.IO) {
            val rgb = runCatching {
                val req = ImageRequest.Builder(context)
                    .data(imageUrl)
                    .size(24, 24)
                    .allowHardware(false)
                    .build()
                val res = imageLoader.execute(req) as? SuccessResult ?: return@runCatching null
                val bmp = res.drawable.toBitmap(24, 24, Bitmap.Config.ARGB_8888)
                pickAccentFromBitmap(bmp)
            }.getOrNull()
            withContext(Dispatchers.Main.immediate) {
                _state.update { it.copy(dynamicAccentRgb = rgb) }
            }
        }
    }

    private fun pickAccentFromBitmap(bitmap: Bitmap): Triple<Int, Int, Int>? {
        var bestScore = -1f
        var bestRgb: Triple<Int, Int, Int>? = null
        val w = bitmap.width
        val h = bitmap.height
        for (y in 0 until h) {
            for (x in 0 until w) {
                val px = bitmap.getPixel(x, y)
                if (Color.alpha(px) < 180) continue
                val r = Color.red(px)
                val g = Color.green(px)
                val b = Color.blue(px)
                val rf = r / 255f
                val gf = g / 255f
                val bf = b / 255f
                val maxC = max(rf, max(gf, bf))
                val minC = min(rf, min(gf, bf))
                val lum = (maxC + minC) * 0.5f
                if (lum < 0.24f || lum > 0.85f) continue
                val sat = if (maxC == minC) 0f else (maxC - minC) / (1f - abs(2f * lum - 1f))
                if (sat < 0.28f) continue
                val score = sat * 1.6f + (1f - abs(lum - 0.56f))
                if (score > bestScore) {
                    bestScore = score
                    bestRgb = Triple(r, g, b)
                }
            }
        }
        return bestRgb
    }
}
