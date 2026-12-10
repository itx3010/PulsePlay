package com.pulseplay.android.data.spotify

import com.pulseplay.android.data.model.Playlist
import com.pulseplay.android.data.model.Track
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Semaphore
import kotlinx.coroutines.sync.withPermit
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import java.security.MessageDigest
import java.util.concurrent.atomic.AtomicInteger

data class ParsedSpotifyRef(
    val kind: String, // "playlist" | "album" | "track"
    val id: String
)

data class BulkTrackImportResult(
    val tracks: List<Track>,
    val requestedCount: Int,
    val failedCount: Int
)

class SpotifyImporter(
    private val httpClient: OkHttpClient
) {
    private val json = Json { ignoreUnknownKeys = true }

    companion object {
        private const val CHROME_UA =
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"

        private val SPOTIFY_URI_REGEX =
            Regex("""^spotify:(playlist|album|track):([A-Za-z0-9]{10,40})$""", RegexOption.IGNORE_CASE)

        private val SPOTIFY_URL_REGEX =
            Regex("""https?://[A-Za-z0-9.-]*spotify\.com/(?:intl-[A-Za-z-]+/)?(?:embed/)?(playlist|album|track)/([A-Za-z0-9]{10,40})""", RegexOption.IGNORE_CASE)

        private val BULK_TRACK_REGEX =
            Regex("""(?:spotify:track:|https?://[A-Za-z0-9.-]*spotify\.com/(?:intl-[A-Za-z-]+/)?(?:embed/)?track/)([A-Za-z0-9]{10,40})""", RegexOption.IGNORE_CASE)

        private val NEXT_DATA_REGEX =
            Regex("""<script\s+id="__NEXT_DATA__"\s+type="application/json"[^>]*>(.*?)</script>""", setOf(RegexOption.DOT_MATCHES_ALL, RegexOption.IGNORE_CASE))

        fun parseSpotifyUrl(input: String): ParsedSpotifyRef? {
            val trimmed = input.trim()
            if (trimmed.isEmpty()) return null
            SPOTIFY_URI_REGEX.matchEntire(trimmed)?.let { m ->
                return ParsedSpotifyRef(m.groupValues[1].lowercase(), m.groupValues[2])
            }
            SPOTIFY_URL_REGEX.find(trimmed)?.let { m ->
                return ParsedSpotifyRef(m.groupValues[1].lowercase(), m.groupValues[2])
            }
            return null
        }

        fun extractBulkTrackIds(rawText: String, maxCount: Int = 500): List<String> {
            val unique = LinkedHashSet<String>()
            BULK_TRACK_REGEX.findAll(rawText).forEach { m ->
                if (unique.size < maxCount) {
                    unique.add(m.groupValues[1])
                }
            }
            return unique.toList()
        }

        fun sha256Short(input: String, length: Int = 12): String {
            val digest = MessageDigest.getInstance("SHA-256").digest(input.toByteArray(Charsets.UTF_8))
            return digest.joinToString("") { "%02x".format(it) }.take(length)
        }

        fun parseCsvRows(rawContent: String): List<List<String>> {
            val content = rawContent.removePrefix("\uFEFF")
            val rows = mutableListOf<List<String>>()
            val currentRow = mutableListOf<String>()
            val field = StringBuilder()
            var inQuotes = false
            var i = 0
            while (i < content.length) {
                val ch = content[i]
                if (inQuotes) {
                    if (ch == '"') {
                        if (i + 1 < content.length && content[i + 1] == '"') {
                            field.append('"')
                            i += 2
                            continue
                        } else {
                            inQuotes = false
                        }
                    } else {
                        field.append(ch)
                    }
                } else {
                    when (ch) {
                        '"' -> inQuotes = true
                        ',' -> {
                            currentRow.add(field.toString().trim())
                            field.clear()
                        }
                        '\r' -> {
                            if (i + 1 < content.length && content[i + 1] == '\n') i++
                            currentRow.add(field.toString().trim())
                            field.clear()
                            if (currentRow.any { it.isNotEmpty() }) rows.add(currentRow.toList())
                            currentRow.clear()
                        }
                        '\n' -> {
                            currentRow.add(field.toString().trim())
                            field.clear()
                            if (currentRow.any { it.isNotEmpty() }) rows.add(currentRow.toList())
                            currentRow.clear()
                        }
                        else -> field.append(ch)
                    }
                }
                i++
            }
            if (field.isNotEmpty() || currentRow.isNotEmpty()) {
                currentRow.add(field.toString().trim())
                if (currentRow.any { it.isNotEmpty() }) rows.add(currentRow.toList())
            }
            return rows
        }
    }

    suspend fun importPublicSpotifyUrl(rawUrl: String): Playlist = withContext(Dispatchers.IO) {
        if (rawUrl.contains("open.spotify.com/collection/tracks", ignoreCase = true)) {
            throw IllegalArgumentException(
                "Spotify Liked Songs URLs are private. Select tracks in Spotify, copy links, and paste them into Bulk Track Links, or import an Exportify CSV / GDPR JSON file."
            )
        }
        val ref = parseSpotifyUrl(rawUrl)
            ?: throw IllegalArgumentException("Unrecognized Spotify link. Paste a playlist, album, or track URL or spotify: URI.")

        val embedUrl = "https://open.spotify.com/embed/${ref.kind}/${ref.id}"
        val req = Request.Builder()
            .url(embedUrl)
            .header("User-Agent", CHROME_UA)
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .build()

        val html = httpClient.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw IllegalStateException("Spotify embed request failed (HTTP ${resp.code}). Make sure the playlist is public.")
            }
            resp.body?.string().orEmpty()
        }

        parseEmbedHtml(html, ref)
    }

    fun parseEmbedHtml(html: String, ref: ParsedSpotifyRef): Playlist {
        val nextDataMatch = NEXT_DATA_REGEX.find(html)
            ?: throw IllegalStateException("Could not extract track metadata from Spotify embed page.")
        val root = json.parseToJsonElement(nextDataMatch.groupValues[1]).jsonObject
        val entity = root["props"]?.asObj()
            ?.get("pageProps")?.asObj()
            ?.get("state")?.asObj()
            ?.get("data")?.asObj()
            ?.get("entity")?.asObj()
            ?: throw IllegalStateException("Spotify embed page did not include entity data.")

        val coverUrl = extractCoverUrl(entity)
        val title = entity.str("name").ifBlank { entity.str("title").ifBlank { "Spotify Import" } }
        val subtitle = entity.str("subtitle").ifBlank { "Spotify" }

        val tracks = if (ref.kind == "track") {
            val artists = entity["artists"]?.asArr()?.mapNotNull { it.asObj()?.str("name")?.takeIf(String::isNotBlank) }
                ?.joinToString(", ")
                ?.takeIf { it.isNotBlank() }
                ?: subtitle
            val albumName = entity["albumOfTrack"]?.asObj()?.str("name").orEmpty()
            val durationMs = entity["duration"]?.asLong() ?: 0L
            val uri = entity.str("uri").ifBlank { "spotify:track:${ref.id}" }
            val preview = entity["audioPreview"]?.asObj()?.str("url").orEmpty()
            listOf(
                Track(
                    id = "sp_${ref.id}",
                    title = title,
                    artist = artists,
                    album = albumName,
                    durationMs = durationMs,
                    image = coverUrl,
                    spotifyUri = uri,
                    previewUrl = preview,
                    source = "spotify"
                )
            )
        } else {
            val rawList = entity["trackList"]?.asArr().orEmpty()
            rawList.mapNotNull { elem ->
                val obj = elem.asObj() ?: return@mapNotNull null
                val trackTitle = obj.str("title").ifBlank { obj.str("name") }
                if (trackTitle.isBlank()) return@mapNotNull null
                val artist = obj.str("subtitle").ifBlank { subtitle }
                val uri = obj.str("uri")
                val uid = obj.str("uid")
                    .ifBlank { uri.substringAfterLast(':').takeIf { uri.contains(':') }.orEmpty() }
                    .ifBlank { "trk_${sha256Short("$artist::$trackTitle::$title", 12)}" }
                val trackId = if (uid.startsWith("trk_")) uid else "sp_$uid"
                val durationMs = obj["duration"]?.asLong() ?: 0L
                val preview = obj["audioPreview"]?.asObj()?.str("url").orEmpty()
                val albumName = if (ref.kind == "album") title else ""
                Track(
                    id = trackId,
                    title = trackTitle,
                    artist = artist,
                    album = albumName,
                    durationMs = durationMs,
                    image = coverUrl,
                    spotifyUri = uri,
                    previewUrl = preview,
                    source = "spotify"
                )
            }
        }

        if (tracks.isEmpty()) {
            throw IllegalStateException("No playable tracks found in this Spotify ${ref.kind}.")
        }

        return Playlist(
            id = "url_${ref.kind}_${ref.id}",
            name = title,
            description = "Imported from public Spotify ${ref.kind}",
            owner = subtitle,
            image = coverUrl,
            origin = "spotify-url",
            tracks = tracks
        )
    }

    suspend fun importBulkTrackUrls(rawText: String): BulkTrackImportResult = coroutineScope {
        val ids = extractBulkTrackIds(rawText, maxCount = 500)
        if (ids.isEmpty()) {
            throw IllegalArgumentException("No Spotify track links or URIs found in pasted text.")
        }
        val sem = Semaphore(6)
        val failed = AtomicInteger(0)
        val results = ids.map { tid ->
            async(Dispatchers.IO) {
                sem.withPermit {
                    runCatching {
                        importPublicSpotifyUrl("https://open.spotify.com/track/$tid").tracks.firstOrNull()
                    }.getOrElse {
                        failed.incrementAndGet()
                        null
                    }
                }
            }
        }.awaitAll().filterNotNull()

        BulkTrackImportResult(
            tracks = results,
            requestedCount = ids.size,
            failedCount = failed.get()
        )
    }

    fun importExportFile(fileName: String, content: String): List<Playlist> {
        val trimmed = content.removePrefix("\uFEFF").trim()
        if (trimmed.isEmpty()) throw IllegalArgumentException("Selected file is empty.")
        val isJson = fileName.endsWith(".json", ignoreCase = true) ||
            trimmed.startsWith("{") || trimmed.startsWith("[")
        return if (isJson) {
            importSpotifyGdprJson(fileName, trimmed)
        } else {
            listOf(importExportifyCsv(fileName, trimmed))
        }
    }

    fun importExportifyCsv(fileName: String, rawContent: String): Playlist {
        val rows = parseCsvRows(rawContent)
        if (rows.size < 2) throw IllegalArgumentException("CSV file has no track rows.")

        val headers = rows.first().map { it.trim().lowercase() }
        fun findCol(candidates: List<String>): Int {
            for (cand in candidates) {
                val idx = headers.indexOfFirst { it == cand || it.contains(cand) }
                if (idx >= 0) return idx
            }
            return -1
        }

        val titleIdx = findCol(listOf("track name", "title", "song", "track"))
        if (titleIdx < 0) throw IllegalArgumentException("CSV is missing a Track Name / Title column.")
        val artistIdx = findCol(listOf("artist name(s)", "artist name", "artists", "artist"))
        val albumIdx = findCol(listOf("album name", "album"))
        val durationIdx = findCol(listOf("duration (ms)", "track duration (ms)", "duration_ms", "duration"))
        val uriIdx = findCol(listOf("track uri", "spotify uri", "uri"))
        val imageIdx = findCol(listOf("album image url", "image url", "image"))

        val tracks = rows.drop(1).mapNotNull { row ->
            val title = row.getOrNull(titleIdx)?.trim().orEmpty()
            if (title.isEmpty()) return@mapNotNull null
            val artist = row.getOrNull(artistIdx)?.trim()?.replace(";", ", ").orEmpty().ifBlank { "Unknown Artist" }
            val album = row.getOrNull(albumIdx)?.trim().orEmpty()
            val durationMs = row.getOrNull(durationIdx)?.trim()?.toLongOrNull() ?: 0L
            val uri = row.getOrNull(uriIdx)?.trim().orEmpty()
            val image = row.getOrNull(imageIdx)?.trim().orEmpty()
            val id = "trk_${sha256Short("$artist::$title::$album", 12)}"
            Track(
                id = id,
                title = title,
                artist = artist,
                album = album,
                durationMs = durationMs,
                image = image,
                spotifyUri = uri,
                source = "spotify"
            )
        }

        if (tracks.isEmpty()) throw IllegalArgumentException("No valid tracks parsed from CSV.")
        val cleanName = fileName.substringBeforeLast('.').ifBlank { "Imported CSV Playlist" }
        return Playlist(
            id = "csv_${sha256Short("$cleanName::${tracks.size}::${tracks.first().id}", 10)}",
            name = cleanName,
            description = "Imported from Exportify CSV (${tracks.size} tracks)",
            owner = "CSV Import",
            image = tracks.firstOrNull { it.image.isNotBlank() }?.image.orEmpty(),
            origin = "spotify-csv",
            tracks = tracks
        )
    }

    fun importSpotifyGdprJson(fileName: String, rawJson: String): List<Playlist> {
        val root = json.parseToJsonElement(rawJson)
        val playlistsOut = mutableListOf<Playlist>()

        if (root is JsonObject) {
            // Playlist1.json schema: { "playlists": [ { "name": "...", "items": [ { "track": { ... } } ] } ] }
            root["playlists"]?.asArr()?.forEachIndexed { idx, plElem ->
                val plObj = plElem.asObj() ?: return@forEachIndexed
                val name = plObj.str("name").ifBlank { "Spotify Playlist ${idx + 1}" }
                val items = plObj["items"]?.asArr().orEmpty()
                val tracks = items.mapNotNull { itemElem ->
                    val itemObj = itemElem.asObj() ?: return@mapNotNull null
                    val trkObj = itemObj["track"]?.asObj() ?: itemObj
                    parseGdprTrackObject(trkObj)
                }
                if (tracks.isNotEmpty()) {
                    playlistsOut.add(
                        Playlist(
                            id = "json_${sha256Short("$name::${tracks.size}::${tracks.first().id}", 10)}",
                            name = name,
                            description = "Imported from Spotify GDPR JSON (${tracks.size} tracks)",
                            owner = "Spotify Export",
                            origin = "spotify-json",
                            tracks = tracks
                        )
                    )
                }
            }

            // YourLibrary.json schema: { "tracks": [ { "artist": "...", "album": "...", "track": "...", "uri": "..." } ] }
            root["tracks"]?.asArr()?.let { libArr ->
                val tracks = libArr.mapNotNull { it.asObj()?.let(::parseGdprTrackObject) }
                if (tracks.isNotEmpty()) {
                    val baseName = fileName.substringBeforeLast('.').ifBlank { "Spotify Liked Songs" }
                    playlistsOut.add(
                        Playlist(
                            id = "json_${sha256Short("lib::$baseName::${tracks.size}", 10)}",
                            name = baseName,
                            description = "Imported from Spotify Library JSON (${tracks.size} tracks)",
                            owner = "Spotify Export",
                            origin = "spotify-json",
                            tracks = tracks
                        )
                    )
                }
            }
        } else if (root is JsonArray) {
            val tracks = root.mapNotNull { it.asObj()?.let(::parseGdprTrackObject) }
            if (tracks.isNotEmpty()) {
                val baseName = fileName.substringBeforeLast('.').ifBlank { "Spotify JSON Import" }
                playlistsOut.add(
                    Playlist(
                        id = "json_${sha256Short("arr::$baseName::${tracks.size}", 10)}",
                        name = baseName,
                        description = "Imported from JSON (${tracks.size} tracks)",
                        owner = "JSON Import",
                        origin = "spotify-json",
                        tracks = tracks
                    )
                )
            }
        }

        if (playlistsOut.isEmpty()) {
            throw IllegalArgumentException("No playlists or tracks found in JSON file. Supported: Playlist1.json, YourLibrary.json.")
        }
        return playlistsOut
    }

    private fun parseGdprTrackObject(obj: JsonObject): Track? {
        val title = obj.str("trackName")
            .ifBlank { obj.str("track") }
            .ifBlank { obj.str("name") }
            .ifBlank { obj.str("title") }
        if (title.isBlank()) return null
        val artist = obj.str("artistName")
            .ifBlank { obj.str("artist") }
            .ifBlank { "Unknown Artist" }
        val album = obj.str("albumName").ifBlank { obj.str("album") }
        val uri = obj.str("trackUri").ifBlank { obj.str("uri") }
        val durationMs = obj["durationMs"]?.asLong() ?: obj["duration_ms"]?.asLong() ?: 0L
        return Track(
            id = "trk_${sha256Short("$artist::$title::$album", 12)}",
            title = title,
            artist = artist,
            album = album,
            durationMs = durationMs,
            spotifyUri = uri,
            source = "spotify"
        )
    }

    private fun extractCoverUrl(entity: JsonObject): String {
        val vi = entity["visualIdentity"]?.asObj()?.get("image")?.asArr()?.firstOrNull()?.asObj()?.str("url")
        if (!vi.isNullOrBlank()) return vi
        val ca = entity["coverArt"]?.asObj()?.get("sources")?.asArr()?.firstOrNull()?.asObj()?.str("url")
        if (!ca.isNullOrBlank()) return ca
        return ""
    }

    private fun JsonElement.asObj(): JsonObject? = this as? JsonObject
    private fun JsonElement.asArr(): JsonArray? = this as? JsonArray
    private fun JsonElement.asLong(): Long? = runCatching { this.jsonPrimitive.longOrNull }.getOrNull()
    private fun JsonObject.str(key: String): String =
        runCatching { this[key]?.jsonPrimitive?.contentOrNull?.trim().orEmpty() }.getOrDefault("")
}
