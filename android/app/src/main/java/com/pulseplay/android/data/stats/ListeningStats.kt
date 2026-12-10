package com.pulseplay.android.data.stats

import com.pulseplay.android.data.model.Track
import kotlinx.serialization.Serializable
import java.util.Locale
import java.util.TimeZone
import kotlin.math.max
import kotlin.math.roundToInt

enum class StatsRange(
    val key: String,
    val label: String,
    val windowDays: Int?,
    val activityBucketDays: Int
) {
    WEEK("week", "This Week", 7, 7),
    MONTH("month", "This Month", 30, 14),
    ALL("all", "All Time", null, 14)
}

@Serializable
data class ListeningEvent(
    val sessionId: String = "",
    val trackId: String = "",
    val title: String = "",
    val artist: String = "",
    val artistId: String = "",
    val album: String = "",
    val image: String = "",
    val playedAtMs: Long = 0L,
    val listenedSec: Int = 0
)

@Serializable
data class ListeningStatsData(
    val schemaVersion: Int = ListeningStatsEngine.SCHEMA_VERSION,
    val events: List<ListeningEvent> = emptyList()
)

data class DailyActivityBucket(
    val dayKey: String,
    val label: String,
    val seconds: Long,
    val plays: Int
)

data class TopArtistStat(
    val artist: String,
    val artistId: String,
    val image: String,
    val plays: Int,
    val seconds: Long,
    val sharePct: Int
)

data class TopTrackStat(
    val trackId: String,
    val title: String,
    val artist: String,
    val artistId: String,
    val album: String,
    val image: String,
    val plays: Int,
    val seconds: Long
)

data class ListeningStatsSummary(
    val range: StatsRange,
    val totalEvents: Int,
    val totalPlays: Int,
    val totalSeconds: Long,
    val uniqueTracks: Int,
    val uniqueArtists: Int,
    val currentStreakDays: Int,
    val longestStreakDays: Int,
    val peakHour: Int?,
    val dailyActivity: List<DailyActivityBucket>,
    val topArtists: List<TopArtistStat>,
    val topTracks: List<TopTrackStat>
)

object ListeningStatsEngine {
    const val SCHEMA_VERSION = 1
    const val MAX_STATS_EVENTS = 5_000
    const val MAX_EVENT_LISTENED_SEC = 14_400
    const val MIN_FLUSH_SECONDS = 10
    private const val MAX_TEXT_LEN = 240
    private const val MAX_SESSION_ID_LEN = 96
    private const val DAY_MS = 86_400_000L
    private const val HOUR_MS = 3_600_000L
    private const val TOP_LIMIT = 10

    private val WEEKDAYS = arrayOf("Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat")
    private val MONTHS = arrayOf(
        "Jan", "Feb", "Mar", "Apr", "May", "Jun",
        "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"
    )

    fun defaultZoneOffsetMinutes(nowMs: Long = System.currentTimeMillis()): Int {
        return (TimeZone.getDefault().getOffset(nowMs) / 60_000).coerceIn(-840, 840)
    }

    fun buildListeningEvent(
        track: Track,
        listenedSec: Int,
        sessionId: String,
        playedAtMs: Long = System.currentTimeMillis()
    ): ListeningEvent? {
        val title = track.title.trim().take(MAX_TEXT_LEN)
        val artist = track.artist.trim().take(MAX_TEXT_LEN)
        if (title.isEmpty() || artist.isEmpty() || listenedSec <= 0) return null
        val cleanSec = listenedSec.coerceAtMost(MAX_EVENT_LISTENED_SEC)
        val trackId = track.id.trim().take(MAX_TEXT_LEN).ifEmpty {
            "${title.lowercase(Locale.US)}::${artist.lowercase(Locale.US)}"
        }
        val ts = if (playedAtMs > 0L) playedAtMs else System.currentTimeMillis()
        return ListeningEvent(
            sessionId = sessionId.trim().take(MAX_SESSION_ID_LEN),
            trackId = trackId,
            title = title,
            artist = artist,
            artistId = track.artistId.trim().take(MAX_TEXT_LEN),
            album = track.album.trim().take(MAX_TEXT_LEN),
            image = track.image.trim().take(512),
            playedAtMs = ts,
            listenedSec = cleanSec
        )
    }

