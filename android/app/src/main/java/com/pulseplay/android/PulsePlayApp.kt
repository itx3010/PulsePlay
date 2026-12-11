package com.pulseplay.android

import android.app.Application
import coil.ImageLoader
import coil.disk.DiskCache
import coil.memory.MemoryCache
import com.pulseplay.android.data.audio.AudioDiskCache
import com.pulseplay.android.data.audio.OkHttpNewPipeDownloader
import com.pulseplay.android.data.audio.SponsorBlockClient
import com.pulseplay.android.data.audio.YouTubeAudioResolver
import com.pulseplay.android.data.catalog.DeezerCatalogClient
import com.pulseplay.android.data.spotify.SpotifyImporter
import com.pulseplay.android.data.store.PulseStore
import com.pulseplay.android.data.updater.AppUpdater
import com.pulseplay.android.playback.PlaybackController
import okhttp3.OkHttpClient
import org.schabi.newpipe.extractor.NewPipe
import java.io.File
import java.util.concurrent.TimeUnit

class PulsePlayApp : Application() {

    lateinit var httpClient: OkHttpClient
        private set
    lateinit var imageLoader: ImageLoader
        private set
    lateinit var store: PulseStore
        private set
    lateinit var catalog: DeezerCatalogClient
        private set
    lateinit var spotifyImporter: SpotifyImporter
        private set
    lateinit var audioDiskCache: AudioDiskCache
        private set
    lateinit var audioResolver: YouTubeAudioResolver
        private set
    lateinit var sponsorBlockClient: SponsorBlockClient
        private set
    lateinit var appUpdater: AppUpdater
        private set
    lateinit var playbackController: PlaybackController
        private set

    override fun onCreate() {
        super.onCreate()

        httpClient = OkHttpClient.Builder()
            .connectTimeout(15, TimeUnit.SECONDS)
            .readTimeout(25, TimeUnit.SECONDS)
            .writeTimeout(15, TimeUnit.SECONDS)
            .followRedirects(true)
            .build()

        NewPipe.init(OkHttpNewPipeDownloader(httpClient))

        imageLoader = ImageLoader.Builder(this)
            .okHttpClient(httpClient)
            .memoryCache {
                MemoryCache.Builder(this).maxSizePercent(0.22).build()
            }
            .diskCache {
                DiskCache.Builder()
                    .directory(File(cacheDir, "coil_images"))
                    .maxSizeBytes(64L * 1024L * 1024L)
                    .build()
            }
            .crossfade(true)
            .build()

        store = PulseStore(File(filesDir, "pulseplay_data"))
        catalog = DeezerCatalogClient(httpClient)
        spotifyImporter = SpotifyImporter(httpClient)
        audioDiskCache = AudioDiskCache(File(cacheDir, "audio_cache"), httpClient)
        audioResolver = YouTubeAudioResolver(store, httpClient, audioDiskCache)
        audioResolver.warmInnerTubeSession()
        sponsorBlockClient = SponsorBlockClient(httpClient)
        appUpdater = AppUpdater(this, httpClient)
        playbackController = PlaybackController(
            context = this,
            audioResolver = audioResolver,
            catalog = catalog,
            sponsorBlockClient = sponsorBlockClient,
            store = store,
            imageLoader = imageLoader
        )
    }
}
