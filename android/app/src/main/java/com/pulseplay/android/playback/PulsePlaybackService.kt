package com.pulseplay.android.playback

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.audiofx.BassBoost
import android.media.audiofx.Equalizer
import android.media.audiofx.LoudnessEnhancer
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DefaultDataSource
import androidx.media3.datasource.okhttp.OkHttpDataSource
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.session.MediaSession
import androidx.media3.session.MediaSessionService
import com.pulseplay.android.MainActivity
import com.pulseplay.android.PulsePlayApp
import com.pulseplay.android.data.audio.OkHttpNewPipeDownloader
import com.pulseplay.android.data.model.AppSettings
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

@OptIn(UnstableApi::class)
class PulsePlaybackService : MediaSessionService() {

    private data class AudioFxConfig(
        val eqEnabled: Boolean,
        val eqBands: List<Float>,
        val bassBoostPercent: Int,
        val audioBoostDb: Float,
        val loudnessNormEnabled: Boolean
    ) {
        companion object {
            fun from(settings: AppSettings): AudioFxConfig = AudioFxConfig(
                eqEnabled = settings.eqEnabled,
                eqBands = AudioEqualizerEngine.sanitizeEqBands(settings.eqBands),
                bassBoostPercent = AudioEqualizerEngine.sanitizeBassBoostPercent(settings.bassBoostPercent),
                audioBoostDb = AudioEqualizerEngine.sanitizeAudioBoostDb(settings.audioBoostDb),
                loudnessNormEnabled = settings.loudnessNormEnabled
            )
        }
    }

    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var mediaSession: MediaSession? = null
    private var exoPlayer: ExoPlayer? = null
    private var equalizer: Equalizer? = null
    private var bassBoost: BassBoost? = null
    private var loudnessEnhancer: LoudnessEnhancer? = null
    private var attachedAudioSessionId: Int = C.AUDIO_SESSION_ID_UNSET
    private var currentAudioSessionId: Int = C.AUDIO_SESSION_ID_UNSET
    private var currentAudioFx: AudioFxConfig = AudioFxConfig(
        eqEnabled = false,
        eqBands = AudioEqualizerEngine.FLAT_BANDS,
        bassBoostPercent = 0,
        audioBoostDb = 0f,
        loudnessNormEnabled = false
    )

    override fun onCreate() {
        super.onCreate()
        val app = application as PulsePlayApp
        currentAudioFx = AudioFxConfig.from(app.store.settings.value)

        val okHttpDataSourceFactory = OkHttpDataSource.Factory(app.httpClient)
            .setUserAgent(OkHttpNewPipeDownloader.USER_AGENT)
        val dataSourceFactory = DefaultDataSource.Factory(this, okHttpDataSourceFactory)

        val renderersFactory = object : DefaultRenderersFactory(this) {
            override fun buildAudioSink(
                context: Context,
                enableFloatOutput: Boolean,
                enableAudioTrackPlaybackParams: Boolean
            ): AudioSink {
                return DefaultAudioSink.Builder(context)
                    .setAudioProcessors(arrayOf(BeatAudioProcessor()))
                    .setEnableFloatOutput(enableFloatOutput)
                    .setEnableAudioTrackPlaybackParams(enableAudioTrackPlaybackParams)
                    .build()
            }
        }

        val audioAttributes = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MUSIC)
            .build()

        val player = ExoPlayer.Builder(this, renderersFactory)
            .setMediaSourceFactory(DefaultMediaSourceFactory(dataSourceFactory))
            .setAudioAttributes(audioAttributes, true)
            .setHandleAudioBecomingNoisy(true)
            .setWakeMode(C.WAKE_MODE_NETWORK)
            .build()

        currentAudioSessionId = player.audioSessionId
        applyAudioEffects(currentAudioSessionId, currentAudioFx)

        player.addListener(object : Player.Listener {
            override fun onAudioSessionIdChanged(audioSessionId: Int) {
                currentAudioSessionId = audioSessionId
                applyAudioEffects(audioSessionId, currentAudioFx)
            }
        })

        serviceScope.launch {
            app.store.settings
                .map { AudioFxConfig.from(it) }
                .distinctUntilChanged()
                .collect { config ->
                    currentAudioFx = config
                    applyAudioEffects(currentAudioSessionId, config)
                }
        }