    fun upsertEvent(data: ListeningStatsData, event: ListeningEvent): ListeningStatsData {
        val mutable = data.events.toMutableList()
        if (event.sessionId.isNotEmpty()) {
            val startIdx = (mutable.size - 64).coerceAtLeast(0)
            for (i in mutable.lastIndex downTo startIdx) {
                val existing = mutable[i]
                if (existing.sessionId == event.sessionId && existing.trackId == event.trackId) {
                    mutable[i] = existing.copy(
                        listenedSec = max(existing.listenedSec, event.listenedSec),
                        image = existing.image.ifBlank { event.image },
                        artistId = existing.artistId.ifBlank { event.artistId },
                        album = existing.album.ifBlank { event.album }
                    )
                    return ListeningStatsData(schemaVersion = SCHEMA_VERSION, events = mutable)
                }
            }
        }
        mutable.add(event)
        val trimmed = if (mutable.size > MAX_STATS_EVENTS) {
            mutable.subList(mutable.size - MAX_STATS_EVENTS, mutable.size).toList()
        } else {
            mutable.toList()
        }
        return ListeningStatsData(schemaVersion = SCHEMA_VERSION, events = trimmed)
    }

    fun computeSummary(
        events: List<ListeningEvent>,
        range: StatsRange,
        nowMs: Long = System.currentTimeMillis(),
        zoneOffsetMinutes: Int = defaultZoneOffsetMinutes(nowMs)
    ): ListeningStatsSummary {
        val clampedOffset = zoneOffsetMinutes.coerceIn(-840, 840)
        val (todayDay, _) = localDayAndHour(nowMs, clampedOffset)

        val allActiveDays = HashSet<Long>()
        for (ev in events) {
            if (ev.listenedSec <= 0) continue
            val (day, _) = localDayAndHour(ev.playedAtMs, clampedOffset)
            allActiveDays.add(day)
        }
        val (currentStreak, longestStreak) = computeStreaks(allActiveDays, todayDay)

        val windowStartDay = range.windowDays?.let { todayDay - (it - 1) }
        val filtered = events.filter { ev ->
            if (ev.listenedSec <= 0) return@filter false
            val (day, _) = localDayAndHour(ev.playedAtMs, clampedOffset)
            windowStartDay == null || day >= windowStartDay
        }

        val bucketDays = range.activityBucketDays
        val bucketStartDay = todayDay - (bucketDays - 1)
        val daySeconds = HashMap<Long, Long>()
        val dayPlays = HashMap<Long, Int>()
        val hourSeconds = LongArray(24)

        val uniqueTrackKeys = HashSet<String>()
        val uniqueArtistKeys = HashSet<String>()

        data class ArtistAgg(
            var displayName: String,
            var artistId: String,
            var image: String,
            var plays: Int,
            var seconds: Long
        )

        data class TrackAgg(
            val trackId: String,
            var title: String,
            var artist: String,
            var artistId: String,
            var album: String,
            var image: String,
            var plays: Int,
            var seconds: Long
        )

        val artistMap = LinkedHashMap<String, ArtistAgg>()
        val trackMap = LinkedHashMap<String, TrackAgg>()

        var totalSeconds = 0L
        for (ev in filtered) {
            val sec = ev.listenedSec.toLong().coerceAtLeast(0L)
            totalSeconds += sec
            val (day, hour) = localDayAndHour(ev.playedAtMs, clampedOffset)
            if (hour in 0..23) {
                hourSeconds[hour] += sec
            }
            if (day in bucketStartDay..todayDay) {
                daySeconds[day] = (daySeconds[day] ?: 0L) + sec
                dayPlays[day] = (dayPlays[day] ?: 0) + 1
            }

            val primaryArtist = primaryArtistName(ev.artist)
            val artistKey = primaryArtist.lowercase(Locale.US)
            uniqueArtistKeys.add(artistKey)
            val aAgg = artistMap[artistKey]
            if (aAgg == null) {
                artistMap[artistKey] = ArtistAgg(
                    displayName = primaryArtist,
                    artistId = ev.artistId,
                    image = ev.image,
                    plays = 1,
                    seconds = sec
                )
            } else {
                aAgg.plays += 1
                aAgg.seconds += sec
                if (aAgg.artistId.isBlank() && ev.artistId.isNotBlank()) aAgg.artistId = ev.artistId
                if (aAgg.image.isBlank() && ev.image.isNotBlank()) aAgg.image = ev.image
            }

            val trackKey = ev.trackId.ifBlank {
                "${ev.title.lowercase(Locale.US)}::${ev.artist.lowercase(Locale.US)}"
            }
            uniqueTrackKeys.add(trackKey)
            val tAgg = trackMap[trackKey]
            if (tAgg == null) {
                trackMap[trackKey] = TrackAgg(
                    trackId = ev.trackId.ifBlank { trackKey },
                    title = ev.title,
                    artist = ev.artist,
                    artistId = ev.artistId,
                    album = ev.album,
                    image = ev.image,
                    plays = 1,
                    seconds = sec
                )
            } else {
                tAgg.plays += 1
                tAgg.seconds += sec
                if (tAgg.image.isBlank() && ev.image.isNotBlank()) tAgg.image = ev.image
                if (tAgg.artistId.isBlank() && ev.artistId.isNotBlank()) tAgg.artistId = ev.artistId
                if (tAgg.album.isBlank() && ev.album.isNotBlank()) tAgg.album = ev.album
            }
        }

        val peakHour = hourSeconds.indices
            .filter { hourSeconds[it] > 0L }
            .maxByOrNull { hourSeconds[it] }

        val dailyActivity = (0 until bucketDays).map { offset ->
            val day = bucketStartDay + offset
            DailyActivityBucket(
                dayKey = formatDayKey(day),
                label = formatDayLabel(day, bucketDays),
                seconds = daySeconds[day] ?: 0L,
                plays = dayPlays[day] ?: 0
            )
        }

        val topArtists = artistMap.values
            .sortedWith(compareByDescending<ArtistAgg> { it.seconds }.thenByDescending { it.plays }.thenBy { it.displayName })
            .take(TOP_LIMIT)
            .map { agg ->
                val pct = if (totalSeconds > 0L) {
                    ((agg.seconds * 100.0) / totalSeconds.toDouble()).roundToInt().coerceIn(0, 100)
                } else {
                    0
                }
                TopArtistStat(
                    artist = agg.displayName,
                    artistId = agg.artistId,
                    image = agg.image,
                    plays = agg.plays,
                    seconds = agg.seconds,
                    sharePct = pct
                )
            }

        val topTracks = trackMap.values
            .sortedWith(compareByDescending<TrackAgg> { it.seconds }.thenByDescending { it.plays }.thenBy { it.title })
            .take(TOP_LIMIT)
            .map { agg ->
                TopTrackStat(
                    trackId = agg.trackId,
                    title = agg.title,
                    artist = agg.artist,
                    artistId = agg.artistId,
                    album = agg.album,
                    image = agg.image,
                    plays = agg.plays,
                    seconds = agg.seconds
                )
            }

        return ListeningStatsSummary(
            range = range,
            totalEvents = events.size,
            totalPlays = filtered.size,
            totalSeconds = totalSeconds,
            uniqueTracks = uniqueTrackKeys.size,
            uniqueArtists = uniqueArtistKeys.size,
            currentStreakDays = currentStreak,
            longestStreakDays = longestStreak,
            peakHour = peakHour,
            dailyActivity = dailyActivity,
            topArtists = topArtists,
            topTracks = topTracks
        )
    }

