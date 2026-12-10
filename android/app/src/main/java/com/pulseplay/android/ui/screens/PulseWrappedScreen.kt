package com.pulseplay.android.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pulseplay.android.data.model.Track
import com.pulseplay.android.data.stats.DailyActivityBucket
import com.pulseplay.android.data.stats.ListeningStatsData
import com.pulseplay.android.data.stats.ListeningStatsEngine
import com.pulseplay.android.data.stats.StatsRange
import com.pulseplay.android.ui.components.ArtworkImage
import com.pulseplay.android.ui.components.PulseFilterChip
import com.pulseplay.android.ui.theme.LocalPulseTheme
import kotlinx.coroutines.launch

@Composable
fun PulseWrappedScreen(
    statsData: ListeningStatsData,
    onBack: () -> Unit,
    onOpenArtist: (String?, String) -> Unit,
    onPlayTracks: (List<Track>, Int) -> Unit,
    onClearStats: () -> Unit,
    onToast: (String) -> Unit,
    bottomPadding: PaddingValues = PaddingValues(bottom = 12.dp)
) {
    val theme = LocalPulseTheme.current
    val context = LocalContext.current
    val coroutineScope = rememberCoroutineScope()

    var selectedRange by remember { mutableStateOf(StatsRange.WEEK) }
    var isSharing by remember { mutableStateOf(false) }
    var showResetDialog by remember { mutableStateOf(false) }

    val summary = remember(statsData.events, selectedRange) {
        ListeningStatsEngine.computeSummary(
            events = statsData.events,
            range = selectedRange
        )
    }

    if (showResetDialog) {
        AlertDialog(
            onDismissRequest = { showResetDialog = false },
            containerColor = theme.bgElevated,
            titleContentColor = theme.textPrimary,
            textContentColor = theme.textSecondary,
            title = { Text("Reset listening stats?") },
            text = {
                Text("This clears all locally recorded plays, streaks, and Pulse Wrapped history on this device. Your playlists and liked songs stay untouched.")
            },
            confirmButton = {
                Button(
                    onClick = { showResetDialog = false },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = theme.accent,
                        contentColor = theme.accentFg
                    )
                ) {
                    Text("Keep Stats")
                }
            },
            dismissButton = {
                TextButton(
                    onClick = {
                        showResetDialog = false
                        onClearStats()
                    }
                ) {
                    Text("Reset All", color = theme.danger)
                }
            }
        )
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 12.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                IconButton(onClick = onBack, modifier = Modifier.size(40.dp)) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = "Back",
                        tint = theme.textPrimary
                    )
                }
                Spacer(Modifier.width(4.dp))
                Column {
                    Text(
                        text = "Pulse Wrapped",
                        style = MaterialTheme.typography.headlineMedium,
                        color = theme.textPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        text = "100% local listening analytics",
                        style = MaterialTheme.typography.bodySmall,
                        color = theme.textMuted
                    )
                }
            }

            if (summary.totalPlays > 0) {
                Surface(
                    onClick = {
                        if (!isSharing) {
                            isSharing = true
                            coroutineScope.launch {
                                val res = WrappedShareCardRenderer.renderAndShare(context, summary, theme)
                                isSharing = false
                                res.onFailure {
                                    onToast("Could not export share card")
                                }
                            }
                        }
                    },
                    color = theme.accent,
                    shape = RoundedCornerShape(999.dp)
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        if (isSharing) {
                            CircularProgressIndicator(
                                color = theme.accentFg,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(15.dp)
                            )
                        } else {
                            Icon(
                                imageVector = Icons.Rounded.Share,
                                contentDescription = "Share PNG card",
                                tint = theme.accentFg,
                                modifier = Modifier.size(16.dp)
                            )
                        }
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = "Share Card",
                            style = MaterialTheme.typography.labelMedium,
                            color = theme.accentFg
                        )
                    }
                }
            }
        }

        LazyRow(
            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            items(StatsRange.entries, key = { it.key }) { range ->
                PulseFilterChip(
                    label = range.label,
                    selected = selectedRange == range,
                    onClick = { selectedRange = range }
                )
            }
        }

        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = 12.dp,
                bottom = bottomPadding.calculateBottomPadding() + 24.dp
            ),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            if (summary.totalPlays == 0) {
                item(key = "empty_wrapped") {
                    Surface(
                        color = theme.bgCard,
                        border = BorderStroke(1.dp, theme.stroke),
                        shape = RoundedCornerShape(16.dp),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Column(
                            modifier = Modifier.padding(20.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.GraphicEq,
                                contentDescription = null,
                                tint = theme.accent,
                                modifier = Modifier.size(30.dp)
                            )
                            Text(
                                text = "No listening history in ${selectedRange.label.lowercase()}",
                                style = MaterialTheme.typography.titleLarge,
                                color = theme.textPrimary
                            )
                            Text(
                                text = "Play any song for at least 10 seconds to build your private listening rhythm, streaks, top artists, and shareable Wrapped card.",
                                style = MaterialTheme.typography.bodyMedium,
                                color = theme.textSecondary
                            )
                            Spacer(Modifier.height(4.dp))
                            Button(
                                onClick = onBack,
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = theme.accent,
                                    contentColor = theme.accentFg
                                )
                            ) {
                                Text("Back to Library")
                            }
                        }
                    }
                }
            } else {
                item(key = "kpi_grid") {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            WrappedKpiTile(
                                label = "LISTENING TIME",
                                value = ListeningStatsEngine.formatListeningTime(summary.totalSeconds),
                                subline = "${summary.uniqueTracks} unique tracks",
                                accentValue = true,
                                modifier = Modifier.weight(1f)
                            )
                            WrappedKpiTile(
                                label = "TRACKS PLAYED",
                                value = summary.totalPlays.toString(),
                                subline = "${summary.uniqueArtists} artists",
                                accentValue = false,
                                modifier = Modifier.weight(1f)
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            WrappedKpiTile(
                                label = "CURRENT STREAK",
                                value = "${summary.currentStreakDays}d",
                                subline = "Longest ${summary.longestStreakDays}d",
                                accentValue = false,
                                modifier = Modifier.weight(1f)
                            )
                            WrappedKpiTile(
                                label = "PEAK HOUR",
                                value = ListeningStatsEngine.formatPeakHour(summary.peakHour),
                                subline = "Most active time",
                                accentValue = false,
                                modifier = Modifier.weight(1f)
                            )
                        }
                    }
                }

                item(key = "rhythm_chart") {
                    ListeningRhythmCard(buckets = summary.dailyActivity)
                }

                if (summary.topArtists.isNotEmpty()) {
                    item(key = "top_artists_hdr") {
                        Text(
                            text = "Top Artists",
                            style = MaterialTheme.typography.titleLarge,
                            color = theme.textPrimary
                        )
                    }
                    itemsIndexed(summary.topArtists, key = { idx, a -> "wa_${a.artist}_$idx" }) { idx, artist ->
                        Surface(
                            color = theme.bgCard,
                            border = BorderStroke(1.dp, theme.stroke),
                            shape = RoundedCornerShape(14.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    onOpenArtist(artist.artistId.takeIf { it.isNotBlank() }, artist.artist)
                                }
                        ) {
                            Column(modifier = Modifier.padding(12.dp)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(
                                        text = "${idx + 1}",
                                        style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                                        color = if (idx == 0) theme.accent else theme.textMuted,
                                        modifier = Modifier.width(24.dp)
                                    )
                                    ArtworkImage(
                                        url = artist.image,
                                        contentDescription = artist.artist,
                                        isCircle = true,
                                        modifier = Modifier.size(44.dp)
                                    )
                                    Spacer(Modifier.width(12.dp))
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = artist.artist,
                                            style = MaterialTheme.typography.titleMedium,
                                            color = theme.textPrimary,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                        Text(
                                            text = "${artist.plays} plays · ${artist.sharePct}% of listening",
                                            style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                                            color = theme.textSecondary
                                        )
                                    }
                                    Text(
                                        text = ListeningStatsEngine.formatListeningTime(artist.seconds),
                                        style = MaterialTheme.typography.labelMedium.copy(fontFeatureSettings = "tnum"),
                                        color = theme.accent
                                    )
                                }
                                Spacer(Modifier.height(8.dp))
                                Box(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(4.dp)
                                        .clip(RoundedCornerShape(999.dp))
                                        .background(theme.bgElevated)
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .fillMaxWidth((artist.sharePct / 100f).coerceIn(0.05f, 1f))
                                            .height(4.dp)
                                            .clip(RoundedCornerShape(999.dp))
                                            .background(
                                                Brush.horizontalGradient(listOf(theme.accent, theme.secondary))
                                            )
                                    )
                                }
                            }
                        }
                    }
                }

                if (summary.topTracks.isNotEmpty()) {
                    val playableTopTracks = summary.topTracks.map { t ->
                        Track(
                            id = t.trackId,
                            title = t.title,
                            artist = t.artist,
                            artistId = t.artistId,
                            album = t.album,
                            image = t.image
                        )
                    }
                    item(key = "top_tracks_hdr") {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = "Top Tracks",
                                style = MaterialTheme.typography.titleLarge,
                                color = theme.textPrimary
                            )
                            Surface(
                                onClick = { onPlayTracks(playableTopTracks, 0) },
                                color = theme.accentTint,
                                shape = RoundedCornerShape(999.dp)
                            ) {
                                Row(
                                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 6.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.PlayArrow,
                                        contentDescription = null,
                                        tint = theme.accent,
                                        modifier = Modifier.size(16.dp)
                                    )
                                    Spacer(Modifier.width(4.dp))
                                    Text(
                                        text = "Play Top",
                                        style = MaterialTheme.typography.labelMedium,
                                        color = theme.accent
                                    )
                                }
                            }
                        }
                    }
                    itemsIndexed(summary.topTracks, key = { idx, t -> "wt_${t.trackId}_$idx" }) { idx, track ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .background(theme.bgCard)
                                .border(1.dp, theme.stroke, RoundedCornerShape(12.dp))
                                .clickable { onPlayTracks(playableTopTracks, idx) }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = "${idx + 1}",
                                style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"),
                                color = if (idx == 0) theme.accent else theme.textMuted,
                                modifier = Modifier.width(24.dp)
                            )
                            ArtworkImage(
                                url = track.image,
                                contentDescription = track.title,
                                cornerRadius = 8.dp,
                                modifier = Modifier.size(44.dp)
                            )
                            Spacer(Modifier.width(12.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = track.title,
                                    style = MaterialTheme.typography.titleMedium,
                                    color = theme.textPrimary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                                Text(
                                    text = "${track.artist} · ${track.plays} plays",
                                    style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                                    color = theme.textSecondary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                            Text(
                                text = ListeningStatsEngine.formatListeningTime(track.seconds),
                                style = MaterialTheme.typography.labelMedium.copy(fontFeatureSettings = "tnum"),
                                color = theme.textSecondary
                            )
                        }
                    }
                }
            }

            if (statsData.events.isNotEmpty()) {
                item(key = "reset_stats") {
                    OutlinedButton(
                        onClick = { showResetDialog = true },
                        border = BorderStroke(1.dp, theme.danger.copy(alpha = 0.55f)),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.DeleteOutline,
                            contentDescription = null,
                            tint = theme.danger,
                            modifier = Modifier.size(18.dp)
                        )
                        Spacer(Modifier.width(8.dp))
                        Text("Reset Listening Stats", color = theme.danger)
                    }
                }
            }
        }
    }
}

