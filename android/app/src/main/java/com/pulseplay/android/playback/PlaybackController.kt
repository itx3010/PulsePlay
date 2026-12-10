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
import com.pulseplay.android.data.audio.YouTubeAudioResolver
import com.pulseplay.android.data.model.RepeatMode
import com.pulseplay.android.data.model.Track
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
    val positionMs: Long = 0L,
    val durationMs: Long = 0L,
    val shuffleEnabled: Boolean = false,
    val repeatMode: RepeatMode = RepeatMode.OFF,
    val errorMessage: String? = null,
    val dynamicAccentRgb: Triple<Int, Int, Int>? = null,
    val bitrateKbps: Int = 0
)

class PlaybackController(
    private val context: Context,
    private val audioResolver: YouTubeAudioResolver,
    private val store: PulseStore,
    private val imageLoader: ImageLoader
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private val _state = MutableStateFlow(PlaybackUiState())
    val state: StateFlow<PlaybackUiState> = _state.asStateFlow()

    private val connectMutex = Mutex()
    private var controller: MediaController? = null
    private var resolveJob: Job? = null
    private var connectJob: Job? = null
    private var accentJob: Job? = null
    private var currentSourceIsPreview: Boolean = false

    internal companion object {
        internal fun selectPreviewFallbackUrl(
            track: Track?,
            currentSourceIsPreview: Boolean
        ): String? {
            if (track == null || currentSourceIsPreview) return null
            return track.previewUrl.takeIf { it.isNotBlank() }
        }
    }

    private val playerListener = object : Player.Listener {
        override fun onIsPlayingChanged(isPlaying: Boolean) {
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

        override fun onPlayerError(error: PlaybackException) {
            val track = _state.value.currentTrack
            val wasPreview = currentSourceIsPreview
            if (track != null && !wasPreview) {
                scope.launch { audioResolver.invalidateCachedStream(track) }
            }
            val fallbackUrl = selectPreviewFallbackUrl(track, wasPreview)
            if (track != null && fallbackUrl != null) {
                playPreviewFallback(track, fallbackUrl)
                return
            }
            _state.update {
                it.copy(
                    isPlaying = false,
                    isBuffering = false,
                    isResolving = false,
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
        val safeIdx = startIndex.coerceIn(0, tracks.lastIndex)
        _state.update {
            it.copy(
                queue = tracks,
                currentIndex = safeIdx,
                shuffleEnabled = shuffle,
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

    fun addToQueue(track: Track) {
        _state.update { s ->
            if (s.queue.any { it.id == track.id }) s
            else s.copy(queue = s.queue + track)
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

    fun skipNext() {
        val s = _state.value
        if (s.queue.isEmpty()) return
        val nextIdx = computeNextIndex(s, manual = true) ?: return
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
    }

    fun clearError() {
        _state.update { it.copy(errorMessage = null) }
    }

    private fun onTrackEnded() {
        val s = _state.value
        if (s.repeatMode == RepeatMode.ONE) {
            seekTo(0L)
            controller?.play()
            return
        }
        val nextIdx = computeNextIndex(s, manual = false)
        if (nextIdx != null) {
            loadAndPlayIndex(nextIdx)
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

    private fun loadAndPlayIndex(index: Int) {
        val queue = _state.value.queue
        val track = queue.getOrNull(index) ?: return

        resolveJob?.cancel()
        currentSourceIsPreview = false
        _state.update {
            it.copy(
                currentTrack = track,
                currentIndex = index,
                isResolving = true,
                isBuffering = true,
                positionMs = 0L,
                durationMs = track.durationMs,
                errorMessage = null
            )
        }

        extractAdaptiveAccent(track.image)

        resolveJob = scope.launch {
            val mc = runCatching { ensureController() }.getOrElse { err ->
                _state.update {
                    it.copy(
                        isResolving = false,
                        isBuffering = false,
                        errorMessage = "Could not start playback service: ${err.localizedMessage}"
                    )
                }
                return@launch
            }

            val resolved = audioResolver.resolveTrack(track)
            var isPreviewFallback = false
            val (streamUrl, bitrate, resolvedDurMs) = resolved.fold(
                onSuccess = { stream ->
                    Triple(
                        stream.streamUrl,
                        stream.bitrateKbps,
                        if (stream.durationSec > 0L) stream.durationSec * 1000L else track.durationMs
                    )
                },
                onFailure = { err ->
                    if (track.previewUrl.isNotBlank()) {
                        isPreviewFallback = true
                        Triple(track.previewUrl, 128, 30_000L)
                    } else {
                        _state.update {
                            it.copy(
                                isResolving = false,
                                isBuffering = false,
                                errorMessage = err.localizedMessage ?: "Could not resolve audio stream"
                            )
                        }
                        return@launch
                    }
                }
            )

            prepareAndPlayMediaItem(mc, track, streamUrl, bitrate, resolvedDurMs, isPreviewFallback)

            launch(Dispatchers.IO) { store.recordPlayedTrack(track) }

            val upcoming = buildList {
                if (index + 1 < queue.size) add(queue[index + 1])
                if (index + 2 < queue.size) add(queue[index + 2])
            }
            audioResolver.prefetchTracks(upcoming, maxCount = 2)
        }
    }

    private fun playPreviewFallback(track: Track, previewUrl: String) {
        resolveJob?.cancel()
        currentSourceIsPreview = true
        _state.update {
            it.copy(
                isResolving = false,
                isBuffering = true,
                positionMs = 0L,
                durationMs = 30_000L,
                errorMessage = null
            )
        }
        resolveJob = scope.launch {
            val mc = runCatching { ensureController() }.getOrElse { err ->
                _state.update {
                    it.copy(
                        isPlaying = false,
                        isBuffering = false,
                        isResolving = false,
                        errorMessage = "Playback failed: ${err.localizedMessage ?: "Audio stream unavailable"}"
                    )
                }
                return@launch
            }
            prepareAndPlayMediaItem(mc, track, previewUrl, 128, 30_000L, isPreview = true)
        }
    }

    private fun prepareAndPlayMediaItem(
        mc: MediaController,
        track: Track,
        streamUrl: String,
        bitrate: Int,
        durationMs: Long,
        isPreview: Boolean
    ) {
        currentSourceIsPreview = isPreview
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

        val mediaItem = MediaItem.Builder()
            .setMediaId(track.id)
            .setUri(streamUrl)
            .setMediaMetadata(metadata)
            .build()

        mc.setMediaItem(mediaItem)
        mc.prepare()
        mc.play()

        _state.update {
            it.copy(
                isResolving = false,
                bitrateKbps = bitrate,
                durationMs = durationMs
            )
        }
    }

    private fun startProgressTicker() {
        scope.launch {
            while (isActive) {
                val mc = controller
                if (mc != null && mc.isPlaying) {
                    val pos = mc.currentPosition.coerceAtLeast(0L)
                    val dur = mc.duration.takeIf { it > 0L } ?: _state.value.durationMs
                    _state.update { it.copy(positionMs = pos, durationMs = dur, isPlaying = true) }
                } else {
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

    /**
     * Matches PulsePlay desktop's `extractAlbumAccentRgb`:
     * picks the most vibrant readable pixel maximizing `sat * 1.6 + (1 - |lum - 0.56|)`.
     */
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