        val sessionPlayer = object : ForwardingPlayer(player) {
            override fun getAvailableCommands(): Player.Commands {
                return super.getAvailableCommands().buildUpon()
                    .add(Player.COMMAND_SEEK_TO_NEXT)
                    .add(Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
                    .add(Player.COMMAND_SEEK_TO_PREVIOUS)
                    .add(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
                    .build()
            }

            override fun isCommandAvailable(command: Int): Boolean {
                return when (command) {
                    Player.COMMAND_SEEK_TO_NEXT,
                    Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM,
                    Player.COMMAND_SEEK_TO_PREVIOUS,
                    Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM -> true
                    else -> super.isCommandAvailable(command)
                }
            }

            override fun seekToNext() {
                app.playbackController.skipNext()
            }

            override fun seekToNextMediaItem() {
                app.playbackController.skipNext()
            }

            override fun seekToPrevious() {
                app.playbackController.skipPrevious()
            }

            override fun seekToPreviousMediaItem() {
                app.playbackController.skipPrevious()
            }
        }

        val openIntent = Intent(this, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val sessionActivityPendingIntent = PendingIntent.getActivity(
            this,
            0,
            openIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )

        exoPlayer = player
        mediaSession = MediaSession.Builder(this, sessionPlayer)
            .setSessionActivity(sessionActivityPendingIntent)
            .build()
    }

    private fun applyAudioEffects(sessionId: Int, config: AudioFxConfig) {
        if (sessionId == C.AUDIO_SESSION_ID_UNSET || sessionId == 0) {
            releaseAudioEffects()
            return
        }
        if (attachedAudioSessionId != sessionId) {
            releaseAudioEffects()
            attachedAudioSessionId = sessionId
        }
        applyEqualizer(sessionId, config.eqEnabled, config.eqBands)
        applyBassBoost(sessionId, config.bassBoostPercent)
        applyLoudnessEnhancer(sessionId, config.audioBoostDb, config.loudnessNormEnabled)
    }

    private fun applyEqualizer(sessionId: Int, enabled: Boolean, bands: List<Float>) {
        if (!enabled) {
            runCatching { equalizer?.enabled = false }
            return
        }
        val fx = equalizer ?: runCatching { Equalizer(0, sessionId) }.getOrNull()?.also {
            equalizer = it
        } ?: return

        runCatching {
            val bandCount = fx.numberOfBands.toInt().coerceAtLeast(0)
            if (bandCount > 0) {
                val range = fx.bandLevelRange
                val minLevel = range.getOrNull(0)?.toInt() ?: -1200
                val maxLevel = range.getOrNull(1)?.toInt() ?: 1200
                val centerFreqsHz = List(bandCount) { idx ->
                    (fx.getCenterFreq(idx.toShort()) / 1000).coerceAtLeast(20)
                }
                val targets = AudioEqualizerEngine.mapTenBandToHardwareMillibels(
                    tenBandDb = bands,
                    hardwareCenterFreqHz = centerFreqsHz,
                    minLevelMb = minLevel,
                    maxLevelMb = maxLevel
                )
                for (idx in 0 until bandCount) {
                    fx.setBandLevel(idx.toShort(), targets[idx])
                }
            }
            fx.enabled = true
        }
    }

    private fun applyBassBoost(sessionId: Int, percent: Int) {
        if (percent <= 0) {
            runCatching {
                bassBoost?.setStrength(0)
                bassBoost?.enabled = false
            }
            return
        }
        val fx = bassBoost ?: runCatching { BassBoost(0, sessionId) }.getOrNull()?.also {
            bassBoost = it
        } ?: return

        runCatching {
            val strength = AudioEqualizerEngine.bassBoostPercentToStrength(percent)
            if (fx.strengthSupported) {
                fx.setStrength(strength)
            }
            fx.enabled = true
        }
    }

    private fun applyLoudnessEnhancer(sessionId: Int, audioBoostDb: Float, loudnessNormEnabled: Boolean) {
        val gainMb = AudioEqualizerEngine.computeEffectiveLoudnessGainMb(audioBoostDb, loudnessNormEnabled)
        if (gainMb <= 0) {
            runCatching {
                loudnessEnhancer?.setTargetGain(0)
                loudnessEnhancer?.enabled = false
            }
            return
        }
        val fx = loudnessEnhancer ?: runCatching { LoudnessEnhancer(sessionId) }.getOrNull()?.also {
            loudnessEnhancer = it
        } ?: return

        runCatching {
            fx.setTargetGain(gainMb)
            fx.enabled = true
        }
    }

    private fun releaseAudioEffects() {
        runCatching {
            equalizer?.enabled = false
            equalizer?.release()
        }
        runCatching {
            bassBoost?.enabled = false
            bassBoost?.release()
        }
        runCatching {
            loudnessEnhancer?.enabled = false
            loudnessEnhancer?.release()
        }
        equalizer = null
        bassBoost = null
        loudnessEnhancer = null
        attachedAudioSessionId = C.AUDIO_SESSION_ID_UNSET
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaSession? {
        return mediaSession
    }

    override fun onTaskRemoved(rootIntent: Intent?) {
        val player = exoPlayer
        if (player == null || !player.playWhenReady || player.mediaItemCount == 0) {
            stopSelf()
        }
    }

    override fun onDestroy() {
        serviceScope.cancel()
        releaseAudioEffects()
        mediaSession?.run {
            player.release()
            release()
            mediaSession = null
        }
        exoPlayer = null
        super.onDestroy()
    }
}
