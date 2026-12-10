package com.pulseplay.android

import com.pulseplay.android.data.audio.YouTubeAudioResolver
import com.pulseplay.android.data.catalog.DeezerCatalogClient
import com.pulseplay.android.data.model.HistoryData
import com.pulseplay.android.data.model.LibraryData
import com.pulseplay.android.data.model.RecentTrack
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.ui.components.generateHeartbeatWaveform
import com.pulseplay.android.ui.theme.PulseThemes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PulseEngineAndCatalogTest {

    @Test
    fun normalizeAndLookupKey_stripsParenthesesAndDiacritics() {
        assertEquals(
            "the weeknd::blinding lights",
            YouTubeAudioResolver.makeLookupKey("The Weeknd, Daft Punk", "Blinding Lights (Official Video) [HD]")
        )
        assertEquals("café".let { YouTubeAudioResolver.normalizeKey(it) }, "cafe")
    }

    @Test
    fun extractVideoId_supportsStandardShortsAndRawIds() {
        assertEquals("dQw4w9WgXcQ", YouTubeAudioResolver.extractVideoId("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RD"))
        assertEquals("dQw4w9WgXcQ", YouTubeAudioResolver.extractVideoId("https://youtu.be/dQw4w9WgXcQ"))
        assertEquals("dQw4w9WgXcQ", YouTubeAudioResolver.extractVideoId("https://www.youtube.com/shorts/dQw4w9WgXcQ"))
        assertEquals("dQw4w9WgXcQ", YouTubeAudioResolver.extractVideoId("dQw4w9WgXcQ"))
    }

    @Test
    fun parseStreamExpiryMs_respectsSafetyMargin() {
        val now = 1_700_000_000_000L
        val expireSec = 1_700_010_000L
        val url = "https://rr1---sn.googlevideo.com/videoplayback?expire=$expireSec&mime=audio%2Fmp4"
        val parsed = YouTubeAudioResolver.parseStreamExpiryMs(url, now)
        assertEquals(expireSec * 1000L - 5L * 60L * 1000L, parsed)
    }

    @Test
    fun scoreCandidate_prefersTopicAudioOverSlowedCoverOrShort() {
        val goodScore = YouTubeAudioResolver.scoreCandidate(
            candidateTitle = "Blinding Lights (Official Audio)",
            candidateUploader = "The Weeknd - Topic",
            candidateDurationSec = 200L,
            targetArtist = "The Weeknd",
            targetTitle = "Blinding Lights",
            targetDurationMs = 200_000L
        )
        val badScore = YouTubeAudioResolver.scoreCandidate(
            candidateTitle = "Blinding Lights slowed + reverb cover #shorts",
            candidateUploader = "RandomChannel",
            candidateDurationSec = 32L,
            targetArtist = "The Weeknd",
            targetTitle = "Blinding Lights",
            targetDurationMs = 200_000L
        )
        assertTrue("Expected official audio ($goodScore) > slowed short ($badScore)", goodScore > badScore)
    }

    @Test
    fun extractUserTopArtists_weightsFavoritesHistoryAndLikes() {
        val top = DeezerCatalogClient.extractUserTopArtists(
            favoriteArtists = listOf("AL SHAMI"),
            history = HistoryData(listOf(RecentTrack("1", "Song", "Amr Diab"))),
            library = LibraryData(likedTracks = listOf(Track("2", "T2", "Amr Diab"), Track("3", "T3", "Siilawy")))
        )
        assertEquals("AL SHAMI", top[0])
        assertEquals("Amr Diab", top[1])
        assertEquals("Siilawy", top[2])
    }

    @Test
    fun themesRegistry_containsElevenLiveAndSixStaticUniqueThemes() {
        assertEquals(11, PulseThemes.liveThemes.size)
        assertEquals(6, PulseThemes.staticThemes.size)
        assertEquals(17, PulseThemes.allThemes.map { it.id }.distinct().size)
        assertTrue(PulseThemes.liveThemes.all { it.isLive })
        assertTrue(PulseThemes.staticThemes.none { it.isLive })
        listOf("velvet-synthwave", "emerald-matrix", "crimson-eclipse", "glacial-prism", "golden-mirage").forEach { id ->
            assertEquals(id, PulseThemes.byId(id).id)
            assertTrue(PulseThemes.byId(id).isLive)
        }
    }

    @Test
    fun heartbeatWaveform_isDeterministicAndBounded() {
        val w1 = generateHeartbeatWaveform("dz_123456", 72)
        val w2 = generateHeartbeatWaveform("dz_123456", 72)
        assertEquals(72, w1.size)
        assertEquals(w1, w2)
        assertTrue(w1.all { it in 0.15f..0.98f })
    }
}
