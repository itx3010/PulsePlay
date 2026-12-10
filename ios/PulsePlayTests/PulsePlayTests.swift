import XCTest
@testable import PulsePlay

final class PulsePlayTests: XCTestCase {

    // MARK: - SpotifyImporter Tests

    func testParseSpotifyUrlsAndUris() {
        let pl = SpotifyImporter.parseSpotifyUrl("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc123")
        XCTAssertEqual(pl, ParsedSpotifyRef(kind: "playlist", id: "37i9dQZF1DXcBWIGoYBM5M"))

        let intlAlbum = SpotifyImporter.parseSpotifyUrl("https://open.spotify.com/intl-ar/album/4yP0hdKOZPNshxUOjY0cZj")
        XCTAssertEqual(intlAlbum, ParsedSpotifyRef(kind: "album", id: "4yP0hdKOZPNshxUOjY0cZj"))

        let uri = SpotifyImporter.parseSpotifyUrl("spotify:track:0VjIjW4GlUZAMYd2vXMi3b")
        XCTAssertEqual(uri, ParsedSpotifyRef(kind: "track", id: "0VjIjW4GlUZAMYd2vXMi3b"))

        XCTAssertNil(SpotifyImporter.parseSpotifyUrl("https://example.com/not-spotify"))
    }

    func testExtractBulkTrackIdsDeduplicatesAndRespectsLimit() {
        let raw = """
        https://open.spotify.com/track/0VjIjW4GlUZAMYd2vXMi3b?si=1
        spotify:track:7MXVkk9YMctZqd1Srtv4MB
        https://open.spotify.com/intl-en/track/0VjIjW4GlUZAMYd2vXMi3b
        https://open.spotify.com/embed/track/2takcwOaAZWiXQijPHIx7B
        """
        let ids = SpotifyImporter.extractBulkTrackIds(raw)
        XCTAssertEqual(ids, ["0VjIjW4GlUZAMYd2vXMi3b", "7MXVkk9YMctZqd1Srtv4MB", "2takcwOaAZWiXQijPHIx7B"])
    }

    func testParseExportifyCsvWithQuotedCommasAndBom() throws {
        let csv = "\u{FEFF}Track Name,Artist Name(s),Album Name,Duration (ms),Track URI\r\n" +
            "\"Blinding Lights, Live\",\"The Weeknd; Metro Boomin\",\"After Hours\",200040,spotify:track:0VjIjW4GlUZAMYd2vXMi3b\r\n" +
            "\"Ya Leil\",\"AL SHAMI\",\"Single\",215000,spotify:track:1234567890abcd\r\n"

        let importer = SpotifyImporter()
        let playlist = try importer.importExportifyCsv(fileName: "My Mix.csv", rawContent: csv)
        XCTAssertEqual(playlist.name, "My Mix")
        XCTAssertEqual(playlist.origin, "spotify-csv")
        XCTAssertEqual(playlist.tracks.count, 2)
        XCTAssertEqual(playlist.tracks[0].title, "Blinding Lights, Live")
        XCTAssertEqual(playlist.tracks[0].artist, "The Weeknd,  Metro Boomin")
        XCTAssertEqual(playlist.tracks[0].durationMs, 200040)
        XCTAssertEqual(playlist.tracks[1].title, "Ya Leil")
    }

    func testParseSpotifyGdprJsonPlaylistsAndLibrary() throws {
        let json = """
        {
          "playlists": [
            {
              "name": "Late Night Drive",
              "items": [
                {
                  "track": {
                    "trackName": "Starboy",
                    "artistName": "The Weeknd",
                    "albumName": "Starboy",
                    "trackUri": "spotify:track:7MXVkk9YMctZqd1Srtv4MB"
                  }
                }
              ]
            }
          ],
          "tracks": [
            {
              "track": "Tamally Maak",
              "artist": "Amr Diab",
              "album": "Tamally Maak"
            }
          ]
        }
        """
        let importer = SpotifyImporter()
        let playlists = try importer.importSpotifyGdprJson(fileName: "Playlist1.json", rawJson: json)
        XCTAssertEqual(playlists.count, 2)
        XCTAssertEqual(playlists[0].name, "Late Night Drive")
        XCTAssertEqual(playlists[0].tracks.first?.title, "Starboy")
        XCTAssertEqual(playlists[1].tracks.first?.artist, "Amr Diab")
    }

