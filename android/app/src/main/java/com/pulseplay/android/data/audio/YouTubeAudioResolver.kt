package com.pulseplay.android.data.audio

import com.pulseplay.android.data.model.AudioCacheSnapshot
import com.pulseplay.android.data.model.ResolvedAudioStream
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.store.PulseStore
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.schabi.newpipe.extractor.MediaFormat
import org.schabi.newpipe.extractor.ServiceList
import org.schabi.newpipe.extractor.stream.AudioStream
import org.schabi.newpipe.extractor.stream.StreamInfo
import org.schabi.newpipe.extractor.stream.StreamInfoItem
import java.text.Normalizer
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.abs

class YouTubeAudioResolver(
    private val store: PulseStore
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val persistMutex = Mutex()
    private val inflightMutex = Mutex()
    private val prefetchMutex = Mutex()
    private val activeUserResolves = AtomicInteger(0)

    private val ytMap = ConcurrentHashMap<String, String>()
    private val streamCache = ConcurrentHashMap<String, ResolvedAudioStream>()
    private val inflight = HashMap<String, CompletableDeferred<Result<ResolvedAudioStream>>>()

    init {
        val snapshot = store.readAudioCache()
        ytMap.putAll(snapshot.ytMap)
        val now = System.currentTimeMillis()
        snapshot.streamCache.forEach { (k, v) ->
            if (v.expiresAtMs > now) streamCache[k] = v
        }
    }

    companion object {
        private const val MAX_YT_MAP = 2000
        private const val MAX_STREAM_CACHE = 500
        private const val DEFAULT_TTL_MS = 3L * 60L * 60L * 1000L
        private const val EXPIRE_SAFETY_MARGIN_MS = 5L * 60L * 1000L

        private val PAREN_BRACKET_REGEX = Regex("""(\([^)]*\)|\[[^\]]*\])""")
        private val COMBINING_MARKS_REGEX = Regex("""\p{M}+""")
        private val NON_ALNUM_REGEX = Regex("""[^\p{L}\p{N}]+""")
        private val VIDEO_ID_REGEX = Regex("""(?:v=|youtu\.be/|shorts/|embed/)([A-Za-z0-9_-]{11})""")
        private val EXPIRE_PARAM_REGEX = Regex("""[?&]expire=(\d{9,12})""")
        private val PURE_VIDEO_ID_REGEX = Regex("""^[A-Za-z0-9_-]{11}$""")

        fun normalizeKey(input: String): String {
            val stripped = PAREN_BRACKET_REGEX.replace(input, " ")
            val decomposed = Normalizer.normalize(stripped, Normalizer.Form.NFKD)
            val noMarks = COMBINING_MARKS_REGEX.replace(decomposed, "")
            return NON_ALNUM_REGEX.replace(noMarks.lowercase(), " ").trim()
        }

        fun makeLookupKey(artist: String, title: String): String {
            val primaryArtist = artist.split(",", "&", "feat.", "ft.", ignoreCase = true)
                .firstOrNull().orEmpty()
            return "${normalizeKey(primaryArtist)}::${normalizeKey(title)}"
        }

        fun lookupKeyForTrack(track: Track): String =
            if (track.youtubeId.isNotBlank()) {
                "yt::${track.youtubeId}"
            } else {
                makeLookupKey(track.artist, track.title)
            }

        fun extractVideoId(urlOrId: String): String? {
            val trimmed = urlOrId.trim()
            if (PURE_VIDEO_ID_REGEX.matches(trimmed)) return trimmed
            return VIDEO_ID_REGEX.find(trimmed)?.groupValues?.getOrNull(1)
        }

        fun parseStreamExpiryMs(streamUrl: String, nowMs: Long = System.currentTimeMillis()): Long {
            val match = EXPIRE_PARAM_REGEX.find(streamUrl)?.groupValues?.getOrNull(1)?.toLongOrNull()
            return if (match != null && match * 1000L > nowMs + EXPIRE_SAFETY_MARGIN_MS) {
                match * 1000L - EXPIRE_SAFETY_MARGIN_MS
            } else {
                nowMs + DEFAULT_TTL_MS
            }
        }

        fun scoreCandidate(
            candidateTitle: String,
            candidateUploader: String,
            candidateDurationSec: Long,
            targetArtist: String,
            targetTitle: String,
            targetDurationMs: Long
        ): Int {
            val normCand = normalizeKey(candidateTitle)
            val normUploader = normalizeKey(candidateUploader)
            val normTitle = normalizeKey(targetTitle)
            val normArtist = normalizeKey(targetArtist.split(",").firstOrNull().orEmpty())

            var score = 0
            if (normTitle.isNotEmpty() && normCand.contains(normTitle)) score += 35
            if (normArtist.isNotEmpty() && (normCand.contains(normArtist) || normUploader.contains(normArtist))) {
                score += 25
            }
            if (candidateUploader.contains(" - Topic", ignoreCase = true)) score += 18
            if (candidateTitle.contains("official audio", ignoreCase = true)) score += 14
            else if (candidateTitle.contains("audio", ignoreCase = true)) score += 6

            // Penalize obvious mismatches
            val lowerTitle = candidateTitle.lowercase()
            if (lowerTitle.contains("shorts") || (candidateDurationSec in 1..44 && targetDurationMs > 60_000L)) {
                score -= 40
            }
            if (!targetTitle.contains("live", ignoreCase = true) && lowerTitle.contains("live")) score -= 8
            if (!targetTitle.contains("cover", ignoreCase = true) && lowerTitle.contains("cover")) score -= 18
            if (!targetTitle.contains("karaoke", ignoreCase = true) && lowerTitle.contains("karaoke")) score -= 30
            if (!targetTitle.contains("slowed", ignoreCase = true) && lowerTitle.contains("slowed")) score -= 22
            if (!targetTitle.contains("sped up", ignoreCase = true) && lowerTitle.contains("sped up")) score -= 22

            // Duration proximity when target duration is known
            if (targetDurationMs > 0L && candidateDurationSec > 0L) {
                val targetSec = targetDurationMs / 1000L
                val diff = abs(candidateDurationSec - targetSec)
                when {
                    diff <= 4L -> score += 25
                    diff <= 12L -> score += 14
                    diff <= 25L -> score += 4
                    diff > 90L -> score -= 25
                }
            }
            return score
        }
        fun selectPrefetchCandidates(
            tracks: List<Track>,
            maxCount: Int,
            isAlreadyCached: (Track) -> Boolean
        ): List<Track> {
            val cap = maxCount.coerceAtLeast(0)
            if (cap == 0 || tracks.isEmpty()) return emptyList()
            val seen = HashSet<String>()
            val out = ArrayList<Track>(cap)
            for (track in tracks) {
                if (track.title.isBlank() && track.youtubeId.isBlank()) continue
                val key = lookupKeyForTrack(track)
                if (!seen.add(key)) continue
                if (isAlreadyCached(track)) continue
                out.add(track)
                if (out.size >= cap) break
            }
            return out
        }
    }

    fun cacheStats(): Pair<Int, Int> = Pair(ytMap.size, streamCache.size)

    fun isCached(track: Track, nowMs: Long = System.currentTimeMillis()): Boolean {
        val cached = streamCache[lookupKeyForTrack(track)] ?: return false
        return cached.expiresAtMs > nowMs
    }

    fun hasActiveUserResolve(): Boolean = activeUserResolves.get() > 0

    suspend fun clearCaches() {
        ytMap.clear()
        streamCache.clear()
        persistCache()
    }

    suspend fun invalidateCachedStream(track: Track): Boolean {
        val lookupKey = lookupKeyForTrack(track)
        val removed = streamCache.remove(lookupKey) != null
        if (removed) {
            persistCache()
        }
        return removed
    }

    suspend fun resolveTrack(
        track: Track,
        forceRefresh: Boolean = false,
        isBackgroundPrefetch: Boolean = false
    ): Result<ResolvedAudioStream> {
        val lookupKey = lookupKeyForTrack(track)

        if (forceRefresh) {
            streamCache.remove(lookupKey)
        } else {
            val now = System.currentTimeMillis()
            streamCache[lookupKey]?.let { cached ->
                if (cached.expiresAtMs > now) return Result.success(cached)
                streamCache.remove(lookupKey)
            }
        }

        if (isBackgroundPrefetch && hasActiveUserResolve()) {
            return Result.failure(IllegalStateException("Background prefetch yielded to active playback."))
        }

        if (!isBackgroundPrefetch) {
            activeUserResolves.incrementAndGet()
        }
        try {
            val (deferred, isOwner) = inflightMutex.withLock {
                val existing = inflight[lookupKey]
                if (existing != null) {
                    existing to false
                } else {
                    val created = CompletableDeferred<Result<ResolvedAudioStream>>()
                    inflight[lookupKey] = created
                    created to true
                }
            }

            if (!isOwner) return deferred.await()

            val result = withContext(Dispatchers.IO) {
                runCatching {
                    val videoId = resolveVideoId(track, lookupKey)
                    val resolved = extractBestAudioStream(videoId)
                    streamCache[lookupKey] = resolved
                    if (streamCache.size > MAX_STREAM_CACHE) {
                        val stale = streamCache.entries
                            .sortedBy { it.value.expiresAtMs }
                            .take(streamCache.size - MAX_STREAM_CACHE + 50)
                            .map { it.key }
                        stale.forEach { streamCache.remove(it) }
                    }
                    scope.launch { persistCache() }
                    resolved
                }
            }

            inflightMutex.withLock { inflight.remove(lookupKey) }
            deferred.complete(result)
            return result
        } finally {
            if (!isBackgroundPrefetch) {
                activeUserResolves.decrementAndGet()
            }
        }
    }

    suspend fun prefetchTracksSerially(
        tracks: List<Track>,
        maxCount: Int,
        settleDelayMs: Long = 350L,
        interTrackDelayMs: Long = 220L,
        shouldContinue: () -> Boolean = { true },
        resolveOverride: (suspend (Track) -> Result<ResolvedAudioStream>)? = null
    ): Int {
        val candidates = selectPrefetchCandidates(tracks, maxCount) { isCached(it) }
        if (candidates.isEmpty()) return 0
        if (settleDelayMs > 0L) {
            delay(settleDelayMs)
        }
        if (!currentCoroutineContext().isActive || !shouldContinue() || hasActiveUserResolve()) {
            return 0
        }
        return prefetchMutex.withLock {
            var resolvedCount = 0
            for ((idx, track) in candidates.withIndex()) {
                if (!currentCoroutineContext().isActive || !shouldContinue() || hasActiveUserResolve()) {
                    break
                }
                if (isCached(track)) continue
                val res = if (resolveOverride != null) {
                    runCatching { resolveOverride(track) }.getOrElse { Result.failure(it) }
                } else {
                    runCatching { resolveTrack(track, forceRefresh = false, isBackgroundPrefetch = true) }
                        .getOrElse { Result.failure(it) }
                }
                if (res.isSuccess) {
                    resolvedCount += 1
                }
                if (idx < candidates.lastIndex && interTrackDelayMs > 0L) {
                    if (!currentCoroutineContext().isActive || !shouldContinue() || hasActiveUserResolve()) {
                        break
                    }
                    delay(interTrackDelayMs)
                }
            }
            resolvedCount
        }
    }

    fun prefetchTracks(tracks: List<Track>, maxCount: Int = 1) {
        if (tracks.isEmpty() || maxCount <= 0) return
        scope.launch {
            prefetchTracksSerially(
                tracks = tracks,
                maxCount = maxCount,
                settleDelayMs = 0L,
                interTrackDelayMs = 200L
            )
        }
    }

    suspend fun searchTracks(query: String, limit: Int = 12): List<Track> = withContext(Dispatchers.IO) {
        val clean = query.trim()
        if (clean.isEmpty()) return@withContext emptyList()
        runCatching {
            val extractor = ServiceList.YouTube.getSearchExtractor(clean)
            extractor.fetchPage()
            extractor.initialPage.items
                .filterIsInstance<StreamInfoItem>()
                .filter { it.duration > 0L }
                .take(limit)
                .mapNotNull { item ->
                    val vid = extractVideoId(item.url) ?: return@mapNotNull null
                    val thumb = item.thumbnails.maxByOrNull { it.width }?.url
                        ?: "https://i.ytimg.com/vi/$vid/hqdefault.jpg"
                    Track(
                        id = "yt_$vid",
                        title = item.name.orEmpty(),
                        artist = item.uploaderName.orEmpty().removeSuffix(" - Topic").ifBlank { "YouTube" },
                        durationMs = item.duration * 1000L,
                        image = thumb,
                        youtubeId = vid,
                        source = "youtube"
                    )
                }
        }.getOrDefault(emptyList())
    }

    private fun resolveVideoId(track: Track, lookupKey: String): String {
        extractVideoId(track.youtubeId)?.let { return it }
        ytMap[lookupKey]?.let { cachedId ->
            if (PURE_VIDEO_ID_REGEX.matches(cachedId)) return cachedId
        }

        val query = "${track.artist} - ${track.title} audio".trim()
        val extractor = ServiceList.YouTube.getSearchExtractor(query)
        extractor.fetchPage()

        val candidates = extractor.initialPage.items
            .filterIsInstance<StreamInfoItem>()
            .take(6)
            .mapNotNull { item ->
                val vid = extractVideoId(item.url) ?: return@mapNotNull null
                val score = scoreCandidate(
                    candidateTitle = item.name.orEmpty(),
                    candidateUploader = item.uploaderName.orEmpty(),
                    candidateDurationSec = item.duration,
                    targetArtist = track.artist,
                    targetTitle = track.title,
                    targetDurationMs = track.durationMs
                )
                vid to score
            }

        val bestId = candidates.maxByOrNull { it.second }?.first
            ?: throw IllegalStateException("No matching YouTube audio stream found for \"${track.title}\".")

        ytMap[lookupKey] = bestId
        if (ytMap.size > MAX_YT_MAP) {
            ytMap.keys.take(200).forEach { ytMap.remove(it) }
        }
        return bestId
    }

    private fun extractBestAudioStream(videoId: String): ResolvedAudioStream {
        val watchUrl = "https://www.youtube.com/watch?v=$videoId"
        val info = StreamInfo.getInfo(ServiceList.YouTube, watchUrl)
        val usableStreams = info.audioStreams.filter { it.isUrl && !it.content.isNullOrBlank() }
        if (usableStreams.isEmpty()) {
            throw IllegalStateException("No direct playable audio streams returned for video $videoId.")
        }

        val picked = pickBestAudioStream(usableStreams)
        val streamUrl = picked.content
        val mime = picked.format?.mimeType ?: "audio/mp4"
        return ResolvedAudioStream(
            videoId = videoId,
            streamUrl = streamUrl,
            mimeType = mime,
            bitrateKbps = picked.averageBitrate.coerceAtLeast(64),
            durationSec = info.duration.coerceAtLeast(0L),
            title = info.name.orEmpty(),
            expiresAtMs = parseStreamExpiryMs(streamUrl)
        )
    }

    private fun pickBestAudioStream(streams: List<AudioStream>): AudioStream {
        // Prefer M4A (AAC) or WebM Opus with highest bitrate (reliable in Android Media3 ExoPlayer)
        return streams.maxWithOrNull(
            compareBy<AudioStream>(
                {
                    when (it.format) {
                        MediaFormat.M4A -> 3
                        MediaFormat.WEBMA_OPUS -> 2
                        MediaFormat.WEBMA -> 1
                        else -> 0
                    }
                },
                { it.averageBitrate }
            )
        ) ?: streams.first()
    }

    private suspend fun persistCache() {
        persistMutex.withLock {
            val now = System.currentTimeMillis()
            val liveStreams = streamCache.filterValues { it.expiresAtMs > now }
            store.writeAudioCache(
                AudioCacheSnapshot(
                    ytMap = HashMap(ytMap),
                    streamCache = liveStreams
                )
            )
        }
    }
}
