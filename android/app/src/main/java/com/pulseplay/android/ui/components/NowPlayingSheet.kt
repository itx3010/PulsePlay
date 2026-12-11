package com.pulseplay.android.ui.components

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Equalizer
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Radio
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pulseplay.android.data.model.AppSettings
import com.pulseplay.android.data.model.RepeatMode
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.playback.BeatTelemetry
import com.pulseplay.android.playback.PlaybackController
import com.pulseplay.android.playback.PlaybackUiState
import com.pulseplay.android.ui.theme.LocalPulseTheme
import com.pulseplay.android.ui.theme.PulseThemeSpec

internal fun nowPlayingBackdropBaseColor(theme: PulseThemeSpec): Color =
    theme.bgOuter.copy(alpha = 1f)

internal fun nowPlayingGlowAlpha(energy: Float): Float =
    (0.30f + energy.coerceIn(0f, 1f) * 0.14f).coerceAtMost(0.46f)

internal fun nowPlayingQualitySubtitle(playback: PlaybackUiState): String? = when {
    playback.isPreviewFallback -> "30s Preview · ${playback.bitrateKbps.coerceAtLeast(128)} kbps"
    playback.bitrateKbps > 0 -> "${playback.bitrateKbps} kbps · Ad-Free"
    else -> null
}

