package com.pulseplay.android

import com.pulseplay.android.data.audio.AudioDiskCache
import com.pulseplay.android.data.audio.YouTubeAudioResolver
import com.pulseplay.android.data.model.ResolvedAudioStream
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.store.PulseStore
import kotlinx.coroutines.test.runTest
import okhttp3.OkHttpClient
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.BufferedReader
import java.io.File
import java.io.InputStreamReader
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference
import kotlin.concurrent.thread

class AndroidV128ParityTest {

    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun innerTubeVisionOs_visitorSessionAndRequestBody_parseAndFormatCorrectly() {
        val rawSwJsData = ")]}'\n[[null,null,[[[null,null,null,null,null,null,null,null,null,null,null,null,null,\"Cgt2aXNpdG9yX3Rva2VuXzEyMzQ1Njc4OTA=\"]]]]]"
        assertEquals(
            "Cgt2aXNpdG9yX3Rva2VuXzEyMzQ1Njc4OTA=",
            YouTubeAudioResolver.parseSwJsDataVisitorId(rawSwJsData)
        )
        assertNull(YouTubeAudioResolver.parseSwJsDataVisitorId(")]}'\n[[null,null,[[[null,null,null,null,null,null,null,null,null,null,null,null,null,\"short\"]]]]]"))
        assertNull(YouTubeAudioResolver.parseSwJsDataVisitorId("not-json"))

        val cookieHeader = YouTubeAudioResolver.buildInnerTubeCookieHeader(
            listOf("YSC=abc123; Path=/; HttpOnly", "VISITOR_INFO1_LIVE=xyz789; Domain=.youtube.com", "malformed")
        )
        assertEquals(
            "PREF=hl=en&tz=UTC; SOCS=CAI; YSC=abc123; VISITOR_INFO1_LIVE=xyz789",
            cookieHeader
        )

        val body = YouTubeAudioResolver.buildVisionOsPlayerRequestBody(
            videoId = "fHI8X4OXluQ",
            visitorData = "Cgt2aXNpdG9yX3Rva2VuXzEyMzQ1Njc4OTA="
        )
        assertTrue(body.contains("\"clientName\":\"VISIONOS\""))
        assertTrue(body.contains("\"clientVersion\":\"1.02\""))
        assertTrue(body.contains("\"videoId\":\"fHI8X4OXluQ\""))
        assertTrue(body.contains("\"visitorData\":\"Cgt2aXNpdG9yX3Rva2VuXzEyMzQ1Njc4OTA=\""))
    }

