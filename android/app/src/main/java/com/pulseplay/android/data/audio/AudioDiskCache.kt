package com.pulseplay.android.data.audio

import com.pulseplay.android.data.model.ResolvedAudioStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.io.FileOutputStream
import java.security.MessageDigest
import java.util.Locale
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

@Serializable
data class AudioDiskCacheEntry(
    val key: String,
    val fileName: String,
    val mimeType: String = "audio/mp4",
    val sizeBytes: Long = 0L,
    val videoId: String = "",
    val bitrateKbps: Int = 128,
    val durationSec: Long = 0L,
    val title: String = "",
    val cachedAtMs: Long = 0L,
    val lastAccessedAtMs: Long = 0L
)

@Serializable
data class AudioDiskCacheIndex(
    val entries: Map<String, AudioDiskCacheEntry> = emptyMap()
)

class AudioDiskCache(
    private val cacheDir: File,
    httpClient: OkHttpClient = OkHttpClient(),
    private val maxBytes: Long = DEFAULT_MAX_BYTES,
    private val maxTracks: Int = MAX_CACHED_TRACKS,
    private val minTrackBytes: Long = MIN_CACHED_TRACK_BYTES,
    private val clockMs: () -> Long = { System.currentTimeMillis() }
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val lock = Any()
    private val entries = LinkedHashMap<String, AudioDiskCacheEntry>()
    private val inflight = HashSet<String>()
    private val lastPersistMs = AtomicLong(0L)
    private val indexFile = File(cacheDir, INDEX_FILE_NAME)
    private val downloadClient: OkHttpClient = httpClient.newBuilder()
        .connectTimeout(12, TimeUnit.SECONDS)
        .readTimeout(45, TimeUnit.SECONDS)
        .followRedirects(true)
        .followSslRedirects(true)
        .build()

    companion object {
        const val INDEX_FILE_NAME = "audio-cache-index.json"
        const val DEFAULT_MAX_BYTES = 512L * 1024L * 1024L
        const val MAX_SINGLE_TRACK_BYTES = 40L * 1024L * 1024L
        const val MIN_CACHED_TRACK_BYTES = 16L * 1024L
        const val MAX_CACHED_TRACKS = 400
        private const val TOUCH_PERSIST_INTERVAL_MS = 15_000L

        private val json = Json {
            ignoreUnknownKeys = true
            encodeDefaults = true
        }

        fun extFromMime(mime: String): String {
            val lower = mime.trim().lowercase(Locale.US)
            return when {
                lower.contains("webm") -> "webm"
                lower.contains("ogg") || lower.contains("opus") -> "ogg"
                lower.contains("mpeg") || lower.contains("mp3") -> "mp3"
                lower.contains("flac") -> "flac"
                lower.contains("wav") -> "wav"
                else -> "m4a"
            }
        }

        fun safeCacheFilename(lookupKey: String, mime: String): String {
            val digest = MessageDigest.getInstance("SHA-256")
                .digest(lookupKey.toByteArray(Charsets.UTF_8))
            val sb = StringBuilder(24)
            for (i in 0 until 12) {
                sb.append(String.format(Locale.US, "%02x", digest[i]))
            }
            return "$sb.${extFromMime(mime)}"
        }

        fun isSafeFilename(name: String): Boolean {
            if (name.isEmpty() || name.contains('/') || name.contains('\\') || name.contains("..")) {
                return false
            }
            return name.all { ch ->
                ch in '0'..'9' || ch in 'a'..'z' || ch in 'A'..'Z' || ch == '.' || ch == '_' || ch == '-'
            }
        }

        fun isPlayableDirectStreamUrl(rawUrl: String): Boolean {
            val lower = rawUrl.trim().lowercase(Locale.US)
            if (!lower.startsWith("https://") && !lower.startsWith("http://")) {
                return false
            }
            if (
                lower.contains(".m3u8") ||
                lower.contains("manifest.googlevideo.com") ||
                lower.contains("/api/manifest/")
            ) {
                return false
            }
            return true
        }

        fun normalizeAudioContentType(upstreamCt: String?, fallbackMime: String): String? {
            val cleanFallback = fallbackMime.trim().takeIf { it.startsWith("audio/", ignoreCase = true) }
                ?: "audio/mp4"
            if (upstreamCt.isNullOrBlank()) return cleanFallback
            val mime = upstreamCt.substringBefore(';').trim().lowercase(Locale.US)
            if (mime.isEmpty() || mime == "application/octet-stream") return cleanFallback
            if (mime.startsWith("audio/") || mime.startsWith("video/")) return mime
            return null
        }

        fun isLocalFileUri(streamUrl: String): Boolean =
            streamUrl.trim().startsWith("file:", ignoreCase = true)
    }

    init {
        cacheDir.mkdirs()
        loadAndPruneOnStartup()
    }

    private fun loadAndPruneOnStartup() {
        val loaded = runCatching {
            if (indexFile.isFile) {
                json.decodeFromString<AudioDiskCacheIndex>(indexFile.readText(Charsets.UTF_8))
            } else {
                AudioDiskCacheIndex()
            }
        }.getOrDefault(AudioDiskCacheIndex())

        var dirty = false
        synchronized(lock) {
            entries.clear()
            val referenced = HashSet<String>()
            for ((key, rec) in loaded.entries) {
                if (key.isBlank() || !isSafeFilename(rec.fileName) || rec.fileName == INDEX_FILE_NAME) {
                    dirty = true
                    continue
                }
                val file = File(cacheDir, rec.fileName)
                if (!file.isFile) {
                    dirty = true
                    continue
                }
                val actualLen = file.length()
                if (actualLen <= 0L || actualLen > MAX_SINGLE_TRACK_BYTES) {
                    runCatching { file.delete() }
                    dirty = true
                    continue
                }
                val fixed = if (rec.sizeBytes != actualLen) {
                    dirty = true
                    rec.copy(key = key, sizeBytes = actualLen)
                } else {
                    rec.copy(key = key)
                }
                entries[key] = fixed
                referenced.add(fixed.fileName)
            }

            cacheDir.listFiles()?.forEach { file ->
                if (!file.isFile) return@forEach
                val name = file.name
                if (name == INDEX_FILE_NAME) return@forEach
                if (name.endsWith(".part") || name !in referenced) {
                    runCatching { file.delete() }
                    dirty = true
                }
            }

            if (evictLruLocked().isNotEmpty()) {
                dirty = true
            }
            if (dirty) {
                persistIndexLocked()
            }
            lastPersistMs.set(clockMs())
        }
    }

    fun has(lookupKey: String): Boolean {
        if (lookupKey.isBlank()) return false
        synchronized(lock) {
            val rec = entries[lookupKey] ?: return false
            if (!isSafeFilename(rec.fileName)) return false
            return File(cacheDir, rec.fileName).isFile
        }
    }

    fun stats(): Pair<Int, Long> {
        synchronized(lock) {
            var totalBytes = 0L
            for (rec in entries.values) {
                totalBytes += rec.sizeBytes.coerceAtLeast(0L)
            }
            return entries.size to totalBytes
        }
    }

    fun getCachedStream(lookupKey: String): ResolvedAudioStream? {
        if (lookupKey.isBlank()) return null
        val now = clockMs()
        var snapshotToPersist: AudioDiskCacheIndex? = null
        val hit: AudioDiskCacheEntry
        val file: File

        synchronized(lock) {
            val rec = entries[lookupKey] ?: return null
            if (!isSafeFilename(rec.fileName)) {
                entries.remove(lookupKey)
                persistIndexLocked()
                return null
            }
            file = File(cacheDir, rec.fileName)
            if (!file.isFile || file.length() <= 0L) {
                entries.remove(lookupKey)
                persistIndexLocked()
                return null
            }
            val updated = rec.copy(lastAccessedAtMs = now)
            entries[lookupKey] = updated
            hit = updated
            val prev = lastPersistMs.get()
            if (now - prev >= TOUCH_PERSIST_INTERVAL_MS && lastPersistMs.compareAndSet(prev, now)) {
                snapshotToPersist = AudioDiskCacheIndex(LinkedHashMap(entries))
            }
        }

        snapshotToPersist?.let { snap ->
            scope.launch { writeIndexSnapshot(snap) }
        }

        return ResolvedAudioStream(
            videoId = hit.videoId,
            streamUrl = file.toURI().toString(),
            mimeType = hit.mimeType,
            bitrateKbps = hit.bitrateKbps.coerceAtLeast(64),
            durationSec = hit.durationSec.coerceAtLeast(0L),
            title = hit.title,
            expiresAtMs = Long.MAX_VALUE
        )
    }

    fun invalidate(lookupKey: String): Boolean {
        if (lookupKey.isBlank()) return false
        synchronized(lock) {
            val removed = entries.remove(lookupKey) ?: return false
            if (isSafeFilename(removed.fileName)) {
                runCatching { File(cacheDir, removed.fileName).delete() }
            }
            lastPersistMs.set(clockMs())
            persistIndexLocked()
            return true
        }
    }

    fun clear() {
        synchronized(lock) {
            entries.values.forEach { rec ->
                if (isSafeFilename(rec.fileName)) {
                    runCatching { File(cacheDir, rec.fileName).delete() }
                }
            }
            entries.clear()
            cacheDir.listFiles()?.forEach { file ->
                if (file.isFile && file.name != INDEX_FILE_NAME) {
                    runCatching { file.delete() }
                }
            }
            lastPersistMs.set(clockMs())
            persistIndexLocked()
        }
    }

    fun recordExistingFile(
        lookupKey: String,
        fileName: String,
        stream: ResolvedAudioStream,
        sizeBytes: Long
    ): Result<AudioDiskCacheEntry> = runCatching {
        if (lookupKey.isBlank()) throw IllegalArgumentException("Lookup key is required.")
        if (!isSafeFilename(fileName) || fileName == INDEX_FILE_NAME) {
            throw IllegalArgumentException("Unsafe cache filename.")
        }
        if (sizeBytes <= 0L || sizeBytes > MAX_SINGLE_TRACK_BYTES || sizeBytes > maxBytes) {
            throw IllegalArgumentException("Cached audio size out of bounds.")
        }
        val now = clockMs()
        val entry = AudioDiskCacheEntry(
            key = lookupKey,
            fileName = fileName,
            mimeType = stream.mimeType.ifBlank { "audio/mp4" },
            sizeBytes = sizeBytes,
            videoId = stream.videoId,
            bitrateKbps = stream.bitrateKbps.coerceAtLeast(64),
            durationSec = stream.durationSec.coerceAtLeast(0L),
            title = stream.title,
            cachedAtMs = now,
            lastAccessedAtMs = now
        )
        synchronized(lock) {
            val previous = entries[lookupKey]
            if (previous != null && previous.fileName != fileName && isSafeFilename(previous.fileName)) {
                runCatching { File(cacheDir, previous.fileName).delete() }
            }
            entries[lookupKey] = entry
            evictLruLocked()
            lastPersistMs.set(now)
            persistIndexLocked()
        }
        entry
    }

    fun cacheInBackground(
        lookupKey: String,
        stream: ResolvedAudioStream,
        userAgent: String = OkHttpNewPipeDownloader.USER_AGENT
    ) {
        if (lookupKey.isBlank() || isLocalFileUri(stream.streamUrl)) return
        if (!isPlayableDirectStreamUrl(stream.streamUrl)) return
        if (has(lookupKey)) return
        scope.launch {
            downloadAndCache(lookupKey, stream, userAgent)
        }
    }

    fun downloadAndCache(
        lookupKey: String,
        stream: ResolvedAudioStream,
        userAgent: String = OkHttpNewPipeDownloader.USER_AGENT
    ): Result<AudioDiskCacheEntry> {
        if (lookupKey.isBlank()) return Result.failure(IllegalArgumentException("Lookup key is required."))
        if (isLocalFileUri(stream.streamUrl) || !isPlayableDirectStreamUrl(stream.streamUrl)) {
            return Result.failure(IllegalArgumentException("Not a direct remote audio URL."))
        }
        if (has(lookupKey)) {
            synchronized(lock) {
                entries[lookupKey]?.let { return Result.success(it) }
            }
        }
        synchronized(lock) {
            if (!inflight.add(lookupKey)) {
                return Result.failure(IllegalStateException("Audio cache download already in progress."))
            }
        }

        var partFile: File? = null
        return try {
            val request = Request.Builder()
                .url(stream.streamUrl)
                .header("User-Agent", userAgent.ifBlank { OkHttpNewPipeDownloader.USER_AGENT })
                .header("Range", "bytes=0-")
                .build()

            downloadClient.newCall(request).execute().use { response ->
                if (response.code != 200 && response.code != 206) {
                    throw IllegalStateException("Audio cache download failed with HTTP ${response.code}.")
                }
                val normalizedMime = normalizeAudioContentType(
                    response.header("Content-Type"),
                    stream.mimeType
                ) ?: throw IllegalStateException("Unexpected non-audio Content-Type.")

                val body = response.body ?: throw IllegalStateException("Empty audio response body.")
                val declaredLength = body.contentLength()
                if (declaredLength > MAX_SINGLE_TRACK_BYTES || declaredLength > maxBytes) {
                    throw IllegalStateException("Audio track exceeds cache size cap.")
                }

                val fileName = safeCacheFilename(lookupKey, normalizedMime)
                val finalFile = File(cacheDir, fileName)
                val tempFile = File(cacheDir, "$fileName.${clockMs()}.part")
                partFile = tempFile
                cacheDir.mkdirs()

                var written = 0L
                body.byteStream().use { input ->
                    FileOutputStream(tempFile).use { output ->
                        val buffer = ByteArray(32 * 1024)
                        while (true) {
                            val n = input.read(buffer)
                            if (n < 0) break
                            if (n == 0) continue
                            written += n
                            if (written > MAX_SINGLE_TRACK_BYTES || written > maxBytes) {
                                throw IllegalStateException("Audio cache download exceeded size cap.")
                            }
                            output.write(buffer, 0, n)
                        }
                        output.flush()
                    }
                }

                if (written < minTrackBytes) {
                    throw IllegalStateException("Downloaded audio file is smaller than minimum size.")
                }
                if (declaredLength > 0L && written != declaredLength) {
                    throw IllegalStateException("Truncated audio cache download ($written / $declaredLength bytes).")
                }

                if (finalFile.exists()) {
                    finalFile.delete()
                }
                if (!tempFile.renameTo(finalFile)) {
                    tempFile.copyTo(finalFile, overwrite = true)
                    tempFile.delete()
                }
                partFile = null

                recordExistingFile(
                    lookupKey = lookupKey,
                    fileName = fileName,
                    stream = stream.copy(mimeType = normalizedMime),
                    sizeBytes = written
                ).getOrThrow()
            }.let { Result.success(it) }
        } catch (err: Throwable) {
            partFile?.let { runCatching { it.delete() } }
            Result.failure(err)
        } finally {
            synchronized(lock) {
                inflight.remove(lookupKey)
            }
        }
    }

    private fun evictLruLocked(): List<String> {
        var totalBytes = 0L
        for (rec in entries.values) {
            totalBytes += rec.sizeBytes.coerceAtLeast(0L)
        }
        if (totalBytes <= maxBytes && entries.size <= maxTracks) {
            return emptyList()
        }
        val ordered = entries.values.sortedWith(
            compareBy<AudioDiskCacheEntry>({ it.lastAccessedAtMs }, { it.cachedAtMs }, { it.key })
        )
        val evicted = ArrayList<String>()
        for (candidate in ordered) {
            if (totalBytes <= maxBytes && entries.size <= maxTracks) break
            val removed = entries.remove(candidate.key) ?: continue
            totalBytes = (totalBytes - removed.sizeBytes).coerceAtLeast(0L)
            if (isSafeFilename(removed.fileName)) {
                runCatching { File(cacheDir, removed.fileName).delete() }
            }
            evicted.add(candidate.key)
        }
        return evicted
    }

    private fun persistIndexLocked() {
        val snapshot = AudioDiskCacheIndex(LinkedHashMap(entries))
        writeIndexSnapshot(snapshot)
    }

    private fun writeIndexSnapshot(snapshot: AudioDiskCacheIndex) {
        runCatching {
            cacheDir.mkdirs()
            val encoded = json.encodeToString(snapshot)
            val tmp = File(cacheDir, "$INDEX_FILE_NAME.tmp")
            tmp.writeText(encoded, Charsets.UTF_8)
            if (!tmp.renameTo(indexFile)) {
                indexFile.writeText(encoded, Charsets.UTF_8)
                tmp.delete()
            }
        }
    }
}
