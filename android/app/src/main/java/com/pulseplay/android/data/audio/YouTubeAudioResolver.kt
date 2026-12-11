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
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.schabi.newpipe.extractor.MediaFormat
import org.schabi.newpipe.extractor.ServiceList
import org.schabi.newpipe.extractor.stream.AudioStream
import org.schabi.newpipe.extractor.stream.StreamInfo
import org.schabi.newpipe.extractor.stream.StreamInfoItem
import java.text.Normalizer
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.abs
import kotlin.math.roundToLong

class YouTubeAudioResolver(
    private val store: PulseStore,
    httpClient: OkHttpClient = OkHttpClient(),
    private val diskCache: AudioDiskCache? = null,
    private val clockMs: () -> Long = { System.currentTimeMillis() }
) {
    private data class InnerTubeSession(
        val visitorData: String,
        val cookieHeader: String,
        val fetchedAtMs: Long
    )

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val persistMutex = Mutex()
    private val inflightMutex = Mutex()
    private val prefetchMutex = Mutex()
    private val sessionMutex = Mutex()
    private val activeUserResolves = AtomicInteger(0)

    private val innerTubeClient: OkHttpClient = httpClient.newBuilder()
        .connectTimeout(INNERTUBE_TIMEOUT_MS, TimeUnit.MILLISECONDS)
        .readTimeout(INNERTUBE_TIMEOUT_MS, TimeUnit.MILLISECONDS)
        .writeTimeout(INNERTUBE_TIMEOUT_MS, TimeUnit.MILLISECONDS)
        .callTimeout(INNERTUBE_TIMEOUT_MS, TimeUnit.MILLISECONDS)
        .followRedirects(true)
        .build()

    private val ytMap = ConcurrentHashMap<String, String>()
    private val streamCache = ConcurrentHashMap<String, ResolvedAudioStream>()
    private val innertubeFailedIds = ConcurrentHashMap<String, Long>()
    private val inflight = HashMap<String, CompletableDeferred<Result<ResolvedAudioStream>>>()
    @Volatile
    private var innerTubeSession: InnerTubeSession? = null

    init {
        val snapshot = store.readAudioCache()
        ytMap.putAll(snapshot.ytMap)
        val now = clockMs()
        snapshot.streamCache.forEach { (k, v) ->
            if (v.expiresAtMs > now && !AudioDiskCache.isLocalFileUri(v.streamUrl)) {
                streamCache[k] = v
            }
        }
    }

    companion object {
        private const val MAX_YT_MAP = 2000
        private const val MAX_STREAM_CACHE = 500
        private const val DEFAULT_TTL_MS = 3L * 60L * 60L * 1000L
        private const val EXPIRE_SAFETY_MARGIN_MS = 5L * 60L * 1000L
        private const val INNERTUBE_TIMEOUT_MS = 4_000L
        private const val INNERTUBE_SESSION_TTL_MS = 25L * 60L * 1000L
        internal const val INNERTUBE_FAILURE_TTL_MS = 5L * 60L * 1000L
        private const val MAX_INNERTUBE_FAILED_IDS = 512

        internal const val VISIONOS_CLIENT_NAME = "VISIONOS"
        internal const val VISIONOS_CLIENT_NAME_ID = "101"
        internal const val VISIONOS_CLIENT_VERSION = "1.02"
        internal const val VISIONOS_DEVICE_MAKE = "Apple"
        internal const val VISIONOS_DEVICE_MODEL = "RealityDevice17,1"
        internal const val VISIONOS_OS_NAME = "visionOS"
        internal const val VISIONOS_OS_VERSION = "26.5.23O471"
        internal const val VISIONOS_USER_AGENT =
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15"
        internal const val YOUTUBE_BASE_COOKIES = "PREF=hl=en&tz=UTC; SOCS=CAI"
        private const val YOUTUBE_SW_JS_DATA_URL = "https://www.youtube.com/sw.js_data"
        private const val YOUTUBE_PLAYER_URL = "https://www.youtube.com/youtubei/v1/player?prettyPrint=false"
        private val JSON_MEDIA_TYPE = "application/json; charset=utf-8".toMediaType()
        private val json = Json { ignoreUnknownKeys = true }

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

        fun parseSwJsDataVisitorId(raw: String): String? {
            val trimmed = raw.trimStart()
            val body = if (trimmed.startsWith(")]}'")) {
                trimmed.substring(4).trimStart()
            } else {
                trimmed
            }
            if (body.isEmpty()) return null
            return runCatching {
                val root = json.parseToJsonElement(body).jsonArray
                val n0 = root.getOrNull(0)?.jsonArray ?: return null
                val n2 = n0.getOrNull(2)?.jsonArray ?: return null
                val n00 = n2.getOrNull(0)?.jsonArray ?: return null
                val n000 = n00.getOrNull(0)?.jsonArray ?: return null
                val vd = (n000.getOrNull(13) as? JsonPrimitive)?.contentOrNull?.trim() ?: return null
                if (vd.length < 16) null else vd
            }.getOrNull()
        }

        fun buildInnerTubeCookieHeader(setCookieHeaders: List<String>): String {
            val parts = ArrayList<String>(2 + setCookieHeaders.size)
            parts.add("PREF=hl=en&tz=UTC")
            parts.add("SOCS=CAI")
            for (raw in setCookieHeaders) {
                val pair = raw.substringBefore(';').trim()
                if (pair.contains('=')) {
                    parts.add(pair)
                }
            }
            return parts.joinToString("; ")
        }

        internal fun buildVisionOsPlayerRequestBody(videoId: String, visitorData: String): String {
            val payload = buildJsonObject {
                putJsonObject("context") {
                    putJsonObject("client") {
                        put("clientName", VISIONOS_CLIENT_NAME)
                        put("clientVersion", VISIONOS_CLIENT_VERSION)
                        put("deviceMake", VISIONOS_DEVICE_MAKE)
                        put("deviceModel", VISIONOS_DEVICE_MODEL)
                        put("userAgent", VISIONOS_USER_AGENT)
                        put("osName", VISIONOS_OS_NAME)
                        put("osVersion", VISIONOS_OS_VERSION)
                        put("hl", "en")
                        put("timeZone", "UTC")
                        put("utcOffsetMinutes", 0)
                        put("visitorData", visitorData)
                    }
                }
                put("videoId", videoId)
                putJsonObject("playbackContext") {
                    putJsonObject("contentPlaybackContext") {
                        put("html5Preference", "HTML5_PREF_WANTS")
                    }
                }
                put("contentCheckOk", true)
                put("racyCheckOk", true)
            }
            return payload.toString()
        }

        fun parseInnerTubePlayerResponse(
            videoId: String,
            rawJson: String,
            nowMs: Long = System.currentTimeMillis()
        ): ResolvedAudioStream? {
            val root = runCatching { json.parseToJsonElement(rawJson).jsonObject }.getOrNull() ?: return null
            return parseInnerTubePlayerObject(videoId, root, nowMs)
        }

        internal fun parseInnerTubePlayabilityStatus(rawJson: String): String? {
            val root = runCatching { json.parseToJsonElement(rawJson).jsonObject }.getOrNull() ?: return null
            return (root["playabilityStatus"] as? JsonObject)
                ?.get("status")
                ?.jsonPrimitive
                ?.contentOrNull
        }

        private fun parseLongField(element: JsonElement?): Long? {
            val prim = element as? JsonPrimitive ?: return null
            prim.longOrNull?.takeIf { it >= 0L }?.let { return it }
            prim.doubleOrNull?.takeIf { it.isFinite() && it >= 0.0 }?.let { return it.roundToLong() }
            return prim.contentOrNull?.trim()?.toDoubleOrNull()
                ?.takeIf { it.isFinite() && it >= 0.0 }
                ?.roundToLong()
        }

        private fun parseInnerTubePlayerObject(
            videoId: String,
            root: JsonObject,
            nowMs: Long
        ): ResolvedAudioStream? {
            val status = (root["playabilityStatus"] as? JsonObject)
                ?.get("status")
                ?.jsonPrimitive
                ?.contentOrNull
            if (status != "OK") return null

            val formats = (root["streamingData"] as? JsonObject)
                ?.get("adaptiveFormats") as? JsonArray ?: return null

            var bestIsDefault = false
            var bestRank = -1
            var bestBitrate = -1L
            var bestUrl: String? = null
            var bestMime = "audio/mp4"
            var bestFormat: JsonObject? = null

            for (entry in formats) {
                val fmt = entry as? JsonObject ?: continue
                val url = (fmt["url"] as? JsonPrimitive)?.contentOrNull?.trim() ?: continue
                if (!AudioDiskCache.isPlayableDirectStreamUrl(url)) continue
                val mime = (fmt["mimeType"] as? JsonPrimitive)?.contentOrNull?.trim() ?: continue
                val mimeLower = mime.lowercase(Locale.US)
                if (!mimeLower.startsWith("audio/")) continue

                val isDefault = ((fmt["audioTrack"] as? JsonObject)
                    ?.get("audioIsDefault") as? JsonPrimitive)
                    ?.booleanOrNull ?: true
                val itag = parseLongField(fmt["itag"])
                val isMp4 = mimeLower.startsWith("audio/mp4")
                val isAacLc = isMp4 && (mimeLower.contains("mp4a.40.2") || itag == 140L)
                val rank = when {
                    isAacLc -> 4
                    isMp4 -> 3
                    mimeLower.startsWith("audio/webm") -> 2
                    else -> 1
                }
                val bitrate = parseLongField(fmt["averageBitrate"])
                    ?: parseLongField(fmt["bitrate"])
                    ?: 0L

                val isBetter = bestFormat == null ||
                    (isDefault && !bestIsDefault) ||
                    (isDefault == bestIsDefault && rank > bestRank) ||
                    (isDefault == bestIsDefault && rank == bestRank && bitrate > bestBitrate)

                if (isBetter) {
                    bestIsDefault = isDefault
                    bestRank = rank
                    bestBitrate = bitrate
                    bestUrl = url
                    bestMime = mimeLower.substringBefore(';').trim()
                    bestFormat = fmt
                }
            }

            val chosenUrl = bestUrl ?: return null
            val chosenFmt = bestFormat ?: return null
            val videoDetails = root["videoDetails"] as? JsonObject
            val lengthSec = parseLongField(videoDetails?.get("lengthSeconds")) ?: 0L
            val approxSec = (parseLongField(chosenFmt["approxDurationMs"]) ?: 0L) / 1000L
            val durationSec = if (lengthSec > 0L) lengthSec else approxSec
            val title = (videoDetails?.get("title") as? JsonPrimitive)?.contentOrNull.orEmpty()
            val resolvedId = (videoDetails?.get("videoId") as? JsonPrimitive)
                ?.contentOrNull
                ?.takeIf { PURE_VIDEO_ID_REGEX.matches(it) }
                ?: videoId
            val bitrateKbps = (bestBitrate / 1000L).toInt().coerceAtLeast(64)

            return ResolvedAudioStream(
                videoId = resolvedId,
                streamUrl = chosenUrl,
                mimeType = bestMime,
                bitrateKbps = bitrateKbps,
                durationSec = durationSec.coerceAtLeast(0L),
                title = title,
                expiresAtMs = parseStreamExpiryMs(chosenUrl, nowMs)
            )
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

            val lowerTitle = candidateTitle.lowercase()
            if (lowerTitle.contains("shorts") || (candidateDurationSec in 1..44 && targetDurationMs > 60_000L)) {
                score -= 40
            }
            if (!targetTitle.contains("live", ignoreCase = true) && lowerTitle.contains("live")) score -= 8
            if (!targetTitle.contains("cover", ignoreCase = true) && lowerTitle.contains("cover")) score -= 18
            if (!targetTitle.contains("karaoke", ignoreCase = true) && lowerTitle.contains("karaoke")) score -= 30
            if (!targetTitle.contains("slowed", ignoreCase = true) && lowerTitle.contains("slowed")) score -= 22
            if (!targetTitle.contains("sped up", ignoreCase = true) && lowerTitle.contains("sped up")) score -= 22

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

    fun diskCacheStats(): Pair<Int, Long> = diskCache?.stats() ?: (0 to 0L)

    fun isCached(track: Track, nowMs: Long = clockMs()): Boolean {
        val key = lookupKeyForTrack(track)
        if (diskCache?.has(key) == true) return true
        val cached = streamCache[key] ?: return false
        return cached.expiresAtMs > nowMs
    }

    fun hasActiveUserResolve(): Boolean = activeUserResolves.get() > 0

    fun warmInnerTubeSession() {
        scope.launch {
            runCatching { getInnerTubeSession(forceRefresh = false) }
        }
    }

    fun invalidateInnerTubeSession() {
        innerTubeSession = null
    }

    fun markInnerTubeFailed(videoId: String) {
        if (!PURE_VIDEO_ID_REGEX.matches(videoId)) return
        val now = clockMs()
        if (innertubeFailedIds.size >= MAX_INNERTUBE_FAILED_IDS) {
            innertubeFailedIds.entries.removeIf { now - it.value >= INNERTUBE_FAILURE_TTL_MS }
            if (innertubeFailedIds.size >= MAX_INNERTUBE_FAILED_IDS) {
                innertubeFailedIds.clear()
            }
        }
        innertubeFailedIds[videoId] = now
    }

    fun isInnerTubeFailed(videoId: String): Boolean {
        val failedAt = innertubeFailedIds[videoId] ?: return false
        val expired = clockMs() - failedAt >= INNERTUBE_FAILURE_TTL_MS
        if (expired) {
            innertubeFailedIds.remove(videoId)
            return false
        }
        return true
    }

    fun cacheStreamInBackground(track: Track, stream: ResolvedAudioStream) {
        val cache = diskCache ?: return
        if (AudioDiskCache.isLocalFileUri(stream.streamUrl)) return
        val lookupKey = lookupKeyForTrack(track)
        cache.cacheInBackground(lookupKey, stream, VISIONOS_USER_AGENT)
    }

    suspend fun clearCaches() {
        ytMap.clear()
        streamCache.clear()
        innertubeFailedIds.clear()
        innerTubeSession = null
        diskCache?.clear()
        persistCache()
    }

    suspend fun invalidateCachedStream(track: Track): Boolean {
        val lookupKey = lookupKeyForTrack(track)
        val cached = streamCache.remove(lookupKey)
        val removedDisk = diskCache?.invalidate(lookupKey) == true
        val candidateVideoId = extractVideoId(track.youtubeId)
            ?: cached?.videoId?.takeIf { PURE_VIDEO_ID_REGEX.matches(it) }
            ?: ytMap[lookupKey]?.takeIf { PURE_VIDEO_ID_REGEX.matches(it) }
        if (candidateVideoId != null) {
            markInnerTubeFailed(candidateVideoId)
        }
        val removed = cached != null || removedDisk
        if (cached != null) {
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
            diskCache?.invalidate(lookupKey)
            val knownVid = extractVideoId(track.youtubeId) ?: ytMap[lookupKey]
            if (knownVid != null && PURE_VIDEO_ID_REGEX.matches(knownVid)) {
                markInnerTubeFailed(knownVid)
            }
        } else {
            diskCache?.getCachedStream(lookupKey)?.let { localStream ->
                return Result.success(localStream)
            }
            val now = clockMs()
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
                    val resolved = extractBestAudioStream(videoId, allowInnerTube = !forceRefresh)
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

    private suspend fun getInnerTubeSession(forceRefresh: Boolean): InnerTubeSession? {
        val now = clockMs()
        if (!forceRefresh) {
            innerTubeSession?.let { cached ->
                if (now - cached.fetchedAtMs < INNERTUBE_SESSION_TTL_MS) return cached
            }
        }
        return sessionMutex.withLock {
            val lockedNow = clockMs()
            if (!forceRefresh) {
                innerTubeSession?.let { cached ->
                    if (lockedNow - cached.fetchedAtMs < INNERTUBE_SESSION_TTL_MS) return@withLock cached
                }
            }
            val fresh = fetchFreshInnerTubeSession() ?: return@withLock null
            innerTubeSession = fresh
            fresh
        }
    }

    private fun fetchFreshInnerTubeSession(): InnerTubeSession? {
        val request = Request.Builder()
            .url(YOUTUBE_SW_JS_DATA_URL)
            .header("User-Agent", VISIONOS_USER_AGENT)
            .header("Cookie", YOUTUBE_BASE_COOKIES)
            .build()
        return runCatching {
            innerTubeClient.newCall(request).execute().use { response ->
                if (!response.isSuccessful) return@use null
                val cookieHeader = buildInnerTubeCookieHeader(response.headers("Set-Cookie"))
                val raw = response.body?.string().orEmpty()
                val visitorData = parseSwJsDataVisitorId(raw) ?: return@use null
                InnerTubeSession(
                    visitorData = visitorData,
                    cookieHeader = cookieHeader,
                    fetchedAtMs = clockMs()
                )
            }
        }.getOrNull()
    }

    private suspend fun extractWithInnerTube(videoId: String): ResolvedAudioStream? {
        if (!PURE_VIDEO_ID_REGEX.matches(videoId) || isInnerTubeFailed(videoId)) {
            return null
        }
        for (attempt in 0..1) {
            val session = getInnerTubeSession(forceRefresh = attempt > 0) ?: return null
            val bodyJson = buildVisionOsPlayerRequestBody(videoId, session.visitorData)
            val request = Request.Builder()
                .url(YOUTUBE_PLAYER_URL)
                .header("Content-Type", "application/json")
                .header("User-Agent", VISIONOS_USER_AGENT)
                .header("X-Youtube-Client-Name", VISIONOS_CLIENT_NAME_ID)
                .header("X-Youtube-Client-Version", VISIONOS_CLIENT_VERSION)
                .header("Origin", "https://www.youtube.com")
                .header("X-Goog-Visitor-Id", session.visitorData)
                .header("Cookie", session.cookieHeader)
                .post(bodyJson.toRequestBody(JSON_MEDIA_TYPE))
                .build()

            val rawResponse = runCatching {
                innerTubeClient.newCall(request).execute().use { response ->
                    if (!response.isSuccessful) return@use null
                    response.body?.string()
                }
            }.getOrNull() ?: return null

            parseInnerTubePlayerResponse(videoId, rawResponse, clockMs())?.let { return it }

            val status = parseInnerTubePlayabilityStatus(rawResponse)
            if (status == "OK") {
                return null
            }
            invalidateInnerTubeSession()
        }
        return null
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

    private suspend fun extractBestAudioStream(
        videoId: String,
        allowInnerTube: Boolean
    ): ResolvedAudioStream {
        if (allowInnerTube) {
            extractWithInnerTube(videoId)?.let { return it }
        }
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
            expiresAtMs = parseStreamExpiryMs(streamUrl, clockMs())
        )
    }

    private fun pickBestAudioStream(streams: List<AudioStream>): AudioStream {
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
            val now = clockMs()
            val liveStreams = streamCache.filterValues {
                it.expiresAtMs > now && !AudioDiskCache.isLocalFileUri(it.streamUrl)
            }
            store.writeAudioCache(
                AudioCacheSnapshot(
                    ytMap = HashMap(ytMap),
                    streamCache = liveStreams
                )
            )
        }
    }
}
