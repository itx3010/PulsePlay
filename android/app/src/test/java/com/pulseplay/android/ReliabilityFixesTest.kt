package com.pulseplay.android

import com.pulseplay.android.data.audio.YouTubeAudioResolver
import com.pulseplay.android.data.model.AudioCacheSnapshot
import com.pulseplay.android.data.model.HomeFeed
import com.pulseplay.android.data.model.Playlist
import com.pulseplay.android.data.model.RepeatMode
import com.pulseplay.android.data.model.ResolvedAudioStream
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.store.PulseStore
import com.pulseplay.android.playback.PlaybackController
import com.pulseplay.android.playback.PlaybackUiState
import com.pulseplay.android.ui.DetailRoute
import com.pulseplay.android.ui.PulseViewModel
import com.pulseplay.android.ui.components.nowPlayingQualitySubtitle
import java.io.IOException
import java.net.SocketTimeoutException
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

    @Test
    fun shouldRetryFreshStreamResolution_retriesExactlyOnceForFullStream() {
        val track = Track(
            id = "t1",
            title = "Blinding Lights",
            artist = "The Weeknd",
            previewUrl = "https://cdns-preview.dzcdn.net/sample.mp3"
        )

        assertTrue(
            PlaybackController.shouldRetryFreshStreamResolution(
                track = track,
                currentSourceIsPreview = false,
                hasRetriedStream = false
            )
        )
        assertFalse(
            PlaybackController.shouldRetryFreshStreamResolution(
                track = track,
                currentSourceIsPreview = false,
                hasRetriedStream = true
            )
        )
        assertFalse(
            PlaybackController.shouldRetryFreshStreamResolution(
                track = track,
                currentSourceIsPreview = true,
                hasRetriedStream = false
            )
        )
        assertFalse(
            PlaybackController.shouldRetryFreshStreamResolution(
                track = null,
                currentSourceIsPreview = false,
                hasRetriedStream = false
            )
        )
    }

    @Test
    fun classifyPreviewFallbackReason_mapsKnownErrorsToPlainMessages() {
        val botCheckError = RuntimeException(
            "LOGIN_REQUIRED: Sign in to confirm that you're not a bot"
        )
        assertEquals(
            PlaybackController.REASON_YOUTUBE_SIGN_IN,
            PlaybackController.classifyPreviewFallbackReason(botCheckError)
        )

        val nestedBotError = IllegalStateException("Extraction failed", botCheckError)
        assertEquals(
            PlaybackController.REASON_YOUTUBE_SIGN_IN,
            PlaybackController.classifyPreviewFallbackReason(nestedBotError)
        )

        assertEquals(
            PlaybackController.REASON_YOUTUBE_RATE_LIMIT,
            PlaybackController.classifyPreviewFallbackReason(RuntimeException("HTTP 429 Too Many Requests"))
        )

        assertEquals(
            PlaybackController.REASON_NO_FULL_MATCH,
            PlaybackController.classifyPreviewFallbackReason(
                IllegalStateException("No matching YouTube audio stream found for \"Song\".")
            )
        )

        assertEquals(
            PlaybackController.REASON_STREAM_UNREACHABLE,
            PlaybackController.classifyPreviewFallbackReason(IOException("Response code: 403"))
        )
        assertEquals(
            PlaybackController.REASON_STREAM_UNREACHABLE,
            PlaybackController.classifyPreviewFallbackReason(SocketTimeoutException("Read timed out"))
        )

        assertEquals(
            PlaybackController.REASON_STREAM_UNAVAILABLE,
            PlaybackController.classifyPreviewFallbackReason(IllegalArgumentException("Unexpected error"))
        )
        assertEquals(
            PlaybackController.REASON_STREAM_UNAVAILABLE,
            PlaybackController.classifyPreviewFallbackReason(null)
        )
    }

    @Test
    fun nowPlayingQualitySubtitle_reflectsPreviewFallbackClearly() {
        assertEquals(
            "128 kbps · Ad-Free",
            nowPlayingQualitySubtitle(PlaybackUiState(bitrateKbps = 128, isPreviewFallback = false))
        )
        assertEquals(
            "30s Preview · 128 kbps",
            nowPlayingQualitySubtitle(PlaybackUiState(bitrateKbps = 128, isPreviewFallback = true))
        )
        assertEquals(
            "30s Preview · 128 kbps",
            nowPlayingQualitySubtitle(PlaybackUiState(bitrateKbps = 0, isPreviewFallback = true))
        )
        assertNull(
            nowPlayingQualitySubtitle(PlaybackUiState(bitrateKbps = 0, isPreviewFallback = false))
        )
    }

    @Test
    fun shouldAutoRetryPreviewFallback_allowsExactlyOneRetryWhenPreviewActive() {
        val track = Track(
            id = "t1",
            title = "Blinding Lights",
            artist = "The Weeknd",
            previewUrl = "https://cdns-preview.dzcdn.net/sample.mp3"
        )

        assertTrue(
            PlaybackController.shouldAutoRetryPreviewFallback(
                track = track,
                isPreviewFallback = true,
                hasRetriedStream = false
            )
        )
        assertFalse(
            PlaybackController.shouldAutoRetryPreviewFallback(
                track = track,
                isPreviewFallback = true,
                hasRetriedStream = true
            )
        )
        assertFalse(
            PlaybackController.shouldAutoRetryPreviewFallback(
                track = track,
                isPreviewFallback = false,
                hasRetriedStream = false
            )
        )
        assertFalse(
            PlaybackController.shouldAutoRetryPreviewFallback(
                track = null,
                isPreviewFallback = true,
                hasRetriedStream = false
            )
        )
    }

    @Test
    fun computeUpgradeResumePositionMs_preservesPositionAndClampsNearTrackEnd() {
        assertEquals(0L, PlaybackController.computeUpgradeResumePositionMs(0L, 200_000L))
        assertEquals(0L, PlaybackController.computeUpgradeResumePositionMs(-500L, 200_000L))
        assertEquals(12_400L, PlaybackController.computeUpgradeResumePositionMs(12_400L, 200_000L))
        assertEquals(18_500L, PlaybackController.computeUpgradeResumePositionMs(25_000L, 20_000L))
        assertEquals(9_000L, PlaybackController.computeUpgradeResumePositionMs(9_000L, 0L))
    }

    @Test
    fun computeUpcomingIndices_handlesSequentialRepeatAllRepeatOneAndShuffle() {
        assertEquals(
            listOf(1, 2, 3),
            PlaybackController.computeUpcomingIndices(
                queueSize = 6,
                currentIndex = 0,
                repeatMode = RepeatMode.OFF,
                shuffleEnabled = false
            )
        )
        assertEquals(
            listOf(5),
            PlaybackController.computeUpcomingIndices(
                queueSize = 6,
                currentIndex = 4,
                repeatMode = RepeatMode.OFF,
                shuffleEnabled = false
            )
        )
        assertEquals(
            emptyList<Int>(),
            PlaybackController.computeUpcomingIndices(
                queueSize = 6,
                currentIndex = 5,
                repeatMode = RepeatMode.OFF,
                shuffleEnabled = false
            )
        )
        assertEquals(
            listOf(5, 0, 1),
            PlaybackController.computeUpcomingIndices(
                queueSize = 6,
                currentIndex = 4,
                repeatMode = RepeatMode.ALL,
                shuffleEnabled = false
            )
        )
        assertEquals(
            emptyList<Int>(),
            PlaybackController.computeUpcomingIndices(
                queueSize = 6,
                currentIndex = 1,
                repeatMode = RepeatMode.ONE,
                shuffleEnabled = false
            )
        )
        assertEquals(
            emptyList<Int>(),
            PlaybackController.computeUpcomingIndices(
                queueSize = 6,
                currentIndex = 1,
                repeatMode = RepeatMode.OFF,
                shuffleEnabled = true
            )
        )
        assertEquals(
            emptyList<Int>(),
            PlaybackController.computeUpcomingIndices(
                queueSize = 1,
                currentIndex = 0,
                repeatMode = RepeatMode.ALL,
                shuffleEnabled = false
            )
        )
    }

    @Test
    fun shouldPromotePrebufferedNext_validatesIndexTrackAndPlayerWindow() {
        val nextTrack = Track(id = "t2", title = "Next", artist = "Artist")
        val otherTrack = Track(id = "t3", title = "Other", artist = "Artist")
        val prebuffered = PlaybackController.PrebufferedNextTrack(
            queueIndex = 2,
            track = nextTrack,
            streamUrl = "https://example.com/t2.m4a",
            videoId = "abc12345678",
            bitrateKbps = 128,
            durationMs = 180_000L
        )

        assertTrue(
            PlaybackController.shouldPromotePrebufferedNext(
                prebuffered = prebuffered,
                targetIndex = 2,
                targetTrack = nextTrack,
                mediaItemCount = 2,
                currentMediaItemIndex = 0
            )
        )
        assertFalse(
            PlaybackController.shouldPromotePrebufferedNext(
                prebuffered = prebuffered,
                targetIndex = 3,
                targetTrack = nextTrack,
                mediaItemCount = 2,
                currentMediaItemIndex = 0
            )
        )
        assertFalse(
            PlaybackController.shouldPromotePrebufferedNext(
                prebuffered = prebuffered,
                targetIndex = 2,
                targetTrack = otherTrack,
                mediaItemCount = 2,
                currentMediaItemIndex = 0
            )
        )
        assertFalse(
            PlaybackController.shouldPromotePrebufferedNext(
                prebuffered = prebuffered,
                targetIndex = 2,
                targetTrack = nextTrack,
                mediaItemCount = 1,
                currentMediaItemIndex = 0
            )
        )
        assertFalse(
            PlaybackController.shouldPromotePrebufferedNext(
                prebuffered = prebuffered,
                targetIndex = 2,
                targetTrack = nextTrack,
                mediaItemCount = 2,
                currentMediaItemIndex = 1
            )
        )
    }

    @Test
    fun selectPrefetchCandidates_deduplicatesSkipsCachedAndEnforcesCap() {
        val tracks = listOf(
            Track(id = "t1", title = "One", artist = "Artist", youtubeId = "vid00000001"),
            Track(id = "t2", title = "Two", artist = "Artist", youtubeId = "vid00000002"),
            Track(id = "t2_dup", title = "Two", artist = "Artist", youtubeId = "vid00000002"),
            Track(id = "t3", title = "Three", artist = "Artist", youtubeId = "vid00000003"),
            Track(id = "t4", title = "Four", artist = "Artist", youtubeId = "vid00000004"),
            Track(id = "t5", title = "Five", artist = "Artist", youtubeId = "vid00000005"),
            Track(id = "t6", title = "Six", artist = "Artist", youtubeId = "vid00000006"),
            Track(id = "t7", title = "Seven", artist = "Artist", youtubeId = "vid00000007")
        )

        val picked = YouTubeAudioResolver.selectPrefetchCandidates(
            tracks = tracks,
            maxCount = PulseViewModel.MAX_SEARCH_PREFETCH_COUNT
        ) { it.id == "t1" }

        assertEquals(listOf("t2", "t3", "t4", "t5", "t6"), picked.map { it.id })
    }

    @Test
    fun prefetchTracksSerially_resolvesInOrderAndStopsWhenInterrupted() = runTest {
        val dir = tempFolder.newFolder("yt_serial_prefetch")
        val store = PulseStore(dir)
        val resolver = YouTubeAudioResolver(store)
        val tracks = (1..5).map { idx ->
            Track(
                id = "s_$idx",
                title = "Song $idx",
                artist = "Artist $idx",
                youtubeId = "vid0000000$idx"
            )
        }
        val visited = mutableListOf<String>()
        var keepGoing = true

        val resolvedCount = resolver.prefetchTracksSerially(
            tracks = tracks,
            maxCount = 5,
            settleDelayMs = 0L,
            interTrackDelayMs = 0L,
            shouldContinue = { keepGoing },
            resolveOverride = { track ->
                visited.add(track.id)
                if (visited.size >= 2) {
                    keepGoing = false
                }
                Result.success(
                    ResolvedAudioStream(
                        videoId = track.youtubeId,
                        streamUrl = "https://example.com/${track.id}.m4a",
                        expiresAtMs = System.currentTimeMillis() + 600_000L
                    )
                )
            }
        )

        assertEquals(2, resolvedCount)
        assertEquals(listOf("s_1", "s_2"), visited)
    }
}