@Composable
private fun WrappedKpiTile(
    label: String,
    value: String,
    subline: String,
    accentValue: Boolean,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    Surface(
        color = theme.bgCard,
        border = BorderStroke(1.dp, if (accentValue) theme.accent.copy(alpha = 0.45f) else theme.stroke),
        shape = RoundedCornerShape(14.dp),
        modifier = modifier
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                color = theme.textMuted
            )
            Spacer(Modifier.height(6.dp))
            Text(
                text = value,
                style = MaterialTheme.typography.headlineMedium.copy(
                    fontWeight = FontWeight.Bold,
                    fontFeatureSettings = "tnum"
                ),
                color = if (accentValue) theme.accent else theme.textPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Spacer(Modifier.height(2.dp))
            Text(
                text = subline,
                style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                color = theme.textSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun ListeningRhythmCard(buckets: List<DailyActivityBucket>) {
    val theme = LocalPulseTheme.current
    val maxSec = remember(buckets) { buckets.maxOfOrNull { it.seconds }?.coerceAtLeast(1L) ?: 1L }

    Surface(
        color = theme.bgCard,
        border = BorderStroke(1.dp, theme.stroke),
        shape = RoundedCornerShape(16.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "Listening Rhythm",
                    style = MaterialTheme.typography.titleMedium,
                    color = theme.textPrimary
                )
                Text(
                    text = "Peak ${ListeningStatsEngine.formatListeningTime(maxSec)}/day",
                    style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                    color = theme.textMuted
                )
            }
            Spacer(Modifier.height(14.dp))
            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(92.dp)
            ) {
                val count = buckets.size.coerceAtLeast(1)
                val step = size.width / count
                val barW = (step * 0.56f).coerceIn(8f, 34f)
                val activeBrush = Brush.verticalGradient(listOf(theme.secondary, theme.accent))
                val idleColor = theme.stroke

                buckets.forEachIndexed { idx, bucket ->
                    val cx = idx * step + step * 0.5f
                    val frac = (bucket.seconds.toFloat() / maxSec.toFloat()).coerceIn(0f, 1f)
                    val barH = if (bucket.seconds > 0L) (frac * size.height).coerceAtLeast(10f) else 5f
                    val top = size.height - barH
                    if (bucket.seconds > 0L) {
                        drawRoundRect(
                            brush = activeBrush,
                            topLeft = Offset(cx - barW / 2f, top),
                            size = Size(barW, barH),
                            cornerRadius = CornerRadius(barW * 0.35f, barW * 0.35f)
                        )
                    } else {
                        drawRoundRect(
                            color = idleColor,
                            topLeft = Offset(cx - barW / 2f, top),
                            size = Size(barW, barH),
                            cornerRadius = CornerRadius(barW * 0.35f, barW * 0.35f)
                        )
                    }
                }
            }
            Spacer(Modifier.height(6.dp))
            val stepLabel = if (buckets.size > 7) 2 else 1
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                buckets.forEachIndexed { idx, bucket ->
                    val show = idx % stepLabel == 0 || idx == buckets.lastIndex
                    Text(
                        text = if (show) bucket.label else "",
                        style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                        color = theme.textMuted,
                        maxLines = 1
                    )
                }
            }
        }
    }
}