    @Test
    fun innerTubeParser_prefersDefaultAacLc_rejectsBadStatusesHlsAndCipherOnly() {
        val now = 1_700_000_000_000L
        val expSec = (now / 1000L) + 7200L
        val okPayload = """
            {
              "playabilityStatus": { "status": "OK" },
              "videoDetails": {
                "videoId": "fHI8X4OXluQ",
                "title": "The Weeknd - Blinding Lights",
                "lengthSeconds": "200"
              },
              "streamingData": {
                "adaptiveFormats": [
                  {
                    "itag": 251,
                    "url": "https://rr1.googlevideo.com/videoplayback?itag=251&expire=$expSec",
                    "mimeType": "audio/webm; codecs=\"opus\"",
                    "averageBitrate": 160000
                  },
                  {
                    "itag": 140,
                    "url": "https://rr1.googlevideo.com/videoplayback?itag=140&expire=$expSec",
                    "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                    "averageBitrate": 129000,
                    "audioTrack": { "audioIsDefault": true }
                  },
                  {
                    "itag": 140,
                    "url": "https://rr1.googlevideo.com/videoplayback?itag=140&dub=1&expire=$expSec",
                    "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                    "averageBitrate": 256000,
                    "audioTrack": { "audioIsDefault": false }
                  }
                ]
              }
            }
        """.trimIndent()

        val parsed = YouTubeAudioResolver.parseInnerTubePlayerResponse("fHI8X4OXluQ", okPayload, now)
        assertNotNull(parsed)
        assertEquals("fHI8X4OXluQ", parsed!!.videoId)
        assertEquals("audio/mp4", parsed.mimeType)
        assertEquals(129, parsed.bitrateKbps)
        assertEquals(200L, parsed.durationSec)
        assertTrue(parsed.streamUrl.contains("itag=140"))
        assertFalse(parsed.streamUrl.contains("dub=1"))

        val loginRequiredPayload = """{"playabilityStatus":{"status":"LOGIN_REQUIRED"},"streamingData":{"adaptiveFormats":[]}}"""
        assertNull(YouTubeAudioResolver.parseInnerTubePlayerResponse("fHI8X4OXluQ", loginRequiredPayload, now))
        assertEquals("LOGIN_REQUIRED", YouTubeAudioResolver.parseInnerTubePlayabilityStatus(loginRequiredPayload))

        val hlsAndCipherPayload = """
            {
              "playabilityStatus": { "status": "OK" },
              "streamingData": {
                "adaptiveFormats": [
                  {
                    "itag": 140,
                    "url": "https://manifest.googlevideo.com/api/manifest/hls_playlist/foo.m3u8",
                    "mimeType": "audio/mp4"
                  },
                  {
                    "itag": 140,
                    "signatureCipher": "s=abc&url=https%3A%2F%2Fexample.com",
                    "mimeType": "audio/mp4"
                  },
                  {
                    "itag": 251,
                    "url": "https://rr2.googlevideo.com/videoplayback?itag=251&expire=$expSec",
                    "mimeType": "audio/webm; codecs=\"opus\"",
                    "bitrate": 144000,
                    "approxDurationMs": "185000"
                  }
                ]
              }
            }
        """.trimIndent()

        val webmFallback = YouTubeAudioResolver.parseInnerTubePlayerResponse("fHI8X4OXluQ", hlsAndCipherPayload, now)
        assertNotNull(webmFallback)
        assertEquals("audio/webm", webmFallback!!.mimeType)
        assertEquals(185L, webmFallback.durationSec)
        assertEquals(144, webmFallback.bitrateKbps)
    }

    @Test
    fun innerTubeFailedIdGuard_backsOffAndExpiresAndTriggersOnInvalidate() = runTest {
        val now = AtomicLong(1_700_000_000_000L)
        val store = PulseStore(tempFolder.newFolder("store_backoff"))
        val resolver = YouTubeAudioResolver(store = store, clockMs = { now.get() })

        assertFalse(resolver.isInnerTubeFailed("fHI8X4OXluQ"))
        resolver.markInnerTubeFailed("fHI8X4OXluQ")
        assertTrue(resolver.isInnerTubeFailed("fHI8X4OXluQ"))

        now.addAndGet(YouTubeAudioResolver.INNERTUBE_FAILURE_TTL_MS + 1L)
        assertFalse(resolver.isInnerTubeFailed("fHI8X4OXluQ"))

        val track = Track(
            id = "dz_1",
            title = "Blinding Lights",
            artist = "The Weeknd",
            youtubeId = "fHI8X4OXluQ"
        )
        resolver.invalidateCachedStream(track)
        assertTrue(resolver.isInnerTubeFailed("fHI8X4OXluQ"))
    }