    fun formatListeningTime(totalSeconds: Long): String {
        val safe = totalSeconds.coerceAtLeast(0L)
        if (safe < 60L) return "${safe}s"
        val totalMinutes = safe / 60L
        val hours = totalMinutes / 60L
        val mins = totalMinutes % 60L
        return when {
            hours > 0L && mins > 0L -> "${hours}h ${mins}m"
            hours > 0L -> "${hours}h"
            else -> "${mins}m"
        }
    }

    fun formatPeakHour(hour: Int?): String {
        if (hour == null || hour !in 0..23) return "—"
        return when {
            hour == 0 -> "12 AM"
            hour < 12 -> "$hour AM"
            hour == 12 -> "12 PM"
            else -> "${hour - 12} PM"
        }
    }

    private fun primaryArtistName(raw: String): String {
        return raw.split(",", "&", "feat.", "ft.", " x ", ignoreCase = true)
            .firstOrNull()?.trim()?.ifEmpty { raw.trim() } ?: raw.trim()
    }

    private fun computeStreaks(days: Set<Long>, todayDay: Long): Pair<Int, Int> {
        if (days.isEmpty()) return 0 to 0
        val sorted = days.sorted()
        var longest = 1
        var run = 1
        for (i in 1 until sorted.size) {
            if (sorted[i] == sorted[i - 1] + 1L) {
                run += 1
                if (run > longest) longest = run
            } else {
                run = 1
            }
        }
        val anchor = when {
            days.contains(todayDay) -> todayDay
            days.contains(todayDay - 1L) -> todayDay - 1L
            else -> return 0 to longest
        }
        var current = 0
        var cursor = anchor
        while (days.contains(cursor)) {
            current += 1
            cursor -= 1L
        }
        return current to max(longest, current)
    }

