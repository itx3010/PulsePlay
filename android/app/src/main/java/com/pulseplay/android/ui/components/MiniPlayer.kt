package com.pulseplay.android.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pulseplay.android.playback.BeatTelemetry
import com.pulseplay.android.playback.PlaybackUiState
import com.pulseplay.android.ui.theme.LocalPulseTheme

@Composable
fun MiniPlayerBar(
    playback: PlaybackUiState,
    telemetry: BeatTelemetry,
    onOpenFullPlayer: () -> Unit,
    onTogglePlayPause: () -> Unit,
    onSkipNext: () -> Unit,
    modifier: Modifier = Modifier
) {
    val track = playback.currentTrack ?: return
    val theme = LocalPulseTheme.current
    val dynamicAccent = playback.dynamicAccentRgb?.let { Color(it.first, it.second, it.third) } ?: theme.accent
    val progress = if (playback.durationMs > 0L) {
        (playback.positionMs.toFloat() / playback.durationMs.toFloat()).coerceIn(0f, 1f)
    } else 0f

    val borderColor = dynamicAccent.copy(alpha = (0.28f + telemetry.energy * 0.42f).coerceAtMost(0.75f))

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 10.dp, vertical = 4.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(theme.bgElevated.copy(alpha = 0.94f))
            .border(1.dp, borderColor, RoundedCornerShape(14.dp))
            .clickable(onClick = onOpenFullPlayer)
    ) {
        // Hairline top progress bar
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(2.5.dp)
                .background(Color.White.copy(alpha = 0.08f))
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(progress)
                    .height(2.5.dp)
                    .background(dynamicAccent)
            )
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 10.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            ArtworkImage(
                url = track.image,
                contentDescription = track.title,
                cornerRadius = 8.dp,
                modifier = Modifier
                    .size(44.dp)
                    .graphicsLayer {
                        val s = telemetry.beatScale
                        scaleX = s
                        scaleY = s
                    }
            )
            Spacer(Modifier.width(10.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = track.title,
                    style = MaterialTheme.typography.titleMedium,
                    color = theme.textPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                if (playback.isResolving) {
                    Text(
                        text = "Resolving ad-free audio...",
                        style = MaterialTheme.typography.bodySmall,
                        color = dynamicAccent,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                } else if (playback.isPreviewFallback) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.padding(top = 1.dp)
                    ) {
                        Surface(
                            color = theme.warning.copy(alpha = 0.16f),
                            border = BorderStroke(0.75.dp, theme.warning.copy(alpha = 0.5f)),
                            shape = RoundedCornerShape(999.dp)
                        ) {
                            Text(
                                text = if (playback.isAutoRetryingPreview) "Retrying..." else "30s preview",
                                style = MaterialTheme.typography.labelSmall,
                                color = theme.warning,
                                maxLines = 1,
                                modifier = Modifier.padding(horizontal = 6.dp, vertical = 1.dp)
                            )
                        }
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = track.artist,
                            style = MaterialTheme.typography.bodySmall,
                            color = theme.textSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                } else {
                    Text(
                        text = track.artist,
                        style = MaterialTheme.typography.bodySmall,
                        color = theme.textSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }

            if (playback.isResolving || playback.isBuffering) {
                Box(
                    modifier = Modifier.size(38.dp),
                    contentAlignment = Alignment.Center
                ) {
                    CircularProgressIndicator(
                        color = dynamicAccent,
                        strokeWidth = 2.5.dp,
                        modifier = Modifier.size(22.dp)
                    )
                }
            } else {
                Surface(
                    onClick = onTogglePlayPause,
                    shape = CircleShape,
                    color = dynamicAccent,
                    modifier = Modifier.size(36.dp)
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = if (playback.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                            contentDescription = if (playback.isPlaying) "Pause" else "Play",
                            tint = Color.Black,
                            modifier = Modifier.size(20.dp)
                        )
                    }
                }
            }

            IconButton(
                onClick = onSkipNext,
                modifier = Modifier.size(36.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.SkipNext,
                    contentDescription = "Next track",
                    tint = theme.textPrimary,
                    modifier = Modifier.size(22.dp)
                )
            }
        }
    }
}