    @Test
    fun audioDiskCache_filenameSecurityAndLruEvictionAndStartupPruning() = runTest {
        assertTrue(AudioDiskCache.isSafeFilename("0123456789abcdef01234567.m4a"))
        assertFalse(AudioDiskCache.isSafeFilename("../escape.m4a"))
        assertFalse(AudioDiskCache.isSafeFilename("sub/file.m4a"))
        assertFalse(AudioDiskCache.isSafeFilename("sub\\file.m4a"))
        assertFalse(AudioDiskCache.isSafeFilename(""))

        assertTrue(AudioDiskCache.isPlayableDirectStreamUrl("https://rr1.googlevideo.com/videoplayback?itag=140"))
        assertFalse(AudioDiskCache.isPlayableDirectStreamUrl("https://manifest.googlevideo.com/api/manifest/test.m3u8"))
        assertFalse(AudioDiskCache.isPlayableDirectStreamUrl("file:///tmp/audio.m4a"))

        assertEquals("audio/mp4", AudioDiskCache.normalizeAudioContentType("application/octet-stream", "audio/mp4"))
        assertEquals("audio/webm", AudioDiskCache.normalizeAudioContentType("audio/webm; codecs=opus", "audio/mp4"))
        assertNull(AudioDiskCache.normalizeAudioContentType("text/html; charset=utf-8", "audio/mp4"))

        val clock = AtomicLong(1_000L)
        val cacheDir = tempFolder.newFolder("audio_disk_cache")
        val cache = AudioDiskCache(
            cacheDir = cacheDir,
            maxBytes = 100L,
            maxTracks = 10,
            minTrackBytes = 10L,
            clockMs = { clock.get() }
        )

        fun writeDummy(key: String, size: Int): ResolvedAudioStream {
            val stream = ResolvedAudioStream(
                videoId = "fHI8X4OXluQ",
                streamUrl = "https://example.com/$key.m4a",
                mimeType = "audio/mp4",
                bitrateKbps = 128,
                durationSec = 180L,
                title = key,
                expiresAtMs = Long.MAX_VALUE
            )
            val name = AudioDiskCache.safeCacheFilename(key, "audio/mp4")
            File(cacheDir, name).writeBytes(ByteArray(size) { 0x42 })
            cache.recordExistingFile(key, name, stream, size.toLong()).getOrThrow()
            return stream
        }

        writeDummy("k1", 40)
        clock.addAndGet(10L)
        writeDummy("k2", 40)
        clock.addAndGet(10L)

        val touchedK1 = cache.getCachedStream("k1")
        assertNotNull(touchedK1)
        assertTrue(AudioDiskCache.isLocalFileUri(touchedK1!!.streamUrl))
        clock.addAndGet(10L)

        writeDummy("k3", 40)
        assertTrue(cache.has("k1"))
        assertFalse(cache.has("k2"))
        assertTrue(cache.has("k3"))
        assertEquals(2 to 80L, cache.stats())

        val orphan = File(cacheDir, "orphan_leftover.m4a").apply { writeBytes(ByteArray(20)) }
        val strayPart = File(cacheDir, "partial.m4a.part").apply { writeBytes(ByteArray(20)) }

        val reloaded = AudioDiskCache(
            cacheDir = cacheDir,
            maxBytes = 100L,
            maxTracks = 10,
            minTrackBytes = 10L,
            clockMs = { clock.get() }
        )
        assertFalse(orphan.exists())
        assertFalse(strayPart.exists())
        assertTrue(reloaded.has("k1"))
        assertTrue(reloaded.has("k3"))

        val store = PulseStore(tempFolder.newFolder("store_disk_hit"))
        val resolver = YouTubeAudioResolver(store = store, diskCache = reloaded)
        val cachedTrack = Track(id = "yt_fHI8X4OXluQ", title = "Song", artist = "Artist", youtubeId = "fHI8X4OXluQ")
        val ytKey = YouTubeAudioResolver.lookupKeyForTrack(cachedTrack)
        val ytFile = AudioDiskCache.safeCacheFilename(ytKey, "audio/mp4")
        File(cacheDir, ytFile).writeBytes(ByteArray(30) { 0x11 })
        reloaded.recordExistingFile(
            ytKey,
            ytFile,
            ResolvedAudioStream(videoId = "fHI8X4OXluQ", streamUrl = "https://example.com/a.m4a", expiresAtMs = Long.MAX_VALUE),
            30L
        ).getOrThrow()

        assertTrue(resolver.isCached(cachedTrack))
        val resolved = resolver.resolveTrack(cachedTrack).getOrThrow()
        assertTrue(AudioDiskCache.isLocalFileUri(resolved.streamUrl))
        assertTrue(resolver.invalidateCachedStream(cachedTrack))
        assertFalse(reloaded.has(ytKey))
    }