    private fun localDayAndHour(tsMs: Long, zoneOffsetMinutes: Int): Pair<Long, Int> {
        val localMs = tsMs + zoneOffsetMinutes.toLong() * 60_000L
        val day = floorDiv(localMs, DAY_MS)
        val hour = (floorMod(localMs, DAY_MS) / HOUR_MS).toInt()
        return day to hour
    }

    private fun floorDiv(a: Long, b: Long): Long {
        val q = a / b
        return if ((a xor b) < 0L && q * b != a) q - 1L else q
    }

    private fun floorMod(a: Long, b: Long): Long {
        val r = a % b
        return if ((r xor b) < 0L && r != 0L) r + b else r
    }

    private fun civilFromDays(zInput: Long): Triple<Long, Int, Int> {
        val z = zInput + 719_468L
        val era = (if (z >= 0L) z else z - 146_096L) / 146_097L
        val doe = z - era * 146_097L
        val yoe = (doe - doe / 1_460L + doe / 36_524L - doe / 146_096L) / 365L
        val y = yoe + era * 400L
        val doy = doe - (365L * yoe + yoe / 4L - yoe / 100L)
        val mp = (5L * doy + 2L) / 153L
        val d = (doy - (153L * mp + 2L) / 5L + 1L).toInt()
        val m = (if (mp < 10L) mp + 3L else mp - 9L).toInt()
        val year = y + if (m <= 2) 1L else 0L
        return Triple(year, m, d)
    }

    private fun formatDayKey(dayNum: Long): String {
        val (y, m, d) = civilFromDays(dayNum)
        return String.format(Locale.US, "%04d-%02d-%02d", y, m, d)
    }

    private fun formatDayLabel(dayNum: Long, bucketDays: Int): String {
        return if (bucketDays <= 7) {
            val idx = floorMod(dayNum + 4L, 7L).toInt()
            WEEKDAYS[idx]
        } else {
            val (_, m, d) = civilFromDays(dayNum)
            val mon = MONTHS.getOrElse(m - 1) { "" }
            "$mon $d"
        }
    }
}
