package com.pulseplay.android.ui.screens

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.CleaningServices
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.pulseplay.android.data.model.AppSettings
import com.pulseplay.android.ui.theme.LocalPulseTheme
import com.pulseplay.android.ui.theme.PulseThemeSpec
import com.pulseplay.android.ui.theme.PulseThemes

@Composable
fun ThemesSettingsScreen(
    settings: AppSettings,
    cacheStats: Pair<Int, Int>,
    onSelectTheme: (String) -> Unit,
    onToggleLiveMotion: (Boolean) -> Unit,
    onClearAudioCache: () -> Unit,
    bottomPadding: PaddingValues = PaddingValues(bottom = 12.dp)
) {
    val active = LocalPulseTheme.current

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(
            start = 16.dp, end = 16.dp, top = 10.dp,
            bottom = bottomPadding.calculateBottomPadding() + 24.dp
        ),
        verticalArrangement = Arrangement.spacedBy(16.dp)
    ) {
        item(key = "hdr") {
            Column {
                Text("Themes & Studio", style = MaterialTheme.typography.headlineLarge, color = active.textPrimary)
                Spacer(Modifier.height(2.dp))
                Text(
                    "6 beat-reactive animated live themes + 6 static dark palettes",
                    style = MaterialTheme.typography.bodySmall,
                    color = active.textMuted
                )
            }
        }

        // Live Motion Toggle Card
        item(key = "motion_toggle") {
            Surface(
                color = active.bgCard,
                border = BorderStroke(1.dp, active.stroke),
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("Live Backdrop Animation", style = MaterialTheme.typography.titleMedium, color = active.textPrimary)
                        Text(
                            "Pauses automatically in background for 0% idle battery drain.",
                            style = MaterialTheme.typography.bodySmall,
                            color = active.textSecondary
                        )
                    }
                    Spacer(Modifier.width(12.dp))
                    Switch(
                        checked = settings.liveMotionEnabled,
                        onCheckedChange = onToggleLiveMotion,
                        colors = SwitchDefaults.colors(
                            checkedThumbColor = active.accentFg,
                            checkedTrackColor = active.accent
                        )
                    )
                }
            }
        }

        // 6 Animated Live Themes
        item(key = "live_hdr") {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Rounded.AutoAwesome, contentDescription = null, tint = active.accent, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(6.dp))
                Text("Animated Live Themes (6)", style = MaterialTheme.typography.titleLarge, color = active.textPrimary)
            }
        }

        item(key = "live_grid") {
            ThemeGrid(
                themes = PulseThemes.liveThemes,
                selectedId = settings.themeId,
                onSelect = onSelectTheme
            )
        }

        // 6 Static Themes
        item(key = "static_hdr") {
            Text("Static Dark Themes (6)", style = MaterialTheme.typography.titleLarge, color = active.textPrimary)
        }

        item(key = "static_grid") {
            ThemeGrid(
                themes = PulseThemes.staticThemes,
                selectedId = settings.themeId,
                onSelect = onSelectTheme
            )
        }

        // Audio Engine & Cache Info
        item(key = "engine_card") {
            Surface(
                color = active.bgCard,
                border = BorderStroke(1.dp, active.stroke),
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier.fillMaxWidth()
            ) {
                Column(modifier = Modifier.padding(14.dp)) {
                    Text("Standalone Audio Engine", style = MaterialTheme.typography.titleMedium, color = active.textPrimary)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "On-device NewPipeExtractor + Media3 ExoPlayer foreground playback. Zero PC required.",
                        style = MaterialTheme.typography.bodySmall,
                        color = active.textSecondary
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "Cached track mappings: ${cacheStats.first} · Active stream URLs: ${cacheStats.second}",
                        style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                        color = active.textMuted
                    )
                    Spacer(Modifier.height(10.dp))
                    OutlinedButton(
                        onClick = onClearAudioCache,
                        border = BorderStroke(1.dp, active.strokeStrong)
                    ) {
                        Icon(Icons.Rounded.CleaningServices, contentDescription = null, tint = active.textPrimary, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Clear Stream Cache", color = active.textPrimary)
                    }
                }
            }
        }
    }
}

@Composable
private fun ThemeGrid(
    themes: List<PulseThemeSpec>,
    selectedId: String,
    onSelect: (String) -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        themes.chunked(2).forEach { rowItems ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                rowItems.forEach { spec ->
                    ThemePreviewCard(
                        spec = spec,
                        selected = spec.id == selectedId,
                        onClick = { onSelect(spec.id) },
                        modifier = Modifier.weight(1f)
                    )
                }
                if (rowItems.size == 1) {
                    Spacer(Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun ThemePreviewCard(
    spec: PulseThemeSpec,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val active = LocalPulseTheme.current
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(spec.bgOuter)
            .border(
                width = if (selected) 2.dp else 1.dp,
                color = if (selected) spec.accent else active.stroke,
                shape = RoundedCornerShape(14.dp)
            )
            .clickable(onClick = onClick)
            .padding(11.dp)
    ) {
        // Palette preview strip
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(42.dp)
                .clip(RoundedCornerShape(9.dp))
                .background(
                    Brush.horizontalGradient(
                        listOf(spec.bgOuter, spec.accent.copy(alpha = 0.55f), spec.secondary.copy(alpha = 0.45f))
                    )
                )
                .padding(8.dp)
        ) {
            Row(
                modifier = Modifier.align(Alignment.CenterStart),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Box(Modifier.size(16.dp).clip(CircleShape).background(spec.accent))
                Box(Modifier.size(12.dp).clip(CircleShape).background(spec.secondary))
            }
            if (selected) {
                Icon(
                    imageVector = Icons.Rounded.CheckCircle,
                    contentDescription = "Selected",
                    tint = spec.accent,
                    modifier = Modifier.size(18.dp).align(Alignment.TopEnd)
                )
            } else if (spec.isLive) {
                Surface(
                    color = spec.accent.copy(alpha = 0.25f),
                    shape = RoundedCornerShape(999.dp),
                    modifier = Modifier.align(Alignment.TopEnd)
                ) {
                    Text(
                        text = "LIVE",
                        style = MaterialTheme.typography.labelSmall,
                        color = spec.textPrimary,
                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 1.dp)
                    )
                }
            }
        }

        Spacer(Modifier.height(8.dp))
        Text(
            text = spec.name,
            style = MaterialTheme.typography.titleMedium,
            color = spec.textPrimary,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = spec.tagline,
            style = MaterialTheme.typography.bodySmall,
            color = spec.textSecondary,
            maxLines = 2,
            minLines = 2,
            overflow = TextOverflow.Ellipsis
        )
    }
}
