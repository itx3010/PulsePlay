package com.pulseplay.android

import com.pulseplay.android.data.spotify.ParsedSpotifyRef
import com.pulseplay.android.data.spotify.SpotifyImporter
import okhttp3.OkHttpClient
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class SpotifyImporterTest {

    private val importer = SpotifyImporter(OkHttpClient())

    @Test
    fun parseSpotifyUrl_handlesUrlsEmbedsAndUris() {
        assertEquals(
            ParsedSpotifyRef("playlist", "37i9dQZF1DXcBWIGoYBM5M"),
            SpotifyImporter.parseSpotifyUrl("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc123")
        )
        assertEquals(
            ParsedSpotifyRef("album", "4yP0hdKOZPNshxUOjY0cZj"),
            SpotifyImporter.parseSpotifyUrl("https://open.spotify.com/intl-ar/album/4yP0hdKOZPNshxUOjY0cZj")
        )
        assertEquals(
            ParsedSpotifyRef("track", "0VjIjW4GlUZAMYd2vXMi3b"),
            SpotifyImporter.parseSpotifyUrl("spotify:track:0VjIjW4GlUZAMYd2vXMi3b")
        )
        assertNull(SpotifyImporter.parseSpotifyUrl("https://example.com/not-spotify"))
    }

    @Test
    fun extractBulkTrackIds_deduplicatesAndPreservesOrder() {
        val raw = """
            https://open.spotify.com/track/0VjIjW4GlUZAMYd2vXMi3b?si=1
            spotify:track:7MXVkk9YMctZqd1Srtv4MB
            https://open.spotify.com/embed/track/0VjIjW4GlUZAMYd2vXMi3b
        """.trimIndent()
        assertEquals(
            listOf("0VjIjW4GlUZAMYd2vXMi3b", "7MXVkk9YMctZqd1Srtv4MB"),
            SpotifyImporter.extractBulkTrackIds(raw)
        )
    }

    @Test
    fun parseEmbedHtml_extractsPlaylistTracks() {
        val html = """
            <html><body>
            <script id="__NEXT_DATA__" type="application/json">{
              "props":{"pageProps":{"state":{"data":{"entity":{
                "name":"Late Night Drive",
                "subtitle":"PulseUser",
                "visualIdentity":{"image":[{"url":"https://img.example/cover.jpg"}]},
                "trackList":[
                  {"title":"Blinding Lights","subtitle":"The Weeknd","uri":"spotify:track:0VjIjW4GlUZAMYd2vXMi3b","uid":"0VjIjW4GlUZAMYd2vXMi3b","duration":200040},
                  {"title":"Sabra","subtitle":"AL SHAMI","uri":"spotify:track:11111111112222222222","duration":185000}
                ]
              }}}}}
            }</script>
            </body></html>
        """.trimIndent()

        val pl = importer.parseEmbedHtml(html, ParsedSpotifyRef("playlist", "999999999999"))
        assertEquals("url_playlist_999999999999", pl.id)
        assertEquals("Late Night Drive", pl.name)
        assertEquals("https://img.example/cover.jpg", pl.image)
        assertEquals(2, pl.tracks.size)
        assertEquals("Blinding Lights", pl.tracks[0].title)
        assertEquals("The Weeknd", pl.tracks[0].artist)
        assertEquals(200040L, pl.tracks[0].durationMs)
        assertEquals("sp_11111111112222222222", pl.tracks[1].id)
    }

    @Test
    fun importExportifyCsv_parsesQuotedFieldsAndSemicolonArtists() {
        val csv = "\uFEFFTrack Name,Artist Name(s),Album Name,Duration (ms),Track URI,Album Image URL\n" +
            "\"Hello, World\",\"Artist A;Artist B\",\"My \"\"Best\"\" Album\",215000,spotify:track:abc123,https://img.example/a.jpg\n"

        val pl = importer.importExportifyCsv("favorites.csv", csv)
        assertEquals("favorites", pl.name)
        assertEquals("spotify-csv", pl.origin)
        assertEquals(1, pl.tracks.size)
        assertEquals("Hello, World", pl.tracks[0].title)
        assertEquals("Artist A, Artist B", pl.tracks[0].artist)
        assertEquals("My \"Best\" Album", pl.tracks[0].album)
        assertEquals(215000L, pl.tracks[0].durationMs)
    }

    @Test
    fun importSpotifyGdprJson_parsesBothPlaylistAndLibrarySchemas() {
        val playlistJson = """
            {"playlists":[{"name":"Gym","items":[{"track":{"trackName":"Lose Yourself","artistName":"Eminem","albumName":"8 Mile","trackUri":"spotify:track:xyz"}}]}]}
        """.trimIndent()
        val parsedPlaylists = importer.importSpotifyGdprJson("Playlist1.json", playlistJson)
        assertEquals(1, parsedPlaylists.size)
        assertEquals("Gym", parsedPlaylists[0].name)
        assertEquals("Lose Yourself", parsedPlaylists[0].tracks[0].title)

        val libraryJson = """
            {"tracks":[{"artist":"Amr Diab","album":"Tamally Maak","track":"Tamally Maak","uri":"spotify:track:amr1"}]}
        """.trimIndent()
        val parsedLib = importer.importSpotifyGdprJson("YourLibrary.json", libraryJson)
        assertEquals(1, parsedLib.size)
        assertNotNull(parsedLib[0].tracks.firstOrNull())
        assertEquals("Amr Diab", parsedLib[0].tracks[0].artist)
    }
}