    func testParseEmbedHtmlExtractsTrackList() throws {
        let html = """
        <html><body>
        <script id="__NEXT_DATA__" type="application/json">
        {"props":{"pageProps":{"state":{"data":{"entity":{
          "name":"Arab Hits",
          "subtitle":"PulsePlay Curator",
          "coverArt":{"sources":[{"url":"https://i.scdn.co/image/cover.jpg"}]},
          "trackList":[
            {"title":"Sabra","subtitle":"AL SHAMI","uid":"abc1234567","duration":210000,"uri":"spotify:track:abc1234567"},
            {"title":"Ashanak","subtitle":"Siilawy","uid":"def7654321","duration":195000,"uri":"spotify:track:def7654321"}
          ]
        }}}}}}
        </script>
        </body></html>
        """
        let importer = SpotifyImporter()
        let ref = ParsedSpotifyRef(kind: "playlist", id: "37i9dQZF1DXcBWIGoYBM5M")
        let playlist = try importer.parseEmbedHtml(html, ref: ref)
        XCTAssertEqual(playlist.name, "Arab Hits")
        XCTAssertEqual(playlist.image, "https://i.scdn.co/image/cover.jpg")
        XCTAssertEqual(playlist.tracks.count, 2)
        XCTAssertEqual(playlist.tracks[0].id, "sp_abc1234567")
        XCTAssertEqual(playlist.tracks[1].artist, "Siilawy")
    }

    // MARK: - YouTubeAudioResolver Pure Helpers

    func testYouTubeResolverNormalizationAndVideoIdExtraction() {
        XCTAssertEqual(YouTubeAudioResolver.extractVideoId("dQw4w9WgXcQ"), "dQw4w9WgXcQ")
        XCTAssertEqual(YouTubeAudioResolver.extractVideoId("https://youtu.be/dQw4w9WgXcQ?t=10"), "dQw4w9WgXcQ")
        XCTAssertEqual(YouTubeAudioResolver.extractVideoId("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=RD"), "dQw4w9WgXcQ")
        XCTAssertNil(YouTubeAudioResolver.extractVideoId("short"))

        XCTAssertEqual(
            YouTubeAudioResolver.makeLookupKey(artist: "The Weeknd, Daft Punk", title: "Starboy (Official Video)"),
            "the weeknd::starboy"
        )
        XCTAssertEqual(YouTubeAudioResolver.parseDurationLabelSeconds("3:45"), 225)
        XCTAssertEqual(YouTubeAudioResolver.parseDurationLabelSeconds("1:02:05"), 3725)
    }

    func testYouTubeResolverCandidateScoringAndExpiryParsing() {
        let goodScore = YouTubeAudioResolver.scoreCandidate(
            candidateTitle: "The Weeknd - Blinding Lights (Official Audio)",
            candidateUploader: "The Weeknd - Topic",
            candidateDurationSec: 200,
            targetArtist: "The Weeknd",
            targetTitle: "Blinding Lights",
            targetDurationMs: 200_000
        )
        let badScore = YouTubeAudioResolver.scoreCandidate(
            candidateTitle: "Blinding Lights Karaoke Slowed #shorts",
            candidateUploader: "Random Channel",
            candidateDurationSec: 30,
            targetArtist: "The Weeknd",
            targetTitle: "Blinding Lights",
            targetDurationMs: 200_000
        )
        XCTAssertGreaterThan(goodScore, badScore + 60)

        let nowMs: Int64 = 1_700_000_000_000
        let expireSec: Int64 = 1_700_010_000
        let url = "https://rr1---sn.googlevideo.com/videoplayback?itag=140&expire=\(expireSec)&mime=audio%2Fmp4"
        let parsed = YouTubeAudioResolver.parseStreamExpiryMs(url, nowMs: nowMs)
        XCTAssertEqual(parsed, expireSec * 1000 - 5 * 60 * 1000)
    }

    // MARK: - DeezerCatalogClient Tests

    func testDeezerTopArtistsRankingAndIdValidation() {
        XCTAssertTrue(DeezerCatalogClient.isValidDeezerId("4050205"))
        XCTAssertFalse(DeezerCatalogClient.isValidDeezerId("abc123"))
        XCTAssertFalse(DeezerCatalogClient.isValidDeezerId(""))

        let history = HistoryData(recentTracks: [
            RecentTrack(id: "1", title: "Song A", artist: "AL SHAMI feat. Guest"),
            RecentTrack(id: "2", title: "Song B", artist: "AL SHAMI")
        ])
        let library = LibraryData(likedTracks: [
            Track(id: "3", title: "Song C", artist: "Amr Diab")
        ])
        let ranked = DeezerCatalogClient.extractUserTopArtists(
            favoriteArtists: ["Siilawy"],
            history: history,
            library: library,
            limit: 5
        )
        XCTAssertEqual(ranked.count, 3)
        XCTAssertTrue(ranked.contains("AL SHAMI"))
        XCTAssertTrue(ranked.contains("Siilawy"))
        XCTAssertEqual(ranked.last, "Amr Diab")
    }

    // MARK: - Themes & Deterministic Waveform Tests

    func testThemeRegistryHasElevenLiveAndSixStaticUniqueThemes() {
        XCTAssertEqual(PulseThemes.liveThemes.count, 11)
        XCTAssertEqual(PulseThemes.staticThemes.count, 6)
        XCTAssertEqual(PulseThemes.allThemes.count, 17)
        let uniqueIds = Set(PulseThemes.allThemes.map(\.id))
        XCTAssertEqual(uniqueIds.count, 17)
        XCTAssertEqual(PulseThemes.byId("unknown-id").id, PulseThemes.cosmicDrift.id)
        for id in ["velvet-synthwave", "emerald-matrix", "crimson-eclipse", "glacial-prism", "golden-mirage"] {
            XCTAssertEqual(PulseThemes.byId(id).id, id)
            XCTAssertTrue(PulseThemes.byId(id).isLive)
        }
    }

