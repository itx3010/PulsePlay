package com.pulseplay.android.data.audio

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.OkHttpClient
import okhttp3.Request
import java.net.URLEncoder
import java.security.MessageDigest
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import kotlin.math.round

@Serializable
data class SkipSegment(
    val uuid: String,
    val category: String,
    val label: String,
    val startSec: Double,
    val endSec: Double
)

data class SkippedSegmentNotice(
    val uuid: String,
    val label: String,
    val fromPositionMs: Long,
    val toPositionMs: Long,
    val skippedAtMs: Long
)

class SponsorBlockClient(
    httpClient: OkHttpClient
) {
    private val client: OkHttpClient = httpClient.newBuilder()
        .connectTimeout(5, TimeUnit.SECONDS)
        .readTimeout(5, TimeUnit.SECONDS)
        .callTimeout(5, TimeUnit.SECONDS)
        .build()

    private data class CacheEntry(
        val segments: List<SkipSegment>,
        val expiresAtMs: Long
    )

    private val cache = ConcurrentHashMap<String, CacheEntry>()

    companion object {
        val CATEGORIES = listOf(
            "music_offtopic",
            "intro",
            "outro",
            "sponsor",
            "selfpromo",
            "interaction"
        )

        private const val API_BASE = "https://sponsor.ajay.app/api/skipSegments"
        private const val MAX_CACHE_ENTRIES = 400
        private const val HIT_TTL_MS = 24L * 60L * 60L * 1000L
        private const val EMPTY_TTL_MS = 6L * 60L * 60L * 1000L
        private const val MIN_SEGMENT_DURATION_SEC = 0.6
        private val PURE_VIDEO_ID_REGEX = Regex("""^[A-Za-z0-9_-]{11}$""")
        private val json = Json { ignoreUnknownKeys = true }

        fun categoryLabel(category: String): String = when (category) {
            "music_offtopic" -> "Non-Music"
            "intro" -> "Intro"
            "outro" -> "Outro"
            "sponsor" -> "Sponsor"
            "selfpromo" -> "Self-Promo"
            "interaction" -> "Interaction"
            else -> "Segment"
        }

        fun sha256Prefix4(videoId: String): String {
            val digest = MessageDigest.getInstance("SHA-256").digest(videoId.toByteArray(Charsets.UTF_8))
            return String.format(Locale.US, "%02x%02x", digest[0], digest[1])
        }

        fun parseAndNormalizeSegments(payloadText: String, videoId: String): List<SkipSegment> {
            val arr = runCatching { json.parseToJsonElement(payloadText) as? JsonArray }.getOrNull()
                ?: return emptyList()

            val rawList = mutableListOf<SkipSegment>()
            for (elem in arr) {
                val obj = elem as? JsonObject ?: continue
                val vid = obj["videoID"]?.jsonPrimitive?.contentOrNull
                if (vid != null) {
                    if (vid != videoId) continue
                    val segs = obj["segments"] as? JsonArray ?: continue
                    for (segElem in segs) {
                        val segObj = segElem as? JsonObject ?: continue
                        parseSingleSegment(segObj)?.let { rawList.add(it) }
                    }
                } else {
                    parseSingleSegment(obj)?.let { rawList.add(it) }
                }
            }

            rawList.sortBy { it.startSec }

            val merged = mutableListOf<SkipSegment>()
            for (seg in rawList) {
                val last = merged.lastOrNull()
                if (last != null && seg.startSec <= last.endSec + 0.25) {
                    if (seg.endSec > last.endSec) {
                        merged[merged.lastIndex] = last.copy(endSec = seg.endSec)
                    }
                    continue
                }
                merged.add(seg)
            }
            return merged
        }

        private fun parseSingleSegment(obj: JsonObject): SkipSegment? {
            val action = obj["actionType"]?.jsonPrimitive?.contentOrNull
            if (action != null && action != "skip") return null

            val category = obj["category"]?.jsonPrimitive?.contentOrNull?.trim().orEmpty()
            if (category !in CATEGORIES) return null

            val bounds = obj["segment"] as? JsonArray ?: return null
            if (bounds.size < 2) return null

            val start = bounds[0].jsonPrimitive.doubleOrNull ?: return null
            val end = bounds[1].jsonPrimitive.doubleOrNull ?: return null
            if (!start.isFinite() || !end.isFinite() || start < 0.0 || end - start < MIN_SEGMENT_DURATION_SEC) {
                return null
            }

            val roundedStart = round(start * 100.0) / 100.0
            val roundedEnd = round(end * 100.0) / 100.0
            val rawUuid = obj["UUID"]?.jsonPrimitive?.contentOrNull
                ?: obj["uuid"]?.jsonPrimitive?.contentOrNull
            val uuid = rawUuid?.trim()?.takeIf { it.isNotEmpty() }
                ?: String.format(Locale.US, "%s-%.2f-%.2f", category, roundedStart, roundedEnd)

            return SkipSegment(
                uuid = uuid,
                category = category,
                label = categoryLabel(category),
                startSec = roundedStart,
                endSec = roundedEnd
            )
        }

        fun findActiveSegment(
            segments: List<SkipSegment>,
            positionSec: Double,
            ignoredUuids: Set<String>
        ): SkipSegment? {
            if (!positionSec.isFinite() || positionSec < 0.0) return null
            return segments.firstOrNull { seg ->
                !ignoredUuids.contains(seg.uuid) &&
                    positionSec >= seg.startSec &&
                    positionSec < seg.endSec - 0.35
            }
        }
    }

    suspend fun getSegments(videoId: String): List<SkipSegment> = withContext(Dispatchers.IO) {
        val clean = videoId.trim()
        if (!PURE_VIDEO_ID_REGEX.matches(clean)) return@withContext emptyList()

        val now = System.currentTimeMillis()
        cache[clean]?.let { hit ->
            if (hit.expiresAtMs > now) return@withContext hit.segments
            cache.remove(clean)
        }

        val prefix = sha256Prefix4(clean)
        val categoriesJson = CATEGORIES.joinToString(prefix = "[", postfix = "]") { "\"$it\"" }
        val encodedCats = URLEncoder.encode(categoriesJson, "UTF-8")
        val url = "$API_BASE/$prefix?categories=$encodedCats"

        val request = Request.Builder()
            .url(url)
            .header("Accept", "application/json")
            .build()

        runCatching {
            client.newCall(request).execute().use { resp ->
                if (resp.code == 404) {
                    putCached(clean, emptyList(), EMPTY_TTL_MS)
                    return@use emptyList()
                }
                if (!resp.isSuccessful) {
                    return@use emptyList()
                }
                val body = resp.body?.string().orEmpty()
                val segments = parseAndNormalizeSegments(body, clean)
                val ttl = if (segments.isEmpty()) EMPTY_TTL_MS else HIT_TTL_MS
                putCached(clean, segments, ttl)
                segments
            }
        }.getOrDefault(emptyList())
    }

    private fun putCached(videoId: String, segments: List<SkipSegment>, ttlMs: Long) {
        val now = System.currentTimeMillis()
        if (cache.size >= MAX_CACHE_ENTRIES) {
            cache.entries.filter { it.value.expiresAtMs <= now }.forEach { cache.remove(it.key) }
            if (cache.size >= MAX_CACHE_ENTRIES) {
                cache.keys.take(50).forEach { cache.remove(it) }
            }
        }
        cache[videoId] = CacheEntry(segments, now + ttlMs)
    }
}
