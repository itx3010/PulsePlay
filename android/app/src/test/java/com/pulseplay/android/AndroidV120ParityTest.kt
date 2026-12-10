package com.pulseplay.android

import androidx.compose.ui.graphics.Color
import com.pulseplay.android.data.audio.SponsorBlockClient
import com.pulseplay.android.data.catalog.DeezerCatalogClient
import com.pulseplay.android.data.model.AppSettings
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.stats.ListeningEvent
import com.pulseplay.android.data.stats.ListeningStatsData
import com.pulseplay.android.data.stats.ListeningStatsEngine
import com.pulseplay.android.data.stats.StatsRange
import com.pulseplay.android.data.store.PulseStore
import com.pulseplay.android.data.updater.AppUpdater
import com.pulseplay.android.data.updater.SemVer
import com.pulseplay.android.data.updater.UpdateCheckStatus
import com.pulseplay.android.data.updater.UpdateNotifier
import com.pulseplay.android.data.updater.UpdateUiState
import com.pulseplay.android.playback.AudioEqualizerEngine
import com.pulseplay.android.ui.components.audioEffectsSummaryLabel
import com.pulseplay.android.ui.components.formatCompactBandDb
import com.pulseplay.android.ui.components.formatSignedDb
import com.pulseplay.android.ui.components.hasActiveAudioEffects
import com.pulseplay.android.ui.components.nowPlayingBackdropBaseColor
import com.pulseplay.android.ui.components.nowPlayingGlowAlpha
import com.pulseplay.android.ui.components.verticalOffsetToBandDb
import com.pulseplay.android.ui.theme.PulseThemes
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class AndroidV120ParityTest {

    @get:Rule
    val tempFolder = TemporaryFolder()

    @Test
    fun appUpdater_semVerAndComparison_handlePrefixesAndPrereleases() {
        assertTrue(AppUpdater.isNewerVersion("1.2.0", "1.2.1"))
        assertTrue(AppUpdater.isNewerVersion("1.2.0", "v1.3.0"))
        assertTrue(AppUpdater.isNewerVersion("1.2.0-beta.1", "1.2.0"))
        assertFalse(AppUpdater.isNewerVersion("1.2.0", "1.2.0"))
        assertFalse(AppUpdater.isNewerVersion("1.2.0", "1.2.0-rc.1"))
        assertFalse(AppUpdater.isNewerVersion("1.2.0", "1.1.9"))
        assertNull(SemVer.parse("not-a-version"))
        assertEquals("1.2.0", AppUpdater.sanitizeVersionFilename("v1.2.0+build42"))
    }

    @Test
    fun appUpdater_urlAllowlistAndApkHeader_enforceSecurityBoundaries() {
        assertTrue(AppUpdater.isAllowedUpdateUrl("https://github.com/itx3010/PulsePlay/releases/download/v1.3.0/PulsePlay-Android.apk"))
        assertTrue(AppUpdater.isAllowedUpdateUrl("https://objects.githubusercontent.com/github-production-release-asset/123"))
        assertTrue(AppUpdater.isAllowedUpdateUrl("https://release-assets.githubusercontent.com/abc"))
        assertFalse(AppUpdater.isAllowedUpdateUrl("http://github.com/itx3010/PulsePlay/releases/download/v1.3.0/PulsePlay-Android.apk"))
        assertFalse(AppUpdater.isAllowedUpdateUrl("https://evil.example.com/PulsePlay-Android.apk"))
        assertFalse(AppUpdater.isAllowedUpdateUrl("https://github.com.evil.com/PulsePlay-Android.apk"))

        assertTrue(AppUpdater.hasValidApkZipHeader(byteArrayOf(0x50, 0x4B, 0x03, 0x04, 0x14)))
        assertFalse(AppUpdater.hasValidApkZipHeader(byteArrayOf(0x4D, 0x5A, 0x90.toByte(), 0x00)))
    }

    @Test
    fun appUpdater_parseLatestReleaseJson_extractsApkAndChecksums() {
        val digestHex = "a".repeat(64)
        val payload = """
            {
              "tag_name": "v1.3.0",
              "html_url": "https://github.com/itx3010/PulsePlay/releases/tag/v1.3.0",
              "body": "What's new in 1.3.0",
              "draft": false,
              "prerelease": false,
              "assets": [
                {
                  "name": "PulsePlay-Android.apk",
                  "browser_download_url": "https://github.com/itx3010/PulsePlay/releases/download/v1.3.0/PulsePlay-Android.apk",
                  "size": 15728640,
                  "digest": "sha256:$digestHex"
                },
                {
                  "name": "SHA256SUMS.txt",
                  "browser_download_url": "https://github.com/itx3010/PulsePlay/releases/download/v1.3.0/SHA256SUMS.txt",
                  "size": 256
                }
              ]
            }
        """.trimIndent()

        val parsed = AppUpdater.parseLatestReleaseJson(payload).getOrThrow()
        assertEquals("1.3.0", parsed.version)
        assertEquals("PulsePlay-Android.apk", parsed.assetName)
        assertEquals(digestHex, parsed.sha256)
        assertNotNull(parsed.checksumAssetUrl)

        val sumsHash = "b".repeat(64)
        val sha256Sums = """
            9828d6b908b5d51789a974c120704c64325be1cac46526db1ee800569fdedbed  PulsePlay.exe
            $sumsHash  PulsePlay-Android.apk
        """.trimIndent()
        assertEquals(sumsHash, AppUpdater.extractSha256ForAsset(sha256Sums, "PulsePlay-Android.apk"))

        val draftPayload = payload.replace("\"draft\": false", "\"draft\": true")
        assertTrue(AppUpdater.parseLatestReleaseJson(draftPayload).isFailure)

        val untrustedHostPayload = payload.replace("https://github.com/itx3010/PulsePlay/releases/download", "https://evil.example.org/download")
        assertTrue(AppUpdater.parseLatestReleaseJson(untrustedHostPayload).isFailure)
    }

    @Test
    fun endlessRadio_deduplicateRadioTracks_removesDuplicatesAndBalancesArtists() {
        val seed = Track(id = "dz_1", title = "Blinding Lights", artist = "The Weeknd")
        val candidates = listOf(
            Track(id = "dz_1", title = "Blinding Lights", artist = "The Weeknd"),
            Track(id = "yt_99", title = "Blinding Lights (Official Audio)", artist = "The Weeknd"),
            Track(id = "dz_2", title = "Save Your Tears", artist = "The Weeknd"),
            Track(id = "dz_3", title = "Starboy", artist = "The Weeknd"),
            Track(id = "dz_4", title = "Die For You", artist = "The Weeknd"),
            Track(id = "dz_5", title = "Levitating", artist = "Dua Lipa"),
            Track(id = "dz_6", title = "As It Was", artist = "Harry Styles")
        )

        val result = DeezerCatalogClient.deduplicateRadioTracks(
            candidates = candidates,
            excludeTracks = listOf(seed),
            limit = 4
        )
        assertEquals(4, result.size)
        assertFalse(result.any { it.id == "dz_1" || it.id == "yt_99" })
        assertTrue(result.any { it.id == "dz_5" })
        assertTrue(result.any { it.id == "dz_6" })
        assertEquals(2, result.count { it.artist == "The Weeknd" })
    }

    @Test
    fun sponsorBlock_prefixHashNormalizationAndActiveLookup_behaveDeterministically() {
        assertEquals("5f6b", SponsorBlockClient.sha256Prefix4("dQw4w9WgXcQ"))

        val json = """
            [
              {
                "videoID": "dQw4w9WgXcQ",
                "segments": [
                  { "UUID": "u1", "category": "intro", "actionType": "skip", "segment": [0.0, 12.0] },
                  { "UUID": "u2", "category": "music_offtopic", "actionType": "skip", "segment": [12.2, 20.5] },
                  { "UUID": "u3", "category": "sponsor", "actionType": "mute", "segment": [30.0, 45.0] },
                  { "UUID": "u4", "category": "outro", "actionType": "skip", "segment": [180.0, 210.0] },
                  { "UUID": "u5", "category": "sponsor", "actionType": "skip", "segment": [50.0, 50.3] }
                ]
              },
              {
                "videoID": "otherVideo1",
                "segments": [
                  { "UUID": "u9", "category": "sponsor", "actionType": "skip", "segment": [5.0, 15.0] }
                ]
              }
            ]
        """.trimIndent()

        val segs = SponsorBlockClient.parseAndNormalizeSegments(json, "dQw4w9WgXcQ")
        assertEquals(2, segs.size)
        assertEquals(0.0, segs[0].startSec, 0.01)
        assertEquals(20.5, segs[0].endSec, 0.01)
        assertEquals("Outro", segs[1].label)

        val active = SponsorBlockClient.findActiveSegment(segs, 5.0, emptySet())
        assertEquals("u1", active?.uuid)
        assertNull(SponsorBlockClient.findActiveSegment(segs, 5.0, setOf("u1")))
        assertNull(SponsorBlockClient.findActiveSegment(segs, 20.3, emptySet()))
    }

    @Test
    fun listeningStats_sessionDeduplicationStreaksAndSummary_areAccurate() {
        val dayMs = 86_400_000L
        val nowMs = 1_760_000_000_000L
        val trackA = Track(id = "dz_10", title = "Tamally Maak", artist = "Amr Diab", artistId = "100")
        val trackB = Track(id = "dz_20", title = "Ya Leil", artist = "AL SHAMI", artistId = "200")

        var data = ListeningStatsData()
        val ev1 = ListeningStatsEngine.buildListeningEvent(trackA, 30, "sess-1", nowMs)!!
        val ev1Updated = ListeningStatsEngine.buildListeningEvent(trackA, 180, "sess-1", nowMs + 60_000L)!!
        val ev2 = ListeningStatsEngine.buildListeningEvent(trackB, 120, "sess-2", nowMs - dayMs)!!
        val ev3 = ListeningStatsEngine.buildListeningEvent(trackA, 240, "sess-3", nowMs - 2 * dayMs)!!
        val evOld = ListeningStatsEngine.buildListeningEvent(trackB, 600, "sess-old", nowMs - 20 * dayMs)!!

        data = ListeningStatsEngine.upsertEvent(data, ev1)
        data = ListeningStatsEngine.upsertEvent(data, ev1Updated)
        data = ListeningStatsEngine.upsertEvent(data, ev2)
        data = ListeningStatsEngine.upsertEvent(data, ev3)
        data = ListeningStatsEngine.upsertEvent(data, evOld)

        assertEquals(4, data.events.size)

        val week = ListeningStatsEngine.computeSummary(data.events, StatsRange.WEEK, nowMs = nowMs, zoneOffsetMinutes = 0)
        assertEquals(3, week.totalPlays)
        assertEquals(540L, week.totalSeconds)
        assertEquals(3, week.currentStreakDays)
        assertEquals(3, week.longestStreakDays)
        assertEquals("Amr Diab", week.topArtists.first().artist)
        assertEquals(7, week.dailyActivity.size)

        val month = ListeningStatsEngine.computeSummary(data.events, StatsRange.MONTH, nowMs = nowMs, zoneOffsetMinutes = 0)
        assertEquals(4, month.totalPlays)
        assertEquals(1140L, month.totalSeconds)
        assertEquals("AL SHAMI", month.topArtists.first().artist)
        assertEquals(14, month.dailyActivity.size)

        assertEquals("19m", ListeningStatsEngine.formatListeningTime(1140L))
        assertEquals("2h 5m", ListeningStatsEngine.formatListeningTime(7500L))
        assertEquals("12 AM", ListeningStatsEngine.formatPeakHour(0))
        assertEquals("10 PM", ListeningStatsEngine.formatPeakHour(22))
    }

    @Test
    fun pulseStore_persistsNewSettingsAndListeningStatsAtomically() = runTest {
        val dir = tempFolder.newFolder("pulse_store_v120")
        val store = PulseStore(dir)

        assertTrue(store.settings.value.autoplayEnabled)
        assertTrue(store.settings.value.sponsorblockEnabled)
        assertFalse(store.settings.value.loudnessNormEnabled)

        store.setAutoplayEnabled(false)
        store.setSponsorblockEnabled(false)
        store.setLoudnessNormEnabled(true)

        val ev = ListeningEvent(
            sessionId = "s-1",
            trackId = "dz_1",
            title = "Song One",
            artist = "Artist One",
            playedAtMs = 1_760_000_000_000L,
            listenedSec = 95
        )
        store.recordListeningEvent(ev)
        store.recordListeningEvent(ev.copy(listenedSec = 140))

        val reloaded = PulseStore(dir)
        assertFalse(reloaded.settings.value.autoplayEnabled)
        assertFalse(reloaded.settings.value.sponsorblockEnabled)
        assertTrue(reloaded.settings.value.loudnessNormEnabled)
        assertEquals(1, reloaded.listeningStats.value.events.size)
        assertEquals(140, reloaded.listeningStats.value.events.first().listenedSec)

        reloaded.clearListeningStats()
        assertTrue(PulseStore(dir).listeningStats.value.events.isEmpty())
    }

    @Test
    fun nowPlayingBackdrop_alwaysUsesOpaqueBaseAcrossAllThemesAndClampedGlow() {
        PulseThemes.allThemes.forEach { spec ->
            val base = nowPlayingBackdropBaseColor(spec)
            assertEquals(1f, base.alpha, 0.0001f)
            assertEquals(spec.bgOuter.red, base.red, 0.0001f)
            assertEquals(spec.bgOuter.green, base.green, 0.0001f)
            assertEquals(spec.bgOuter.blue, base.blue, 0.0001f)
        }

        val translucentSpec = PulseThemes.CosmicDrift.copy(bgOuter = Color(0x55112233))
        assertEquals(1f, nowPlayingBackdropBaseColor(translucentSpec).alpha, 0.0001f)

        assertEquals(0.30f, nowPlayingGlowAlpha(-1f), 0.0001f)
        assertEquals(0.30f, nowPlayingGlowAlpha(0f), 0.0001f)
        assertEquals(0.44f, nowPlayingGlowAlpha(1f), 0.0001f)
        assertEquals(0.44f, nowPlayingGlowAlpha(5f), 0.0001f)
    }

    @Test
    fun audioEqualizerEngine_sanitizationHardwareMappingAndLoudnessMath_areAccurate() {
        assertEquals("bass-boost", AudioEqualizerEngine.sanitizeEqPreset("  BASS-BOOST "))
        assertEquals("custom", AudioEqualizerEngine.sanitizeEqPreset("custom"))
        assertEquals("flat", AudioEqualizerEngine.sanitizeEqPreset("unknown-preset"))

        val dirtyBands = listOf(20f, -20f, Float.NaN, Float.POSITIVE_INFINITY, 3.46f)
        val cleanBands = AudioEqualizerEngine.sanitizeEqBands(dirtyBands)
        assertEquals(10, cleanBands.size)
        assertEquals(12f, cleanBands[0], 0.01f)
        assertEquals(-12f, cleanBands[1], 0.01f)
        assertEquals(0f, cleanBands[2], 0.01f)
        assertEquals(0f, cleanBands[3], 0.01f)
        assertEquals(3.5f, cleanBands[4], 0.01f)
        assertEquals(0f, cleanBands[9], 0.01f)

        assertEquals(0.toShort(), AudioEqualizerEngine.bassBoostPercentToStrength(-10))
        assertEquals(550.toShort(), AudioEqualizerEngine.bassBoostPercentToStrength(55))
        assertEquals(1000.toShort(), AudioEqualizerEngine.bassBoostPercentToStrength(140))

        assertEquals(0, AudioEqualizerEngine.computeEffectiveLoudnessGainMb(0f, false))
        assertEquals(450, AudioEqualizerEngine.computeEffectiveLoudnessGainMb(0f, true))
        assertEquals(650, AudioEqualizerEngine.computeEffectiveLoudnessGainMb(6.4f, false))
        assertEquals(1500, AudioEqualizerEngine.computeEffectiveLoudnessGainMb(12f, true))

        val bassPreset = AudioEqualizerEngine.presetBands("bass-boost")!!
        val fiveBandHw = AudioEqualizerEngine.mapTenBandToHardwareMillibels(
            tenBandDb = bassPreset,
            hardwareCenterFreqHz = listOf(60, 230, 910, 3600, 14000),
            minLevelMb = -1000,
            maxLevelMb = 1000
        )
        assertEquals(5, fiveBandHw.size)
        assertTrue(fiveBandHw[0] in 480..530)
        assertTrue(fiveBandHw[1] in 200..250)
        assertEquals(0.toShort(), fiveBandHw[2])
        assertTrue(fiveBandHw[3] in 170..210)
        assertTrue(fiveBandHw[4] in 200..230)

        val extremeClamped = AudioEqualizerEngine.mapTenBandToHardwareMillibels(
            tenBandDb = List(10) { 12f },
            hardwareCenterFreqHz = listOf(60, 1000),
            minLevelMb = -600,
            maxLevelMb = 600
        )
        assertEquals(listOf(600.toShort(), 600.toShort()), extremeClamped)
    }

    @Test
    fun audioEqualizerUiHelpers_andStorePersistence_workEndToEnd() = runTest {
        assertFalse(hasActiveAudioEffects(AppSettings()))
        assertEquals("Off · Flat", audioEffectsSummaryLabel(AppSettings()))
        assertEquals("+4.5 dB", formatSignedDb(4.5f))
        assertEquals("0.0 dB", formatSignedDb(-0.01f))
        assertEquals("+6", formatCompactBandDb(6f))
        assertEquals("-2.5", formatCompactBandDb(-2.5f))
        assertEquals("0", formatCompactBandDb(0f))
        assertEquals(12f, verticalOffsetToBandDb(0f, 200f), 0.01f)
        assertEquals(0f, verticalOffsetToBandDb(100f, 200f), 0.01f)
        assertEquals(-12f, verticalOffsetToBandDb(200f, 200f), 0.01f)

        val dir = tempFolder.newFolder("pulse_store_eq")
        val store = PulseStore(dir)
        store.setEqPreset("electronic")
        assertTrue(store.settings.value.eqEnabled)
        assertEquals("electronic", store.settings.value.eqPreset)

        store.setEqBand(0, 8.5f)
        assertEquals("custom", store.settings.value.eqPreset)
        assertEquals(8.5f, store.settings.value.eqBands[0], 0.01f)

        store.setBassBoostPercent(65)
        store.setAudioBoostDb(5.5f)
        assertTrue(hasActiveAudioEffects(store.settings.value))
        assertEquals("Custom · Boost +5.5 dB · Bass 65%", audioEffectsSummaryLabel(store.settings.value))

        val reloaded = PulseStore(dir)
        assertTrue(reloaded.settings.value.eqEnabled)
        assertEquals("custom", reloaded.settings.value.eqPreset)
        assertEquals(8.5f, reloaded.settings.value.eqBands[0], 0.01f)
        assertEquals(65, reloaded.settings.value.bassBoostPercent)
        assertEquals(5.5f, reloaded.settings.value.audioBoostDb, 0.01f)

        reloaded.resetAudioEffects()
        val afterReset = PulseStore(dir).settings.value
        assertFalse(afterReset.eqEnabled)
        assertEquals("flat", afterReset.eqPreset)
        assertEquals(AudioEqualizerEngine.FLAT_BANDS, afterReset.eqBands)
        assertEquals(0, afterReset.bassBoostPercent)
        assertEquals(0f, afterReset.audioBoostDb, 0.01f)
    }

    @Test
    fun updateNotifications_uiStateHighlightsAndDeduplication_workAccurately() {
        val idle = UpdateUiState(currentVersion = "1.2.2", status = UpdateCheckStatus.UP_TO_DATE)
        assertFalse(idle.hasActiveUpdate)
        assertFalse(idle.shouldShowDialog)

        val available = UpdateUiState(
            currentVersion = "1.2.2",
            status = UpdateCheckStatus.AVAILABLE,
            latestVersion = "1.2.3",
            releaseNotes = """
                ## PulsePlay v1.2.3
                - **Faster streaming** with JS-free YouTube fallback
                - Added `What's New` update modal & OS notifications
                9828d6b908b5d51789a974c120704c64325be1cac46526db1ee800569fdedbed  PulsePlay.exe
            """.trimIndent()
        )
        assertTrue(available.hasActiveUpdate)
        assertTrue(available.shouldShowDialog)

        val dismissed = available.copy(dismissedDialogVersion = "1.2.3")
        assertTrue(dismissed.hasActiveUpdate)
        assertFalse(dismissed.shouldShowDialog)

        val reopened = dismissed.copy(forceShowDialog = true)
        assertTrue(reopened.shouldShowDialog)

        val nextVersion = dismissed.copy(latestVersion = "1.2.4")
        assertTrue(nextVersion.shouldShowDialog)

        val highlights = AppUpdater.parseReleaseNotesHighlights(available.releaseNotes)
        assertEquals(2, highlights.size)
        assertEquals("Faster streaming with JS-free YouTube fallback", highlights[0])
        assertEquals("Added What's New update modal & OS notifications", highlights[1])

        val emptyHighlights = AppUpdater.parseReleaseNotesHighlights("")
        assertEquals(1, emptyHighlights.size)

        assertTrue(UpdateNotifier.shouldNotifyVersion(null, "1.2.3"))
        assertFalse(UpdateNotifier.shouldNotifyVersion("1.2.3", "1.2.3"))
        assertTrue(UpdateNotifier.shouldNotifyVersion("1.2.2", "1.2.3"))
        assertFalse(UpdateNotifier.shouldNotifyVersion("1.2.2", "   "))
        assertEquals(
            "Faster streaming with JS-free YouTube fallback",
            UpdateNotifier.formatNotificationBody(available.releaseNotes)
        )
    }
}
