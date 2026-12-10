package com.pulseplay.android.data.catalog

import com.pulseplay.android.data.model.AlbumDetails
import com.pulseplay.android.data.model.AlbumSummary
import com.pulseplay.android.data.model.Artist
import com.pulseplay.android.data.model.ArtistProfile
import com.pulseplay.android.data.model.HistoryData
import com.pulseplay.android.data.model.HomeFeed
import com.pulseplay.android.data.model.LibraryData
import com.pulseplay.android.data.model.MixCard
import com.pulseplay.android.data.model.SearchResponse
import com.pulseplay.android.data.model.ShowcaseCard
import com.pulseplay.android.data.model.StationCard
import com.pulseplay.android.data.model.StationDetails
import com.pulseplay.android.data.model.TopSearchResult
import com.pulseplay.android.data.model.Track
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import java.net.URLEncoder
import java.util.concurrent.ConcurrentHashMap

class DeezerCatalogClient(
    private val httpClient: OkHttpClient
) {
    private val json = Json { ignoreUnknownKeys = true }

    private data class CacheEntry(val body: String, val expiresAtMs: Long)
    private val cache = ConcurrentHashMap<String, CacheEntry>()

    companion object {
        private const val BASE_URL = "https://api.deezer.com"
        private const val MAX_CACHE_ENTRIES = 600
        private val VALID_ID_REGEX = Regex("""^\d{1,20}$""")

        val ARAB_SEED_ARTISTS = listOf(
            "AL SHAMI", "Amr Diab", "Siilawy", "Nassif Zeytoun",
            "Amjad Jomaa", "Marwan Pablo", "Cairokee", "Ramy Sabry",
            "TUL8TE", "Sherine", "Elissa", "Tamer Hosny"
        )

        val GLOBAL_SEED_ARTISTS = listOf(
            "The Weeknd", "Eminem", "Drake", "Adele", "Travis Scott", "Billie Eilish"
        )

        val MIX_ACCENTS = listOf(
            "#4ade80", "#c084fc", "#fb7185", "#38bdf8",
            "#facc15", "#fb923c", "#2dd4bf", "#a78bfa"
        )

        val RADIO_PASTELS = listOf(
            "#b8b8ff", "#ff99c8", "#c7a4ff", "#f896d8",
            "#ffe047", "#7bdcb5", "#ffb385", "#90dbf4"
        )

        fun isValidDeezerId(id: String): Boolean = VALID_ID_REGEX.matches(id.trim())

        fun normalizeTrackSignature(track: Track): String {
            val primaryArtist = track.artist.split(",", "&", "feat.", "ft.", " x ", ignoreCase = true)
                .firstOrNull()?.trim().orEmpty().lowercase()
            val cleanTitle = track.title.replace(Regex("""(\([^)]*\)|\[[^\]]*\])"""), " ")
                .replace(Regex("""[^\p{L}\p{N}]+"""), " ")
                .trim()
                .lowercase()
            return "$primaryArtist::$cleanTitle"
        }

        fun deduplicateRadioTracks(
            candidates: List<Track>,
            excludeTracks: List<Track>,
            limit: Int = 18
        ): List<Track> {
            val excludedIds = excludeTracks.mapTo(HashSet()) { it.id }
            val excludedSigs = excludeTracks.mapTo(HashSet()) { normalizeTrackSignature(it) }
            val seenIds = HashSet<String>(excludedIds)
            val seenSigs = HashSet<String>(excludedSigs)
            val artistCounts = HashMap<String, Int>()
            val primaryPass = mutableListOf<Track>()
            val overflowPass = mutableListOf<Track>()

            for (track in candidates) {
                if (track.title.isBlank()) continue
                val sig = normalizeTrackSignature(track)
                if (!seenIds.add(track.id) || !seenSigs.add(sig)) continue
                val artistKey = track.artist.split(",", "&", "feat.", "ft.", ignoreCase = true)
                    .firstOrNull()?.trim().orEmpty().lowercase()
                val count = artistCounts[artistKey] ?: 0
                if (count < 2) {
                    artistCounts[artistKey] = count + 1
                    primaryPass.add(track)
                } else {
                    overflowPass.add(track)
                }
                if (primaryPass.size >= limit) break
            }

            if (primaryPass.size < limit) {
                for (track in overflowPass) {
                    primaryPass.add(track)
                    if (primaryPass.size >= limit) break
                }
            }
            return primaryPass.take(limit)
        }

        fun extractUserTopArtists(
            favoriteArtists: List<String>,
            history: HistoryData,
            library: LibraryData,
            limit: Int = 8
        ): List<String> {
            val scores = LinkedHashMap<String, Pair<String, Int>>()
            fun bump(rawArtist: String, points: Int) {
                val primary = rawArtist.split(",", "&", "feat.", "ft.", " x ", ignoreCase = true)
                    .firstOrNull()?.trim().orEmpty()
                if (primary.length < 2 || primary.equals("Unknown Artist", ignoreCase = true)) return
                val key = primary.lowercase()
                val existing = scores[key]
                scores[key] = Pair(existing?.first ?: primary, (existing?.second ?: 0) + points)
            }

            favoriteArtists.forEach { bump(it, 8) }
            history.recentTracks.forEach { bump(it.artist, 4) }
            library.likedTracks.forEach { bump(it.artist, 3) }
            library.playlists.forEach { pl ->
                pl.tracks.take(40).forEach { bump(it.artist, 1) }
            }

            return scores.values
                .sortedByDescending { it.second }
                .take(limit)
                .map { it.first }
        }
    }

    private suspend fun fetchJson(path: String, ttlSeconds: Long): JsonObject? = withContext(Dispatchers.IO) {
        val now = System.currentTimeMillis()
        cache[path]?.let { entry ->
            if (entry.expiresAtMs > now) {
                return@withContext runCatching { json.parseToJsonElement(entry.body).jsonObject }.getOrNull()
            } else {
                cache.remove(path)
            }
        }

        val req = Request.Builder()
            .url("$BASE_URL$path")
            .header("Accept", "application/json")
            .build()

        runCatching {
            httpClient.newCall(req).execute().use { resp ->
                if (!resp.isSuccessful) return@use null
                val body = resp.body?.string().orEmpty()
                if (body.isBlank()) return@use null
                val parsed = json.parseToJsonElement(body).jsonObject
                if (parsed.containsKey("error")) return@use null
                if (cache.size >= MAX_CACHE_ENTRIES) {
                    val expired = cache.entries.filter { it.value.expiresAtMs <= now }.map { it.key }
                    expired.forEach { cache.remove(it) }
                    if (cache.size >= MAX_CACHE_ENTRIES) {
                        cache.keys.take(100).forEach { cache.remove(it) }
                    }
                }
                cache[path] = CacheEntry(body, now + ttlSeconds * 1000L)
                parsed
            }
        }.getOrNull()
    }

    suspend fun getHomeFeed(
        favoriteArtists: List<String>,
        history: HistoryData,
        library: LibraryData
    ): HomeFeed = coroutineScope {
        val userTop = extractUserTopArtists(favoriteArtists, history, library, limit = 8)
        val seenNames = HashSet<String>()
        val artistPool = buildList {
            for (name in userTop + ARAB_SEED_ARTISTS + GLOBAL_SEED_ARTISTS) {
                val clean = name.trim()
                if (clean.isNotEmpty() && seenNames.add(clean.lowercase())) {
                    add(clean)
                    if (size >= 16) break
                }
            }
        }

        val resolvedDeferred = artistPool.map { name ->
            async { resolveArtistByName(name) }
        }
        val chart0Deferred = async { fetchJson("/chart/0?limit=20", 900) }
        val chartPopDeferred = async { fetchJson("/chart/132?limit=12", 900) }
        val chartRapDeferred = async { fetchJson("/chart/116?limit=12", 900) }

        val resolvedArtists = resolvedDeferred.awaitAll().filterNotNull().distinctBy { it.id }
        val chart0 = chart0Deferred.await()
        val chartPop = chartPopDeferred.await()
        val chartRap = chartRapDeferred.await()

        val arabSet = ARAB_SEED_ARTISTS.mapTo(HashSet()) { it.lowercase() }

        // Related artists for first 8 seeds (Top Mixes + Radio Stations)
        val mixSeeds = resolvedArtists.take(8)
        val relatedLists = mixSeeds.map { artist ->
            async { artist to getRelatedArtists(artist.id, limit = 4) }
        }.awaitAll()

        val topMixes = relatedLists.mapIndexed { idx, (artist, related) ->
            val region = if (arabSet.contains(artist.name.lowercase())) "arab" else "global"
            val subtitle = if (related.isNotEmpty()) {
                related.take(3).joinToString(", ") { it.name } + " and more"
            } else {
                "${artist.name} essentials"
            }
            MixCard(
                id = "mix_${artist.id}",
                artistId = artist.id,
                artistName = artist.name,
                title = "${artist.name} Mix",
                subtitle = subtitle,
                image = artist.image,
                accentColorHex = MIX_ACCENTS[idx % MIX_ACCENTS.size],
                region = region
            )
        }

        val stations = relatedLists.mapIndexed { idx, (artist, related) ->
            val region = if (arabSet.contains(artist.name.lowercase())) "arab" else "global"
            val leftImg = related.getOrNull(0)?.image?.ifBlank { artist.image } ?: artist.image
            val rightImg = related.getOrNull(1)?.image?.ifBlank { leftImg } ?: leftImg
            val subtitle = if (related.isNotEmpty()) {
                "With ${related.take(2).joinToString(", ") { it.name }}"
            } else {
                "Endless ${artist.name} station"
            }
            StationCard(
                id = "radio_${artist.id}",
                artistId = artist.id,
                artistName = artist.name,
                title = "${artist.name} Radio",
                subtitle = subtitle,
                centerImage = artist.image,
                leftImage = leftImg,
                rightImage = rightImg,
                bgColorHex = RADIO_PASTELS[idx % RADIO_PASTELS.size],
                region = region
            )
        }

        // Arab Trending: top tracks from resolved Arab seed artists, round-robin
        val arabArtists = resolvedArtists.filter { arabSet.contains(it.name.lowercase()) }.take(8)
        val arabTopLists = arabArtists.map { artist ->
            async { getArtistTopTracks(artist.id, limit = 3) }
        }.awaitAll()
        val arabTrending = roundRobinTracks(arabTopLists, maxPerBucket = 3)

        // Recommended Today: related artists from first 4 mix seeds
        val recArtists = relatedLists.take(4)
            .flatMap { it.second.take(2) }
            .distinctBy { it.id }
            .take(6)
        val recTopLists = recArtists.map { artist ->
            async { getArtistTopTracks(artist.id, limit = 3) }
        }.awaitAll()
        val recommendedToday = roundRobinTracks(recTopLists, maxPerBucket = 3)

        // Global / English Pop & Rap interleaved
        val globalChartTracks = parseTrackList(chart0?.get("tracks")?.asObj()?.get("data")?.asArr())
        val popChartTracks = parseTrackList(chartPop?.get("tracks")?.asObj()?.get("data")?.asArr())
        val rapChartTracks = parseTrackList(chartRap?.get("tracks")?.asObj()?.get("data")?.asArr())
        val globalTracks = roundRobinTracks(listOf(globalChartTracks, popChartTracks, rapChartTracks), maxPerBucket = 16)

        // Global Artists + Favorite Artists padded to 16
        val chartArtists = parseArtistList(chart0?.get("artists")?.asObj()?.get("data")?.asArr())
        val favoriteArtistList = (resolvedArtists + chartArtists).distinctBy { it.id }.take(16)

        // Global Albums
        val globalAlbums = parseAlbumList(chart0?.get("albums")?.asObj()?.get("data")?.asArr())

        // Made For You Showcase Cards
        val madeForYou = buildList {
            topMixes.getOrNull(0)?.let { m ->
                add(ShowcaseCard(m.id, "mix", m.artistId, "MADE FOR YOU", m.title, m.subtitle, m.image, m.accentColorHex, m.region))
            }
            stations.getOrNull(1)?.let { s ->
                add(ShowcaseCard(s.id, "radio", s.artistId, "MORE LIKE ${s.artistName.uppercase()}", s.title, s.subtitle, s.centerImage, s.bgColorHex, s.region))
            }
            topMixes.getOrNull(2)?.let { m ->
                add(ShowcaseCard(m.id, "mix", m.artistId, "ARAB SPOTLIGHT", m.title, m.subtitle, m.image, m.accentColorHex, "arab"))
            }
            stations.getOrNull(4)?.let { s ->
                add(ShowcaseCard(s.id, "radio", s.artistId, "GLOBAL RADIO", s.title, s.subtitle, s.centerImage, s.bgColorHex, "global"))
            }
        }

        HomeFeed(
            topMixes = topMixes,
            stations = stations,
            favoriteArtists = favoriteArtistList,
            arabTrending = arabTrending,
            recommendedToday = recommendedToday,
            madeForYou = madeForYou,
            globalTracks = globalTracks,
            globalAlbums = globalAlbums
        )
    }

    suspend fun searchCatalog(query: String): SearchResponse = coroutineScope {
        val clean = query.trim()
        if (clean.isEmpty()) return@coroutineScope SearchResponse(source = "deezer")
        val encoded = encode(clean)

        val tracksDef = async { fetchJson("/search/track?q=$encoded&limit=20", 600) }
        val artistsDef = async { fetchJson("/search/artist?q=$encoded&limit=10", 600) }
        val albumsDef = async { fetchJson("/search/album?q=$encoded&limit=10", 600) }

        val tracks = parseTrackList(tracksDef.await()?.get("data")?.asArr())
        val artists = parseArtistList(artistsDef.await()?.get("data")?.asArr())
        val albums = parseAlbumList(albumsDef.await()?.get("data")?.asArr())

        val topArtist = artists.firstOrNull()
        val topTrack = tracks.firstOrNull()
        val topResult: TopSearchResult? = when {
            topArtist != null && (topArtist.name.equals(clean, ignoreCase = true) ||
                topArtist.name.startsWith(clean, ignoreCase = true)) -> TopSearchResult.ArtistHit(topArtist)
            topTrack != null -> TopSearchResult.TrackHit(topTrack)
            topArtist != null -> TopSearchResult.ArtistHit(topArtist)
            else -> null
        }

        SearchResponse(
            source = "deezer",
            topResult = topResult,
            tracks = tracks,
            artists = artists,
            albums = albums
        )
    }

    suspend fun getArtistProfile(artistId: String?, artistName: String? = null): ArtistProfile? = coroutineScope {
        val resolvedId = when {
            !artistId.isNullOrBlank() && isValidDeezerId(artistId) -> artistId.trim()
            !artistName.isNullOrBlank() -> resolveArtistByName(artistName)?.id
            else -> null
        } ?: return@coroutineScope artistName?.takeIf { it.isNotBlank() }?.let {
            ArtistProfile(id = "", name = it)
        }

        val infoDef = async { fetchJson("/artist/$resolvedId", 1200) }
        val topDef = async { getArtistTopTracks(resolvedId, limit = 15) }
        val albumsDef = async { fetchJson("/artist/$resolvedId/albums?limit=12", 1200) }
        val relatedDef = async { getRelatedArtists(resolvedId, limit = 8) }

        val info = infoDef.await()
        val artist = info?.let { parseArtist(it) }
            ?: Artist(id = resolvedId, name = artistName.orEmpty().ifBlank { "Artist" })
        val albums = parseAlbumList(albumsDef.await()?.get("data")?.asArr(), fallbackArtist = artist)

        ArtistProfile(
            id = artist.id,
            name = artist.name,
            image = artist.image,
            fans = artist.fans,
            albumCount = artist.albumCount,
            topTracks = topDef.await(),
            albums = albums,
            relatedArtists = relatedDef.await()
        )
    }

    suspend fun getAlbumDetails(albumId: String): AlbumDetails? = withContext(Dispatchers.IO) {
        if (!isValidDeezerId(albumId)) return@withContext null
        val obj = fetchJson("/album/$albumId", 1200) ?: return@withContext null
        val artistObj = obj["artist"]?.asObj()
        val albumImage = pickImage(obj, "cover_xl", "cover_big", "cover_medium", "cover")
        val tracks = parseTrackList(obj["tracks"]?.asObj()?.get("data")?.asArr(), parentAlbum = obj)

        AlbumDetails(
            id = obj.str("id"),
            title = obj.str("title"),
            artist = artistObj?.str("name").orEmpty(),
            artistId = artistObj?.str("id").orEmpty(),
            image = albumImage,
            releaseDate = obj.str("release_date"),
            trackCount = obj["nb_tracks"]?.asInt() ?: tracks.size,
            tracks = tracks
        )
    }

    suspend fun getArtistRadio(artistId: String, kind: String = "radio"): StationDetails? = coroutineScope {
        if (!isValidDeezerId(artistId)) return@coroutineScope null
        val infoDef = async { fetchJson("/artist/$artistId", 1200) }
        val radioDef = async { fetchJson("/artist/$artistId/radio?limit=25", 1200) }
        val topDef = async { getArtistTopTracks(artistId, limit = 8) }
        val relatedDef = async { getRelatedArtists(artistId, limit = 6) }

        val artist = infoDef.await()?.let { parseArtist(it) }
            ?: Artist(id = artistId, name = "Artist")
        val radioTracks = parseTrackList(radioDef.await()?.get("data")?.asArr())
        val topTracks = topDef.await()
        val related = relatedDef.await()

        val merged = LinkedHashMap<String, Track>()
        topTracks.take(4).forEach { merged[it.id] = it }
        radioTracks.forEach { merged.putIfAbsent(it.id, it) }
        topTracks.drop(4).forEach { merged.putIfAbsent(it.id, it) }

        val title = if (kind == "mix") "${artist.name} Mix" else "${artist.name} Radio"
        val subtitle = if (related.isNotEmpty()) {
            "Featuring ${related.take(3).joinToString(", ") { it.name }} and more"
        } else {
            "Non-stop ${artist.name} essentials"
        }

        StationDetails(
            id = "${kind}_$artistId",
            kind = kind,
            title = title,
            artistName = artist.name,
            artistId = artist.id,
            image = artist.image,
            relatedImages = related.mapNotNull { it.image.takeIf(String::isNotBlank) }.take(4),
            subtitle = subtitle,
            tracks = merged.values.toList()
        )
    }

    suspend fun getRelatedTracksForSeed(
        seed: Track,
        excludeTracks: List<Track> = emptyList(),
        limit: Int = 18
    ): List<Track> = coroutineScope {
        val rawDeezerTrackId = seed.id.removePrefix("dz_").takeIf { isValidDeezerId(it) }
        val resolvedArtistId = when {
            isValidDeezerId(seed.artistId) -> seed.artistId.trim()
            seed.artist.isNotBlank() -> resolveArtistByName(seed.artist)?.id
            else -> null
        }

        val trackRelatedDef = async {
            if (rawDeezerTrackId != null) {
                parseTrackList(fetchJson("/track/$rawDeezerTrackId/related?limit=20", 1200)?.get("data")?.asArr())
            } else {
                emptyList()
            }
        }
        val artistRadioDef = async {
            if (resolvedArtistId != null && isValidDeezerId(resolvedArtistId)) {
                parseTrackList(fetchJson("/artist/$resolvedArtistId/radio?limit=25", 1200)?.get("data")?.asArr())
            } else {
                emptyList()
            }
        }
        val artistTopDef = async {
            if (resolvedArtistId != null && isValidDeezerId(resolvedArtistId)) {
                getArtistTopTracks(resolvedArtistId, limit = 10)
            } else {
                emptyList()
            }
        }

        val combined = buildList {
            addAll(trackRelatedDef.await())
            addAll(artistRadioDef.await())
            addAll(artistTopDef.await())
        }

        val deduped = deduplicateRadioTracks(
            candidates = combined,
            excludeTracks = listOf(seed) + excludeTracks,
            limit = limit
        )
        if (deduped.isNotEmpty() || seed.artist.isBlank()) {
            return@coroutineScope deduped
        }

        val fallback = searchCatalog(seed.artist).tracks
        deduplicateRadioTracks(
            candidates = fallback,
            excludeTracks = listOf(seed) + excludeTracks,
            limit = limit
        )
    }

    private suspend fun resolveArtistByName(name: String): Artist? {
        val clean = name.trim()
        if (clean.isEmpty()) return null
        val resp = fetchJson("/search/artist?q=${encode(clean)}&limit=3", 3600) ?: return null
        val artists = parseArtistList(resp["data"]?.asArr())
        return artists.firstOrNull { it.name.equals(clean, ignoreCase = true) } ?: artists.firstOrNull()
    }

    private suspend fun getArtistTopTracks(artistId: String, limit: Int): List<Track> {
        if (!isValidDeezerId(artistId)) return emptyList()
        val resp = fetchJson("/artist/$artistId/top?limit=$limit", 1800) ?: return emptyList()
        return parseTrackList(resp["data"]?.asArr())
    }

    private suspend fun getRelatedArtists(artistId: String, limit: Int): List<Artist> {
        if (!isValidDeezerId(artistId)) return emptyList()
        val resp = fetchJson("/artist/$artistId/related?limit=$limit", 3600) ?: return emptyList()
        return parseArtistList(resp["data"]?.asArr())
    }

    private fun roundRobinTracks(buckets: List<List<Track>>, maxPerBucket: Int): List<Track> {
        val seen = HashSet<String>()
        val result = mutableListOf<Track>()
        for (rank in 0 until maxPerBucket) {
            for (bucket in buckets) {
                val track = bucket.getOrNull(rank) ?: continue
                if (seen.add(track.id)) result.add(track)
            }
        }
        return result
    }

    internal fun parseTrackList(arr: JsonArray?, parentAlbum: JsonObject? = null): List<Track> {
        if (arr == null) return emptyList()
        return arr.mapNotNull { elem ->
            val obj = elem.asObj() ?: return@mapNotNull null
            parseTrack(obj, parentAlbum)
        }
    }

    internal fun parseTrack(obj: JsonObject, parentAlbum: JsonObject? = null): Track? {
        val rawId = obj.str("id")
        val title = obj.str("title").ifBlank { obj.str("title_short") }
        if (rawId.isBlank() || title.isBlank()) return null

        val artistObj = obj["artist"]?.asObj() ?: parentAlbum?.get("artist")?.asObj()
        val albumObj = obj["album"]?.asObj() ?: parentAlbum
        val durationSec = obj["duration"]?.asLong() ?: 0L

        val image = albumObj?.let { pickImage(it, "cover_big", "cover_xl", "cover_medium", "cover") }
            ?.ifBlank { null }
            ?: artistObj?.let { pickImage(it, "picture_big", "picture_xl", "picture_medium", "picture") }.orEmpty()

        return Track(
            id = "dz_$rawId",
            title = title,
            artist = artistObj?.str("name").orEmpty().ifBlank { "Unknown Artist" },
            artistId = artistObj?.str("id").orEmpty(),
            artistImage = artistObj?.let { pickImage(it, "picture_medium", "picture_big", "picture") }.orEmpty(),
            album = albumObj?.str("title").orEmpty(),
            albumId = albumObj?.str("id").orEmpty(),
            durationMs = durationSec * 1000L,
            image = image,
            previewUrl = obj.str("preview"),
            source = "catalog"
        )
    }

    private fun parseArtistList(arr: JsonArray?): List<Artist> {
        if (arr == null) return emptyList()
        return arr.mapNotNull { it.asObj()?.let(::parseArtist) }
    }

    private fun parseArtist(obj: JsonObject): Artist? {
        val id = obj.str("id")
        val name = obj.str("name")
        if (id.isBlank() || name.isBlank()) return null
        return Artist(
            id = id,
            name = name,
            image = pickImage(obj, "picture_xl", "picture_big", "picture_medium", "picture"),
            fans = obj["nb_fan"]?.asLong() ?: 0L,
            albumCount = obj["nb_album"]?.asLong() ?: 0L
        )
    }

    private fun parseAlbumList(arr: JsonArray?, fallbackArtist: Artist? = null): List<AlbumSummary> {
        if (arr == null) return emptyList()
        return arr.mapNotNull { elem ->
            val obj = elem.asObj() ?: return@mapNotNull null
            val id = obj.str("id")
            val title = obj.str("title")
            if (id.isBlank() || title.isBlank()) return@mapNotNull null
            val artistObj = obj["artist"]?.asObj()
            AlbumSummary(
                id = id,
                title = title,
                artist = artistObj?.str("name")?.ifBlank { null } ?: fallbackArtist?.name.orEmpty(),
                artistId = artistObj?.str("id")?.ifBlank { null } ?: fallbackArtist?.id.orEmpty(),
                image = pickImage(obj, "cover_big", "cover_xl", "cover_medium", "cover"),
                releaseDate = obj.str("release_date"),
                trackCount = obj["nb_tracks"]?.asInt() ?: 0
            )
        }
    }

    private fun pickImage(obj: JsonObject, vararg keys: String): String {
        for (k in keys) {
            val v = obj.str(k)
            if (v.isNotBlank()) return v
        }
        return ""
    }

    private fun encode(s: String): String = URLEncoder.encode(s, "UTF-8")
    private fun JsonElement.asObj(): JsonObject? = this as? JsonObject
    private fun JsonElement.asArr(): JsonArray? = this as? JsonArray
    private fun JsonElement.asLong(): Long? = runCatching { this.jsonPrimitive.longOrNull }.getOrNull()
    private fun JsonElement.asInt(): Int? = runCatching { this.jsonPrimitive.intOrNull }.getOrNull()
    private fun JsonObject.str(key: String): String =
        runCatching { this[key]?.jsonPrimitive?.contentOrNull?.trim().orEmpty() }.getOrDefault("")
}
