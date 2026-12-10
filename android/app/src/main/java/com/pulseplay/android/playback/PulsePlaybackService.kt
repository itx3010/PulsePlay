package com.pulseplay.android.playback

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.audiofx.LoudnessEnhancer
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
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
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

@OptIn(UnstableApi::class)
class PulsePlaybackService : MediaSessionService() {

    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var mediaSession: MediaSession? = null
    private var exoPlayer: ExoPlayer? = null
    private var loudnessEnhancer: LoudnessEnhancer? = null
    private var attachedAudioSessionId: Int = C.AUDIO_SESSION_ID_UNSET
    private var currentAudioSessionId: Int = C.AUDIO_SESSION_ID_UNSET
    private var loudnessNormEnabled: Boolean = false

    companion object {
        private const val LOUDNESS_TARGET_GAIN_MB = 450
    }

    override fun onCreate() {
        super.onCreate()
        val app = application as PulsePlayApp
        loudnessNormEnabled = app.store.settings.value.loudnessNormEnabled

        val dataSourceFactory = OkHttpDataSource.Factory(app.httpClient)
            .setUserAgent(OkHttpNewPipeDownloader.USER_AGENT)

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
        applyLoudnessNormalization(currentAudioSessionId, loudnessNormEnabled)

        player.addListener(object : Player.Listener {
            override fun onAudioSessionIdChanged(audioSessionId: Int) {
                currentAudioSessionId = audioSessionId
                applyLoudnessNormalization(audioSessionId, loudnessNormEnabled)
            }
        })

        serviceScope.launch {
            app.store.settings
                .map { it.loudnessNormEnabled }
                .distinctUntilChanged()
                .collect { enabled ->
                    loudnessNormEnabled = enabled
                    applyLoudnessNormalization(currentAudioSessionId, enabled)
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

    private fun applyLoudnessNormalization(sessionId: Int, enabled: Boolean) {
        if (!enabled || sessionId == C.AUDIO_SESSION_ID_UNSET || sessionId == 0) {
            releaseLoudnessEnhancer()
            return
        }
        if (loudnessEnhancer != null && attachedAudioSessionId == sessionId) {
            runCatching {
                loudnessEnhancer?.setTargetGain(LOUDNESS_TARGET_GAIN_MB)
                loudnessEnhancer?.enabled = true
            }
            return
        }
        releaseLoudnessEnhancer()
        runCatching {
            val enhancer = LoudnessEnhancer(sessionId)
            enhancer.setTargetGain(LOUDNESS_TARGET_GAIN_MB)
            enhancer.enabled = true
            loudnessEnhancer = enhancer
            attachedAudioSessionId = sessionId
        }
    }

    private fun releaseLoudnessEnhancer() {
        runCatching {
            loudnessEnhancer?.enabled = false
            loudnessEnhancer?.release()
        }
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
        releaseLoudnessEnhancer()
        mediaSession?.run {
            player.release()
            release()
            mediaSession = null
        }
        exoPlayer = null
        super.onDestroy()
    }
}
