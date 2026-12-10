package com.pulseplay.android.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.FastForward
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Radio
import androidx.compose.material.icons.rounded.SystemUpdate
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import coil.compose.AsyncImage
import com.pulseplay.android.data.audio.SkipSegment
import com.pulseplay.android.data.audio.SkippedSegmentNotice
import com.pulseplay.android.data.model.AlbumSummary
import com.pulseplay.android.data.model.Artist
import com.pulseplay.android.data.model.MixCard
import com.pulseplay.android.data.model.ShowcaseCard
import com.pulseplay.android.data.model.StationCard
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.updater.AppUpdater
import com.pulseplay.android.data.updater.UpdateCheckStatus
import com.pulseplay.android.data.updater.UpdateUiState
import com.pulseplay.android.ui.theme.LocalPulseTheme
import com.pulseplay.android.ui.theme.parseHexColor
import kotlin.math.abs

fun formatDuration(ms: Long): String {
    if (ms <= 0L) return "0:00"
    val totalSec = ms / 1000L
    val mins = totalSec / 60L
    val secs = totalSec % 60L
    return "$mins:${secs.toString().padStart(2, '0')}"
}

/**
 * Deterministic 72-bar FNV-1a + LCG heartbeat waveform profile matching desktop `pulse-engine.js`.
 */
fun generateHeartbeatWaveform(trackId: String, bars: Int = 72): List<Float> {
    var hash = 0x811c9dc5u
    for (ch in trackId) {
        hash = hash xor ch.code.toUInt()
        hash *= 0x01000193u
    }
    var state = hash.toInt()
    return List(bars) { idx ->
        state = state * 1664525 + 1013904223
        val rnd = ((state ushr 8) and 0xFFFF) / 65535f
        val envelope = 0.55f + 0.45f * kotlin.math.sin((idx.toFloat() / bars) * Math.PI).toFloat()
        (0.18f + rnd * 0.78f * envelope).coerceIn(0.15f, 0.98f)
    }
}

@Composable
fun ArtworkImage(
    url: String,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    cornerRadius: Dp = 10.dp,
    isCircle: Boolean = false
) {
    val theme = LocalPulseTheme.current
    val shape = if (isCircle) CircleShape else RoundedCornerShape(cornerRadius)
    Box(
        modifier = modifier
            .clip(shape)
            .background(theme.bgElevated),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = Icons.Rounded.MusicNote,
            contentDescription = null,
            tint = theme.textMuted,
            modifier = Modifier.size(22.dp)
        )
        if (url.isNotBlank()) {
            AsyncImage(
                model = url,
                contentDescription = contentDescription,
                contentScale = ContentScale.Crop,
                modifier = Modifier.fillMaxSize()
            )
        }
    }
}

