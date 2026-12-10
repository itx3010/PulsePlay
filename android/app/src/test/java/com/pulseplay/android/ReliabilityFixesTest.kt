package com.pulseplay.android

import com.pulseplay.android.data.audio.YouTubeAudioResolver
import com.pulseplay.android.data.model.AudioCacheSnapshot
import com.pulseplay.android.data.model.HomeFeed
import com.pulseplay.android.data.model.Playlist
import com.pulseplay.android.data.model.ResolvedAudioStream
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.store.PulseStore
import com.pulseplay.android.playback.PlaybackController
import com.pulseplay.android.ui.DetailRoute
import com.pulseplay.android.ui.PulseViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class ReliabilityFixesTest {

    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun pulseStore_concurrentMutations_preserveAllUpdates() = runTest {
        val dir = tempFolder.newFolder("pulse_store_concurrent")
        val store = PulseStore(dir)
        val tracks = (1..20).map { i ->
            Track(id = "t_$i", title = "Track $i", artist = "Artist $i")
        }
        val playlists = (1..10).map { i ->
            Playlist(id = "pl_$i", name = "Playlist $i", tracks = listOf(tracks[i]))
        }

        withContext(Dispatchers.Default) {
            val likeJobs = tracks.map { track ->
                async { store.toggleLikeTrack(track) }
            }
            val playlistJobs = playlists.map { playlist ->
                async { store.upsertPlaylists(listOf(playlist)) }
            }
            likeJobs.awaitAll()
            playlistJobs.awaitAll()
        }

        assertEquals(20, store.library.value.likedTracks.size)
        assertEquals(10, store.library.value.playlists.size)

        val reloaded = PulseStore(dir)
        assertEquals(20, reloaded.library.value.likedTracks.size)
        assertEquals(10, reloaded.library.value.playlists.size)
    }

    @Test
    fun youTubeAudioResolver_invalidateCachedStream_clearsMemoryAndDisk() = runTest {
        val dir = tempFolder.newFolder("yt_cache_invalidate")
        val store = PulseStore(dir)
        val track = Track(
            id = "dz_100",
            title = "Blinding Lights",
            artist = "The Weeknd",
            youtubeId = "fHI8X4OXluQ"
        )
        val key = YouTubeAudioResolver.lookupKeyForTrack(track)
        val futureExpiry = System.currentTimeMillis() + 600_000L
        val cachedStream = ResolvedAudioStream(
            videoId = "fHI8X4OXluQ",
            streamUrl = "https://example.com/audio.m4a",
            expiresAtMs = futureExpiry
        )
        store.writeAudioCache(
            AudioCacheSnapshot(
                ytMap = mapOf(key to "fHI8X4OXluQ"),
                streamCache = mapOf(key to cachedStream)
            )
        )

        val resolver = YouTubeAudioResolver(store)
        assertEquals(1 to 1, resolver.cacheStats())

        val removed = resolver.invalidateCachedStream(track)
        assertTrue(removed)
        assertEquals(1 to 0, resolver.cacheStats())
        assertTrue(store.readAudioCache().streamCache.isEmpty())

        val removedAgain = resolver.invalidateCachedStream(track)
        assertFalse(removedAgain)
    }

    @Test
    fun homeFeedEmptyCheck_detectsEmptyAndPopulatedFeeds() {
        assertTrue(PulseViewModel.isHomeFeedEmpty(HomeFeed()))
        val populated = HomeFeed(
            globalTracks = listOf(Track(id = "t1", title = "Song", artist = "Artist"))
        )
        assertFalse(PulseViewModel.isHomeFeedEmpty(populated))
    }

    @Test
    fun detailResultGuard_rejectsStaleTokensAndMismatchedRoutes() {
        val artistA = DetailRoute.Artist("1", "Artist A")
        val artistB = DetailRoute.Artist("2", "Artist B")

        assertTrue(
            PulseViewModel.shouldApplyDetailResult(
                requestToken = 2L,
                latestToken = 2L,
                activeRoute = artistB,
                expectedRoute = artistB
            )
        )
        assertFalse(
            PulseViewModel.shouldApplyDetailResult(
                requestToken = 1L,
                latestToken = 2L,
                activeRoute = artistB,
                expectedRoute = artistB
            )
        )
        assertFalse(
            PulseViewModel.shouldApplyDetailResult(
                requestToken = 2L,
                latestToken = 2L,
                activeRoute = artistB,
                expectedRoute = artistA
            )
        )
        assertFalse(
            PulseViewModel.shouldApplyDetailResult(
                requestToken = 2L,
                latestToken = 2L,
                activeRoute = null,
                expectedRoute = artistA
            )
        )
    }

    @Test
    fun selectPreviewFallbackUrl_guardsAgainstRetryLoop() {
        val trackWithPreview = Track(
            id = "t1",
            title = "Song",
            artist = "Artist",
            previewUrl = "https://cdns-preview.dzcdn.net/sample.mp3"
        )
        val trackWithoutPreview = Track(
            id = "t2",
            title = "Song 2",
            artist = "Artist",
            previewUrl = ""
        )

        assertEquals(
            "https://cdns-preview.dzcdn.net/sample.mp3",
            PlaybackController.selectPreviewFallbackUrl(trackWithPreview, currentSourceIsPreview = false)
        )
        assertNull(
            PlaybackController.selectPreviewFallbackUrl(trackWithPreview, currentSourceIsPreview = true)
        )
        assertNull(
            PlaybackController.selectPreviewFallbackUrl(trackWithoutPreview, currentSourceIsPreview = false)
        )
        assertNull(
            PlaybackController.selectPreviewFallbackUrl(null, currentSourceIsPreview = false)
        )
    }
}