    func testDeterministicHeartbeatWaveformGenerator() {
        let waveA1 = generateHeartbeatWaveform(seed: "dz_123456", barCount: 72)
        let waveA2 = generateHeartbeatWaveform(seed: "dz_123456", barCount: 72)
        let waveB = generateHeartbeatWaveform(seed: "dz_999999", barCount: 72)

        XCTAssertEqual(waveA1.count, 72)
        XCTAssertEqual(waveA1, waveA2)
        XCTAssertNotEqual(waveA1, waveB)
        XCTAssertTrue(waveA1.allSatisfy { $0 >= 0.15 && $0 <= 1.0 })
    }

    func testYouTubeResolverInvalidatesCachedStream() async throws {
        let tempDir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let store = await MainActor.run { PulseStore(directory: tempDir) }
        let futureMs = Int64(Date().timeIntervalSince1970 * 1000) + 3_600_000
        let cachedStream = ResolvedAudioStream(
            videoId: "dQw4w9WgXcQ",
            streamUrl: "https://example.com/audio.m4a",
            mimeType: "audio/mp4",
            bitrateKbps: 128,
            durationSec: 212,
            title: "Never Gonna Give You Up",
            expiresAtMs: futureMs
        )
        let track = Track(
            id: "yt_dQw4w9WgXcQ",
            title: "Never Gonna Give You Up",
            artist: "Rick Astley",
            youtubeId: "dQw4w9WgXcQ"
        )
        store.writeAudioCache(AudioCacheSnapshot(
            ytMap: ["rick astley::never gonna give you up": "dQw4w9WgXcQ"],
            streamCache: ["yt::dQw4w9WgXcQ": cachedStream]
        ))

        let resolver = YouTubeAudioResolver(store: store)
        let before = await resolver.cacheStats()
        XCTAssertEqual(before.0, 1)
        XCTAssertEqual(before.1, 1)

        await resolver.invalidateCachedStream(for: track, videoId: "dQw4w9WgXcQ")
        let after = await resolver.cacheStats()
        XCTAssertEqual(after.1, 0)
        XCTAssertTrue(store.readAudioCache().streamCache.isEmpty)
    }

    @MainActor
    func testPlaybackManagerSeekGuardAndBeatTimerLifecycle() {
        let tempDir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let store = PulseStore(directory: tempDir)
        let resolver = YouTubeAudioResolver(store: store)
        let playback = PlaybackManager(audioResolver: resolver, store: store)

        XCTAssertEqual(playback.durationMs, 0)
        XCTAssertEqual(playback.positionMs, 0)
        XCTAssertFalse(playback.isBeatTimerActive)

        playback.seekTo(ms: 15_000)
        XCTAssertEqual(playback.positionMs, 0)

        playback.isPlaying = true
        XCTAssertTrue(playback.isBeatTimerActive)

        playback.pause()
        XCTAssertFalse(playback.isPlaying)
        XCTAssertFalse(playback.isBeatTimerActive)
    }

    func testPreviewFallbackEligibilityPreventsInfiniteLoop() {
        let trackWithPreview = Track(
            id: "dz_1",
            title: "Song",
            artist: "Artist",
            previewUrl: "https://cdns-preview.dzcdn.net/sample.mp3"
        )
        let trackWithoutPreview = Track(
            id: "dz_2",
            title: "No Preview",
            artist: "Artist",
            previewUrl: ""
        )

        XCTAssertTrue(PlaybackManager.canFallbackToPreview(track: trackWithPreview, isAlreadyPlayingPreview: false))
        XCTAssertFalse(PlaybackManager.canFallbackToPreview(track: trackWithPreview, isAlreadyPlayingPreview: true))
        XCTAssertFalse(PlaybackManager.canFallbackToPreview(track: trackWithoutPreview, isAlreadyPlayingPreview: false))
    }

    func testBackgroundImportParserReadsAndParsesExportCsv() async throws {
        let tempDir = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: tempDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tempDir) }

        let csvUrl = tempDir.appendingPathComponent("Night_Drive.csv")
        let csv = "Track Name,Artist Name(s),Album Name,Duration (ms),Track URI\n" +
            "Midnight City,M83,Hurry Up We're Dreaming,243000,spotify:track:1234567890abcd\n"
        try csv.write(to: csvUrl, atomically: true, encoding: .utf8)

        let importer = SpotifyImporter()
        let playlists = try await Task.detached(priority: .userInitiated) {
            try PulseViewModel.readAndParseExportFile(url: csvUrl, importer: importer)
        }.value

        XCTAssertEqual(playlists.count, 1)
        XCTAssertEqual(playlists[0].name, "Night_Drive")
        XCTAssertEqual(playlists[0].tracks.count, 1)
        XCTAssertEqual(playlists[0].tracks[0].title, "Midnight City")
    }
}