    @Test
    fun audioDiskCache_downloadAndCache_sendsRangeHeaderAndRejectsBadOrTruncatedResponses() {
        val payload = ByteArray(24 * 1024) { (it % 251).toByte() }
        val capturedRange = AtomicReference<String?>(null)

        ServerSocket(0, 10, InetAddress.getByName("127.0.0.1")).use { server ->
            val port = server.localPort
            val serverThread = thread(start = true) {
                repeat(3) {
                    val socket = server.accept()
                    socket.use { s ->
                        val reader = BufferedReader(InputStreamReader(s.getInputStream()))
                        val requestLine = reader.readLine().orEmpty()
                        var rangeHeader: String? = null
                        while (true) {
                            val line = reader.readLine() ?: break
                            if (line.isEmpty()) break
                            if (line.startsWith("Range:", ignoreCase = true)) {
                                rangeHeader = line.substringAfter(':').trim()
                            }
                        }
                        val out = s.getOutputStream()
                        when {
                            requestLine.contains("/ok") -> {
                                capturedRange.set(rangeHeader)
                                val headers = "HTTP/1.1 206 Partial Content\r\n" +
                                    "Content-Type: audio/mp4\r\n" +
                                    "Content-Range: bytes 0-${payload.size - 1}/${payload.size}\r\n" +
                                    "Content-Length: ${payload.size}\r\n" +
                                    "Connection: close\r\n\r\n"
                                out.write(headers.toByteArray(Charsets.US_ASCII))
                                out.write(payload)
                                out.flush()
                            }
                            requestLine.contains("/html") -> {
                                val body = "<html>blocked</html>".toByteArray(Charsets.UTF_8)
                                val headers = "HTTP/1.1 200 OK\r\n" +
                                    "Content-Type: text/html\r\n" +
                                    "Content-Length: ${body.size}\r\n" +
                                    "Connection: close\r\n\r\n"
                                out.write(headers.toByteArray(Charsets.US_ASCII))
                                out.write(body)
                                out.flush()
                            }
                            else -> {
                                val headers = "HTTP/1.1 200 OK\r\n" +
                                    "Content-Type: audio/mp4\r\n" +
                                    "Content-Length: ${payload.size}\r\n" +
                                    "Connection: close\r\n\r\n"
                                out.write(headers.toByteArray(Charsets.US_ASCII))
                                out.write(payload, 0, payload.size / 2)
                                out.flush()
                            }
                        }
                    }
                }
            }

            val cacheDir = tempFolder.newFolder("audio_http_cache")
            val cache = AudioDiskCache(cacheDir = cacheDir, httpClient = OkHttpClient())

            val okRes = cache.downloadAndCache(
                lookupKey = "yt::ok123456789",
                stream = ResolvedAudioStream(
                    videoId = "ok123456789",
                    streamUrl = "http://127.0.0.1:$port/ok",
                    mimeType = "audio/mp4",
                    expiresAtMs = Long.MAX_VALUE
                )
            )
            assertTrue(okRes.isSuccess)
            assertEquals("bytes=0-", capturedRange.get())
            assertEquals(payload.size.toLong(), okRes.getOrThrow().sizeBytes)
            assertTrue(cache.has("yt::ok123456789"))

            val htmlRes = cache.downloadAndCache(
                lookupKey = "yt::html1234567",
                stream = ResolvedAudioStream(
                    videoId = "html1234567",
                    streamUrl = "http://127.0.0.1:$port/html",
                    mimeType = "audio/mp4",
                    expiresAtMs = Long.MAX_VALUE
                )
            )
            assertTrue(htmlRes.isFailure)
            assertFalse(cache.has("yt::html1234567"))

            val truncRes = cache.downloadAndCache(
                lookupKey = "yt::trunc123456",
                stream = ResolvedAudioStream(
                    videoId = "trunc123456",
                    streamUrl = "http://127.0.0.1:$port/trunc",
                    mimeType = "audio/mp4",
                    expiresAtMs = Long.MAX_VALUE
                )
            )
            assertTrue(truncRes.isFailure)
            assertFalse(cache.has("yt::trunc123456"))

            serverThread.join(5_000L)
            val leftoverParts = cacheDir.listFiles()?.filter { it.name.endsWith(".part") }.orEmpty()
            assertTrue(leftoverParts.isEmpty())
        }
    }
}