@Composable
fun SectionHeader(
    title: String,
    subtitle: String? = null,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    Column(modifier = modifier.fillMaxWidth().padding(horizontal = 16.dp)) {
        Text(
            text = title,
            style = MaterialTheme.typography.headlineMedium,
            color = theme.textPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
        if (!subtitle.isNullOrBlank()) {
            Spacer(Modifier.height(2.dp))
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = theme.textMuted,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
fun TrackRow(
    track: Track,
    isCurrent: Boolean,
    isPlaying: Boolean,
    isLiked: Boolean,
    onClick: () -> Unit,
    onToggleLike: () -> Unit,
    onQueueClick: (() -> Unit)? = null,
    onStartRadio: (() -> Unit)? = null,
    indexLabel: Int? = null,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    var menuExpanded by remember { mutableStateOf(false) }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(if (isCurrent) theme.accentTint else Color.Transparent)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (indexLabel != null) {
            Box(
                modifier = Modifier.width(26.dp),
                contentAlignment = Alignment.CenterStart
            ) {
                if (isCurrent && isPlaying) {
                    Icon(
                        imageVector = Icons.Rounded.GraphicEq,
                        contentDescription = "Playing",
                        tint = theme.accent,
                        modifier = Modifier.size(16.dp)
                    )
                } else {
                    Text(
                        text = indexLabel.toString(),
                        style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                        color = if (isCurrent) theme.accent else theme.textMuted
                    )
                }
            }
        }

        ArtworkImage(
            url = track.image,
            contentDescription = track.title,
            cornerRadius = 8.dp,
            modifier = Modifier.size(46.dp)
        )

        Spacer(Modifier.width(12.dp))

        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = track.title,
                style = MaterialTheme.typography.titleMedium,
                color = if (isCurrent) theme.accent else theme.textPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = track.artist,
                style = MaterialTheme.typography.bodySmall,
                color = theme.textSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }

        if (track.durationMs > 0L) {
            Text(
                text = formatDuration(track.durationMs),
                style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                color = theme.textMuted,
                modifier = Modifier.padding(horizontal = 6.dp)
            )
        }

        IconButton(
            onClick = onToggleLike,
            modifier = Modifier.size(36.dp)
        ) {
            Icon(
                imageVector = if (isLiked) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                contentDescription = if (isLiked) "Remove like" else "Like track",
                tint = if (isLiked) theme.accent else theme.textMuted,
                modifier = Modifier.size(18.dp)
            )
        }

        if (onQueueClick != null && onStartRadio != null) {
            Box {
                IconButton(
                    onClick = { menuExpanded = true },
                    modifier = Modifier.size(36.dp)
                ) {
                    Icon(
                        imageVector = Icons.Rounded.MoreVert,
                        contentDescription = "Track actions",
                        tint = theme.textMuted,
                        modifier = Modifier.size(18.dp)
                    )
                }
                DropdownMenu(
                    expanded = menuExpanded,
                    onDismissRequest = { menuExpanded = false },
                    containerColor = theme.bgElevated
                ) {
                    DropdownMenuItem(
                        text = { Text("Add to Queue", color = theme.textPrimary) },
                        leadingIcon = {
                            Icon(Icons.Rounded.QueueMusic, contentDescription = null, tint = theme.textSecondary)
                        },
                        onClick = {
                            menuExpanded = false
                            onQueueClick()
                        }
                    )
                    DropdownMenuItem(
                        text = { Text("Start Radio", color = theme.textPrimary) },
                        leadingIcon = {
                            Icon(Icons.Rounded.Radio, contentDescription = null, tint = theme.accent)
                        },
                        onClick = {
                            menuExpanded = false
                            onStartRadio()
                        }
                    )
                }
            }
        } else if (onQueueClick != null) {
            IconButton(
                onClick = onQueueClick,
                modifier = Modifier.size(36.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.QueueMusic,
                    contentDescription = "Add to queue",
                    tint = theme.textMuted,
                    modifier = Modifier.size(18.dp)
                )
            }
        } else if (onStartRadio != null) {
            IconButton(
                onClick = onStartRadio,
                modifier = Modifier.size(36.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.Radio,
                    contentDescription = "Start radio",
                    tint = theme.textMuted,
                    modifier = Modifier.size(18.dp)
                )
            }
        }
    }
}

@Composable
fun MixCardItem(
    mix: MixCard,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    val bandColor = remember(mix.accentColorHex) { parseHexColor(mix.accentColorHex, theme.accent) }

    Column(
        modifier = modifier
            .width(152.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(theme.bgCard)
            .border(1.dp, theme.stroke, RoundedCornerShape(14.dp))
            .clickable(onClick = onClick)
            .padding(10.dp)
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .clip(RoundedCornerShape(10.dp))
        ) {
            ArtworkImage(
                url = mix.image,
                contentDescription = mix.title,
                cornerRadius = 10.dp,
                modifier = Modifier.fillMaxSize()
            )
            // Gradient scrim for crisp label readability
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .background(
                        Brush.verticalGradient(
                            colors = listOf(Color.Transparent, Color.Black.copy(alpha = 0.72f)),
                            startY = 120f
                        )
                    )
            )
            // Bottom accent stripe
            Box(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .fillMaxWidth()
                    .height(4.dp)
                    .background(bandColor)
            )
            Text(
                text = mix.artistName,
                style = MaterialTheme.typography.labelMedium,
                color = Color.White,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .padding(horizontal = 8.dp, vertical = 10.dp)
            )
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = mix.title,
            style = MaterialTheme.typography.titleMedium,
            color = theme.textPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = mix.subtitle,
            style = MaterialTheme.typography.bodySmall,
            color = theme.textSecondary,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
            minLines = 2
        )
    }
}

@Composable
fun TriAvatarStationCard(
    station: StationCard,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    val pastel = remember(station.bgColorHex) { parseHexColor(station.bgColorHex, theme.secondary) }

    Column(
        modifier = modifier
            .width(164.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(theme.bgCard)
            .border(1.dp, theme.stroke, RoundedCornerShape(14.dp))
            .clickable(onClick = onClick)
            .padding(10.dp)
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(116.dp)
                .clip(RoundedCornerShape(10.dp))
                .background(
                    Brush.linearGradient(
                        listOf(pastel.copy(alpha = 0.90f), pastel.copy(alpha = 0.62f))
                    )
                ),
            contentAlignment = Alignment.Center
        ) {
            // Left, right, and center overlapping artist avatars
            ArtworkImage(
                url = station.leftImage,
                contentDescription = null,
                isCircle = true,
                modifier = Modifier
                    .offset(x = (-34).dp, y = 4.dp)
                    .size(54.dp)
                    .border(2.dp, Color.Black.copy(alpha = 0.35f), CircleShape)
            )
            ArtworkImage(
                url = station.rightImage,
                contentDescription = null,
                isCircle = true,
                modifier = Modifier
                    .offset(x = 34.dp, y = 4.dp)
                    .size(54.dp)
                    .border(2.dp, Color.Black.copy(alpha = 0.35f), CircleShape)
            )
            ArtworkImage(
                url = station.centerImage,
                contentDescription = station.title,
                isCircle = true,
                modifier = Modifier
                    .size(68.dp)
                    .border(2.5.dp, Color.White.copy(alpha = 0.9f), CircleShape)
            )
            Surface(
                color = Color.Black.copy(alpha = 0.52f),
                shape = RoundedCornerShape(999.dp),
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .padding(6.dp)
            ) {
                Text(
                    text = "RADIO",
                    style = MaterialTheme.typography.labelSmall,
                    color = Color.White,
                    modifier = Modifier.padding(horizontal = 7.dp, vertical = 2.dp)
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = station.title,
            style = MaterialTheme.typography.titleMedium,
            color = theme.textPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = station.subtitle,
            style = MaterialTheme.typography.bodySmall,
            color = theme.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
fun ShowcaseBannerCard(
    card: ShowcaseCard,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    val accent = remember(card.accentColorHex) { parseHexColor(card.accentColorHex, theme.accent) }

    Row(
        modifier = modifier
            .width(264.dp)
            .clip(RoundedCornerShape(14.dp))
            .background(
                Brush.horizontalGradient(
                    listOf(accent.copy(alpha = 0.22f), theme.bgCard)
                )
            )
            .border(1.dp, accent.copy(alpha = 0.34f), RoundedCornerShape(14.dp))
            .clickable(onClick = onClick)
            .padding(10.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        ArtworkImage(
            url = card.image,
            contentDescription = card.title,
            cornerRadius = 10.dp,
            modifier = Modifier.size(64.dp)
        )
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = card.kicker,
                style = MaterialTheme.typography.labelSmall,
                color = accent,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = card.title,
                style = MaterialTheme.typography.titleMedium,
                color = theme.textPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = card.subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = theme.textSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
        Surface(
            color = accent,
            shape = CircleShape,
            modifier = Modifier.size(32.dp)
        ) {
            Box(contentAlignment = Alignment.Center) {
                Icon(
                    imageVector = Icons.Rounded.PlayArrow,
                    contentDescription = "Play",
                    tint = Color.Black,
                    modifier = Modifier.size(18.dp)
                )
            }
        }
    }
}

@Composable
fun ArtistAvatarCard(
    artist: Artist,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    Column(
        modifier = modifier
            .width(106.dp)
            .clip(RoundedCornerShape(12.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally
    ) {
        ArtworkImage(
            url = artist.image,
            contentDescription = artist.name,
            isCircle = true,
            modifier = Modifier
                .size(88.dp)
                .border(1.5.dp, theme.strokeStrong, CircleShape)
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = artist.name,
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Medium),
            color = theme.textPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
fun AlbumSquareCard(
    album: AlbumSummary,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    Column(
        modifier = modifier
            .width(142.dp)
            .clip(RoundedCornerShape(12.dp))
            .clickable(onClick = onClick)
            .padding(4.dp)
    ) {
        ArtworkImage(
            url = album.image,
            contentDescription = album.title,
            cornerRadius = 10.dp,
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .border(1.dp, theme.stroke, RoundedCornerShape(10.dp))
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = album.title,
            style = MaterialTheme.typography.titleMedium,
            color = theme.textPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = album.artist,
            style = MaterialTheme.typography.bodySmall,
            color = theme.textSecondary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
    }
}

@Composable
fun PulseFilterChip(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(999.dp),
        color = if (selected) theme.accent else theme.bgCard,
        border = if (selected) null else BorderStroke(1.dp, theme.stroke),
        modifier = modifier
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = if (selected) theme.accentFg else theme.textSecondary,
            modifier = Modifier.padding(horizontal = 14.dp, vertical = 7.dp)
        )
    }
}

@Composable
fun HeartbeatWaveformScrubber(
    trackId: String,
    progress: Float,
    beatEnergy: Float,
    activeColor: Color,
    headColor: Color,
    onSeekFraction: (Float) -> Unit,
    skipSegments: List<SkipSegment> = emptyList(),
    durationMs: Long = 0L,
    modifier: Modifier = Modifier
) {
    val bars = remember(trackId) { generateHeartbeatWaveform(trackId, 72) }
    val clampedProgress = progress.coerceIn(0f, 1f)
    val durationSec = if (durationMs > 0L) durationMs / 1000.0 else 0.0
    val sponsorMarkerColor = Color(0xFFFFB020)

    Canvas(
        modifier = modifier
            .fillMaxWidth()
            .height(44.dp)
            .pointerInput(trackId) {
                detectTapGestures { offset ->
                    val frac = (offset.x / size.width.coerceAtLeast(1)).coerceIn(0f, 1f)
                    onSeekFraction(frac)
                }
            }
            .pointerInput(trackId) {
                detectHorizontalDragGestures { change, _ ->
                    change.consume()
                    val frac = (change.position.x / size.width.coerceAtLeast(1)).coerceIn(0f, 1f)
                    onSeekFraction(frac)
                }
            }
    ) {
        val count = bars.size
        val step = size.width / count
        val barWidth = (step * 0.62f).coerceAtLeast(2f)
        val headIdx = (clampedProgress * (count - 1)).toInt()

        for (i in 0 until count) {
            val barTimeSec = if (durationSec > 0.0) (i.toDouble() / count.toDouble()) * durationSec else -1.0
            val inSponsorSegment = barTimeSec >= 0.0 && skipSegments.any { seg ->
                barTimeSec >= seg.startSec && barTimeSec <= seg.endSec
            }
            val distFromHead = abs(i - headIdx)
            val beatBoost = if (distFromHead <= 3) beatEnergy * (1f - distFromHead * 0.25f) * 0.32f else 0f
            val h = ((bars[i] + beatBoost).coerceIn(0.14f, 1f)) * size.height * 0.92f
            val x = i * step + (step - barWidth) * 0.5f
            val y = (size.height - h) * 0.5f

            val color = when {
                i == headIdx -> headColor
                inSponsorSegment -> sponsorMarkerColor.copy(alpha = if (i < headIdx) 0.85f else 0.55f)
                i < headIdx -> activeColor
                else -> Color.White.copy(alpha = 0.22f)
            }
            drawRoundRect(
                color = color,
                topLeft = Offset(x, y),
                size = Size(barWidth, h),
                cornerRadius = CornerRadius(barWidth * 0.5f, barWidth * 0.5f)
            )
        }
    }
}

@Composable
fun UpdateAvailableBanner(
    updateState: UpdateUiState,
    onAction: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    val version = updateState.latestVersion ?: return
    val isDownloading = updateState.status == UpdateCheckStatus.DOWNLOADING
    val actionLabel = when (updateState.status) {
        UpdateCheckStatus.DOWNLOADING -> "Downloading"
        UpdateCheckStatus.READY_TO_INSTALL -> "Install"
        UpdateCheckStatus.NEEDS_INSTALL_PERMISSION -> "Allow"
        else -> "Update"
    }
    val subtitle = when (updateState.status) {
        UpdateCheckStatus.DOWNLOADING -> {
            val pct = (updateState.downloadProgress * 100f).toInt()
            "Downloading verified APK ($pct%)..."
        }
        UpdateCheckStatus.READY_TO_INSTALL -> "Verified with SHA-256 · Ready to install"
        UpdateCheckStatus.NEEDS_INSTALL_PERMISSION -> "Enable Install Unknown Apps, then tap Install"
        else -> "PulsePlay v$version is ready to download"
    }

    Surface(
        color = theme.bgElevated,
        border = BorderStroke(1.dp, theme.accent.copy(alpha = 0.55f)),
        shape = RoundedCornerShape(14.dp),
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 6.dp)
    ) {
        Column(modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.SystemUpdate,
                    contentDescription = null,
                    tint = theme.accent,
                    modifier = Modifier.size(20.dp)
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "Update Available · v$version",
                        style = MaterialTheme.typography.titleMedium,
                        color = theme.textPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                        color = theme.textSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                if (!isDownloading) {
                    Surface(
                        onClick = onAction,
                        color = theme.accent,
                        shape = RoundedCornerShape(999.dp)
                    ) {
                        Text(
                            text = actionLabel,
                            style = MaterialTheme.typography.labelMedium,
                            color = theme.accentFg,
                            modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp)
                        )
                    }
                    IconButton(onClick = onDismiss, modifier = Modifier.size(32.dp)) {
                        Icon(
                            imageVector = Icons.Rounded.Close,
                            contentDescription = "Dismiss update banner",
                            tint = theme.textMuted,
                            modifier = Modifier.size(16.dp)
                        )
                    }
                }
            }
            if (isDownloading) {
                Spacer(Modifier.height(8.dp))
                LinearProgressIndicator(
                    progress = { updateState.downloadProgress },
                    color = theme.accent,
                    trackColor = theme.bgCard,
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(4.dp)
                        .clip(RoundedCornerShape(999.dp))
                )
            }
        }
    }
}

@Composable
fun UpdateAvailableDialog(
    updateState: UpdateUiState,
    onAction: () -> Unit,
    onDismiss: () -> Unit
) {
    val theme = LocalPulseTheme.current
    val version = updateState.latestVersion ?: return
    val highlights = remember(updateState.releaseNotes) {
        AppUpdater.parseReleaseNotesHighlights(updateState.releaseNotes)
    }
    val isDownloading = updateState.status == UpdateCheckStatus.DOWNLOADING
    val isReady = updateState.status == UpdateCheckStatus.READY_TO_INSTALL
    val needsPermission = updateState.status == UpdateCheckStatus.NEEDS_INSTALL_PERMISSION
    val pct = (updateState.downloadProgress * 100f).toInt().coerceIn(0, 100)
    val sizeMb = if (updateState.assetSizeBytes > 0L) {
        String.format(java.util.Locale.US, "%.1f MB", updateState.assetSizeBytes / (1024f * 1024f))
    } else {
        null
    }
    val primaryLabel = when (updateState.status) {
        UpdateCheckStatus.DOWNLOADING -> "Downloading ($pct%)..."
        UpdateCheckStatus.READY_TO_INSTALL -> "Install APK"
        UpdateCheckStatus.NEEDS_INSTALL_PERMISSION -> "Allow Install"
        else -> "Update Now"
    }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Surface(
            color = theme.bgPanel,
            border = BorderStroke(1.dp, theme.accent.copy(alpha = 0.7f)),
            shape = RoundedCornerShape(20.dp),
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
        ) {
            Column(modifier = Modifier.padding(20.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Surface(
                            color = theme.accentTint,
                            shape = CircleShape,
                            modifier = Modifier.size(34.dp)
                        ) {
                            Box(contentAlignment = Alignment.Center) {
                                Icon(
                                    imageVector = Icons.Rounded.SystemUpdate,
                                    contentDescription = null,
                                    tint = theme.accent,
                                    modifier = Modifier.size(18.dp)
                                )
                            }
                        }
                        Spacer(Modifier.width(10.dp))
                        Column {
                            Text(
                                text = "PULSE PLAY UPDATE",
                                style = MaterialTheme.typography.labelSmall,
                                color = theme.accent
                            )
                            Text(
                                text = if (isReady) "v$version ready to install" else "What's New in v$version",
                                style = MaterialTheme.typography.titleLarge,
                                color = theme.textPrimary
                            )
                        }
                    }
                    IconButton(onClick = onDismiss, modifier = Modifier.size(32.dp)) {
                        Icon(
                            imageVector = Icons.Rounded.Close,
                            contentDescription = "Close update dialog",
                            tint = theme.textMuted,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                }

                Spacer(Modifier.height(10.dp))

                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Surface(
                        color = theme.accentTint,
                        border = BorderStroke(1.dp, theme.accent.copy(alpha = 0.55f)),
                        shape = RoundedCornerShape(999.dp)
                    ) {
                        Text(
                            text = "v${updateState.currentVersion} → v$version",
                            style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                            color = theme.accent,
                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                        )
                    }
                    if (sizeMb != null) {
                        Surface(
                            color = theme.bgElevated,
                            border = BorderStroke(1.dp, theme.stroke),
                            shape = RoundedCornerShape(999.dp)
                        ) {
                            Text(
                                text = sizeMb,
                                style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                                color = theme.textSecondary,
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                            )
                        }
                    }
                }

                Spacer(Modifier.height(14.dp))
                HorizontalDivider(color = theme.stroke)
                Spacer(Modifier.height(12.dp))

                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(max = 240.dp)
                        .verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    highlights.forEach { bullet ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.Top
                        ) {
                            Box(
                                modifier = Modifier
                                    .padding(top = 6.dp)
                                    .size(6.dp)
                                    .clip(CircleShape)
                                    .background(theme.accent)
                            )
                            Spacer(Modifier.width(10.dp))
                            Text(
                                text = bullet,
                                style = MaterialTheme.typography.bodyMedium,
                                color = theme.textPrimary,
                                modifier = Modifier.weight(1f)
                            )
                        }
                    }
                }

                if (isDownloading) {
                    Spacer(Modifier.height(14.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(
                            text = "Downloading verified APK...",
                            style = MaterialTheme.typography.bodySmall,
                            color = theme.textSecondary
                        )
                        Text(
                            text = "$pct%",
                            style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                            color = theme.accent
                        )
                    }
                    Spacer(Modifier.height(6.dp))
                    LinearProgressIndicator(
                        progress = { updateState.downloadProgress },
                        color = theme.accent,
                        trackColor = theme.bgElevated,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(6.dp)
                            .clip(RoundedCornerShape(999.dp))
                    )
                }

                if (needsPermission || !updateState.errorMessage.isNullOrBlank()) {
                    Spacer(Modifier.height(10.dp))
                    Text(
                        text = updateState.errorMessage ?: "Enable Install unknown apps for PulsePlay.",
                        style = MaterialTheme.typography.bodySmall,
                        color = if (needsPermission) theme.accent else theme.danger
                    )
                }

                Spacer(Modifier.height(16.dp))

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.End,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    TextButton(onClick = onDismiss) {
                        Text("Later", color = theme.textSecondary)
                    }
                    Spacer(Modifier.width(8.dp))
                    Button(
                        onClick = onAction,
                        enabled = !isDownloading,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = theme.accent,
                            contentColor = theme.accentFg
                        )
                    ) {
                        Text(primaryLabel)
                    }
                }
            }
        }
    }
}

@Composable
fun SponsorSkipUndoBanner(
    notice: SkippedSegmentNotice,
    onUndo: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    Surface(
        color = theme.bgElevated,
        border = BorderStroke(1.dp, theme.accent.copy(alpha = 0.45f)),
        shape = RoundedCornerShape(999.dp),
        modifier = modifier.padding(horizontal = 16.dp, vertical = 6.dp)
    ) {
        Row(
            modifier = Modifier.padding(start = 14.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Icon(
                imageVector = Icons.Rounded.FastForward,
                contentDescription = null,
                tint = theme.accent,
                modifier = Modifier.size(16.dp)
            )
            Spacer(Modifier.width(8.dp))
            Text(
                text = "Skipped ${notice.label}",
                style = MaterialTheme.typography.bodySmall,
                color = theme.textPrimary
            )
            Spacer(Modifier.width(6.dp))
            TextButton(onClick = onUndo) {
                Text("Undo", color = theme.accent, style = MaterialTheme.typography.labelMedium)
            }
            IconButton(onClick = onDismiss, modifier = Modifier.size(28.dp)) {
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = "Dismiss",
                    tint = theme.textMuted,
                    modifier = Modifier.size(15.dp)
                )
            }
        }
    }
}

/**
 * Real-time 48-bar PCM Spectrum Visualizer matching desktop `drawFullVisualizer`.
 */
@Composable
fun PulseSpectrumVisualizer(
    spectrum: List<Float>,
    topColor: Color,
    bottomColor: Color,
    modifier: Modifier = Modifier
) {
    Canvas(modifier = modifier.fillMaxWidth().height(92.dp)) {
        val count = spectrum.size.coerceAtLeast(1)
        val step = size.width / count
        val barWidth = (step * 0.66f).coerceAtLeast(2f)
        val brush = Brush.verticalGradient(listOf(topColor, bottomColor))

        for (i in 0 until count) {
            val v = spectrum[i].coerceIn(0.06f, 1f)
            val h = v * size.height
            val x = i * step + (step - barWidth) * 0.5f
            val y = size.height - h
            drawRoundRect(
                brush = brush,
                topLeft = Offset(x, y),
                size = Size(barWidth, h),
                cornerRadius = CornerRadius(barWidth * 0.5f, barWidth * 0.5f)
            )
        }
    }
}