@Composable
fun NowPlayingOverlay(
    playback: PlaybackUiState,
    telemetry: BeatTelemetry,
    settings: AppSettings,
    isLiked: Boolean,
    likedIds: Set<String>,
    autoplayEnabled: Boolean,
    onDismiss: () -> Unit,
    onTogglePlayPause: () -> Unit,
    onSkipNext: () -> Unit,
    onSkipPrevious: () -> Unit,
    onSeekTo: (Long) -> Unit,
    onToggleShuffle: () -> Unit,
    onCycleRepeat: () -> Unit,
    onToggleLike: (Track) -> Unit,
    onToggleAutoplay: (Boolean) -> Unit,
    onStartRadio: (Track) -> Unit,
    onUndoSponsorSkip: () -> Unit,
    onDismissSponsorSkip: () -> Unit,
    onRetryFullStream: () -> Unit = {},
    onOpenArtist: (String?, String) -> Unit,
    onSelectQueueIndex: (Int) -> Unit,
    onToggleEq: (Boolean) -> Unit,
    onSelectEqPreset: (String) -> Unit,
    onSetEqBand: (Int, Float) -> Unit,
    onSetBassBoost: (Int) -> Unit,
    onSetAudioBoost: (Float) -> Unit,
    onResetAudioEffects: () -> Unit
) {
    val track = playback.currentTrack ?: return
    val theme = LocalPulseTheme.current
    val dynamicAccent = playback.dynamicAccentRgb?.let { Color(it.first, it.second, it.third) } ?: theme.accent
    val audioEffectsActive = hasActiveAudioEffects(settings)

    var showVisualizer by remember { mutableStateOf(false) }
    var showEqualizer by remember { mutableStateOf(false) }
    var showQueue by remember { mutableStateOf(false) }

    val ringProgress = remember { Animatable(1f) }
    LaunchedEffect(telemetry.beatHitCount) {
        if (telemetry.beatHitCount > 0L) {
            ringProgress.snapTo(0f)
            ringProgress.animateTo(1f, animationSpec = tween(620))
        }
    }

    val progress = if (playback.durationMs > 0L) {
        (playback.positionMs.toFloat() / playback.durationMs.toFloat()).coerceIn(0f, 1f)
    } else 0f

    Surface(
        modifier = Modifier
            .fillMaxSize()
            .pointerInput(Unit) {},
        color = nowPlayingBackdropBaseColor(theme)
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(
                    Brush.verticalGradient(
                        colors = listOf(
                            dynamicAccent.copy(alpha = nowPlayingGlowAlpha(telemetry.energy)),
                            Color.Transparent,
                            Color.Transparent
                        )
                    )
                )
                .statusBarsPadding()
                .navigationBarsPadding()
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 20.dp, vertical = 10.dp)
            ) {
                Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                IconButton(onClick = onDismiss) {
                    Icon(
                        imageVector = Icons.Rounded.KeyboardArrowDown,
                        contentDescription = "Collapse player",
                        tint = theme.textPrimary,
                        modifier = Modifier.size(28.dp)
                    )
                }

                Column(horizontalAlignment = Alignment.CenterHorizontally) {
                    Text(
                        text = "NOW PLAYING",
                        style = MaterialTheme.typography.labelSmall,
                        color = theme.textMuted
                    )
                    nowPlayingQualitySubtitle(playback)?.let { subtitle ->
                        Text(
                            text = subtitle,
                            style = MaterialTheme.typography.bodySmall,
                            color = if (playback.isPreviewFallback) theme.warning else dynamicAccent
                        )
                    }
                }

                Row {
                    IconButton(
                        onClick = {
                            val next = !showEqualizer
                            showEqualizer = next
                            if (next) {
                                showVisualizer = false
                                showQueue = false
                            }
                        }
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Tune,
                            contentDescription = "Equalizer and audio boost",
                            tint = if (showEqualizer || audioEffectsActive) dynamicAccent else theme.textSecondary
                        )
                    }
                    IconButton(
                        onClick = {
                            val next = !showVisualizer
                            showVisualizer = next
                            if (next) {
                                showEqualizer = false
                                showQueue = false
                            }
                        }
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Equalizer,
                            contentDescription = "Toggle spectrum visualizer",
                            tint = if (showVisualizer) dynamicAccent else theme.textSecondary
                        )
                    }
                    IconButton(
                        onClick = {
                            val next = !showQueue
                            showQueue = next
                            if (next) {
                                showEqualizer = false
                                showVisualizer = false
                            }
                        }
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.QueueMusic,
                            contentDescription = "Toggle queue",
                            tint = if (showQueue) dynamicAccent else theme.textSecondary
                        )
                    }
                }
            }

            Spacer(Modifier.height(10.dp))

            if (showQueue) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column {
                        Text(
                            text = "Up Next (${playback.queue.size})",
                            style = MaterialTheme.typography.titleLarge,
                            color = theme.textPrimary
                        )
                        if (playback.isAutoplayLoading) {
                            Text(
                                text = "Finding similar radio tracks...",
                                style = MaterialTheme.typography.bodySmall,
                                color = dynamicAccent
                            )
                        }
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = "Autoplay",
                            style = MaterialTheme.typography.labelMedium,
                            color = if (autoplayEnabled) dynamicAccent else theme.textMuted
                        )
                        Spacer(Modifier.width(8.dp))
                        Switch(
                            checked = autoplayEnabled,
                            onCheckedChange = onToggleAutoplay,
                            colors = SwitchDefaults.colors(
                                checkedThumbColor = theme.accentFg,
                                checkedTrackColor = dynamicAccent
                            )
                        )
                    }
                }
                LazyColumn(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    itemsIndexed(playback.queue, key = { idx, t -> "${t.id}_$idx" }) { idx, item ->
                        TrackRow(
                            track = item,
                            isCurrent = idx == playback.currentIndex,
                            isPlaying = playback.isPlaying && idx == playback.currentIndex,
                            isLiked = likedIds.contains(item.id),
                            onClick = { onSelectQueueIndex(idx) },
                            onToggleLike = { onToggleLike(item) },
                            onStartRadio = { onStartRadio(item) },
                            indexLabel = idx + 1
                        )
                    }
                }
            } else {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxWidth(),
                    contentAlignment = Alignment.Center
                ) {
                    if (showEqualizer) {
                        AudioEqualizerStudioPanel(
                            settings = settings,
                            accentColor = dynamicAccent,
                            onToggleEq = onToggleEq,
                            onSelectPreset = onSelectEqPreset,
                            onSetBand = onSetEqBand,
                            onSetBassBoost = onSetBassBoost,
                            onSetAudioBoost = onSetAudioBoost,
                            onReset = onResetAudioEffects,
                            modifier = Modifier.fillMaxSize()
                        )
                    } else if (showVisualizer) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(20.dp))
                                .background(theme.bgCard.copy(alpha = 0.72f))
                                .border(1.dp, dynamicAccent.copy(alpha = 0.35f), RoundedCornerShape(20.dp))
                                .padding(18.dp),
                            horizontalAlignment = Alignment.CenterHorizontally
                        ) {
                            ArtworkImage(
                                url = track.image,
                                contentDescription = track.title,
                                cornerRadius = 14.dp,
                                modifier = Modifier
                                    .size(132.dp)
                                    .graphicsLayer {
                                        scaleX = telemetry.beatScale
                                        scaleY = telemetry.beatScale
                                    }
                            )
                            Spacer(Modifier.height(22.dp))
                            PulseSpectrumVisualizer(
                                spectrum = telemetry.spectrum,
                                topColor = theme.secondary,
                                bottomColor = dynamicAccent.copy(alpha = 0.92f),
                                modifier = Modifier.height(136.dp)
                            )
                        }
                    } else {
                        Box(contentAlignment = Alignment.Center) {
                            if (ringProgress.value < 0.98f) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth(0.84f)
                                        .aspectRatio(1f)
                                        .graphicsLayer {
                                            val s = 1f + ringProgress.value * 0.14f
                                            scaleX = s
                                            scaleY = s
                                            alpha = (1f - ringProgress.value) * 0.45f
                                        }
                                        .border(2.5.dp, dynamicAccent, RoundedCornerShape(24.dp))
                                )
                            }

                            ArtworkImage(
                                url = track.image,
                                contentDescription = track.title,
                                cornerRadius = 20.dp,
                                modifier = Modifier
                                    .fillMaxWidth(0.84f)
                                    .aspectRatio(1f)
                                    .graphicsLayer {
                                        scaleX = telemetry.beatScale
                                        scaleY = telemetry.beatScale
                                    }
                                    .border(
                                        width = 1.5.dp,
                                        color = dynamicAccent.copy(alpha = 0.35f + telemetry.energy * 0.45f),
                                        shape = RoundedCornerShape(20.dp)
                                    )
                            )
                        }
                    }
                }
            }

            Spacer(Modifier.height(14.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = track.title,
                        style = MaterialTheme.typography.headlineMedium,
                        color = theme.textPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = track.artist,
                        style = MaterialTheme.typography.titleMedium,
                        color = theme.textSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.clickable {
                            onDismiss()
                            onOpenArtist(track.artistId.takeIf { it.isNotBlank() }, track.artist)
                        }
                    )
                }
                IconButton(onClick = { onStartRadio(track) }) {
                    Icon(
                        imageVector = Icons.Rounded.Radio,
                        contentDescription = "Start radio from this song",
                        tint = theme.textSecondary,
                        modifier = Modifier.size(23.dp)
                    )
                }
                IconButton(onClick = { onToggleLike(track) }) {
                    Icon(
                        imageVector = if (isLiked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                        contentDescription = if (isLiked) "Remove like" else "Like song",
                        tint = if (isLiked) dynamicAccent else theme.textSecondary,
                        modifier = Modifier.size(26.dp)
                    )
                }
            }

            playback.lastSkippedSegment?.let { notice ->
                Spacer(Modifier.height(6.dp))
                Box(modifier = Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                    SponsorSkipUndoBanner(
                        notice = notice,
                        onUndo = onUndoSponsorSkip,
                        onDismiss = onDismissSponsorSkip
                    )
                }
            }

            if (playback.isPreviewFallback && playback.errorMessage.isNullOrBlank()) {
                Spacer(Modifier.height(6.dp))
                Surface(
                    color = theme.warning.copy(alpha = 0.12f),
                    border = BorderStroke(1.dp, theme.warning.copy(alpha = 0.42f)),
                    shape = RoundedCornerShape(12.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(start = 12.dp, end = 6.dp, top = 8.dp, bottom = 8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Info,
                            contentDescription = null,
                            tint = theme.warning,
                            modifier = Modifier.size(18.dp)
                        )
                        Spacer(Modifier.width(10.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = if (playback.isAutoRetryingPreview) "Retrying full track..." else "Playing 30s preview",
                                style = MaterialTheme.typography.labelMedium,
                                color = theme.textPrimary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                text = playback.previewFallbackReason ?: PlaybackController.REASON_STREAM_UNAVAILABLE,
                                style = MaterialTheme.typography.bodySmall,
                                color = theme.textSecondary,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                        if (playback.isAutoRetryingPreview) {
                            Box(
                                modifier = Modifier.padding(horizontal = 14.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                CircularProgressIndicator(
                                    color = theme.warning,
                                    strokeWidth = 2.dp,
                                    modifier = Modifier.size(16.dp)
                                )
                            }
                        } else {
                            TextButton(
                                onClick = onRetryFullStream,
                                enabled = !playback.isResolving
                            ) {
                                Text(
                                    text = "Retry",
                                    style = MaterialTheme.typography.labelMedium,
                                    color = theme.warning
                                )
                            }
                        }
                    }
                }
            }

            if (!playback.errorMessage.isNullOrBlank()) {
                Spacer(Modifier.height(6.dp))
                Surface(
                    color = theme.danger.copy(alpha = 0.16f),
                    border = BorderStroke(1.dp, theme.danger.copy(alpha = 0.45f)),
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Text(
                        text = playback.errorMessage,
                        style = MaterialTheme.typography.bodySmall,
                        color = theme.textPrimary,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp)
                    )
                }
            }

            Spacer(Modifier.height(14.dp))

            HeartbeatWaveformScrubber(
                trackId = track.id,
                progress = progress,
                beatEnergy = telemetry.energy,
                activeColor = dynamicAccent,
                headColor = theme.secondary,
                skipSegments = playback.skipSegments,
                durationMs = playback.durationMs,
                onSeekFraction = { frac ->
                    if (playback.durationMs > 0L) {
                        onSeekTo((frac * playback.durationMs).toLong())
                    }
                }
            )

            Row(
                modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text(
                    text = formatDuration(playback.positionMs),
                    style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                    color = theme.textMuted
                )
                Text(
                    text = formatDuration(playback.durationMs),
                    style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                    color = theme.textMuted
                )
            }

            Spacer(Modifier.height(14.dp))

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                IconButton(onClick = onToggleShuffle) {
                    Icon(
                        imageVector = Icons.Rounded.Shuffle,
                        contentDescription = "Shuffle",
                        tint = if (playback.shuffleEnabled) dynamicAccent else theme.textMuted,
                        modifier = Modifier.size(24.dp)
                    )
                }

                IconButton(onClick = onSkipPrevious, modifier = Modifier.size(48.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.SkipPrevious,
                        contentDescription = "Previous track",
                        tint = theme.textPrimary,
                        modifier = Modifier.size(34.dp)
                    )
                }

                Surface(
                    onClick = onTogglePlayPause,
                    shape = CircleShape,
                    color = dynamicAccent,
                    modifier = Modifier
                        .size(66.dp)
                        .graphicsLayer {
                            val s = 1f + telemetry.energy * 0.06f
                            scaleX = s
                            scaleY = s
                        }
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        if (playback.isResolving || playback.isBuffering) {
                            CircularProgressIndicator(
                                color = Color.Black,
                                strokeWidth = 3.dp,
                                modifier = Modifier.size(28.dp)
                            )
                        } else {
                            Icon(
                                imageVector = if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                contentDescription = if (playback.isPlaying) "Pause" else "Play",
                                tint = Color.Black,
                                modifier = Modifier.size(34.dp)
                            )
                        }
                    }
                }

                IconButton(onClick = onSkipNext, modifier = Modifier.size(48.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.SkipNext,
                        contentDescription = "Next track",
                        tint = theme.textPrimary,
                        modifier = Modifier.size(34.dp)
                    )
                }

                IconButton(onClick = onCycleRepeat) {
                    Icon(
                        imageVector = if (playback.repeatMode == RepeatMode.ONE) Icons.Rounded.RepeatOne else Icons.Rounded.Repeat,
                        contentDescription = "Repeat mode",
                        tint = if (playback.repeatMode != RepeatMode.OFF) dynamicAccent else theme.textMuted,
                        modifier = Modifier.size(24.dp)
                    )
                }
            }

            Spacer(Modifier.height(10.dp))
        }
    }
    }
}
