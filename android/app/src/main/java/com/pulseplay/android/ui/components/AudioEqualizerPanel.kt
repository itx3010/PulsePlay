package com.pulseplay.android.ui.components

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.pulseplay.android.data.model.AppSettings
import com.pulseplay.android.playback.AudioEqualizerEngine
import com.pulseplay.android.ui.theme.LocalPulseTheme
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToInt

internal fun hasActiveAudioEffects(settings: AppSettings): Boolean =
    settings.eqEnabled ||
        settings.bassBoostPercent > 0 ||
        settings.audioBoostDb > 0f

internal fun formatSignedDb(db: Float): String {
    val clean = if (abs(db) < 0.05f) 0f else db
    return if (clean > 0f) {
        String.format(Locale.US, "+%.1f dB", clean)
    } else {
        String.format(Locale.US, "%.1f dB", clean)
    }
}

internal fun formatCompactBandDb(db: Float): String {
    val rounded = (db * 2f).roundToInt() / 2f
    if (abs(rounded) < 0.05f) return "0"
    val isWhole = abs(rounded - rounded.roundToInt()) < 0.05f
    return if (isWhole) {
        val whole = rounded.roundToInt()
        if (whole > 0) "+$whole" else "$whole"
    } else {
        if (rounded > 0f) String.format(Locale.US, "+%.1f", rounded) else String.format(Locale.US, "%.1f", rounded)
    }
}

internal fun audioEffectsSummaryLabel(settings: AppSettings): String {
    val parts = mutableListOf<String>()
    if (settings.eqEnabled) {
        val presetName = AudioEqualizerEngine.PRESETS
            .firstOrNull { it.id == settings.eqPreset }
            ?.label
            ?: "Custom"
        parts.add(presetName)
    }
    if (settings.audioBoostDb > 0f) {
        parts.add("Boost ${formatSignedDb(settings.audioBoostDb)}")
    }
    if (settings.bassBoostPercent > 0) {
        parts.add("Bass ${settings.bassBoostPercent}%")
    }
    return if (parts.isEmpty()) "Off · Flat" else parts.joinToString(" · ")
}

internal fun verticalOffsetToBandDb(yPx: Float, heightPx: Float): Float {
    if (heightPx <= 0f) return 0f
    val clampedFraction = (1f - (yPx / heightPx)).coerceIn(0f, 1f)
    val rawDb = AudioEqualizerEngine.MIN_BAND_DB +
        clampedFraction * (AudioEqualizerEngine.MAX_BAND_DB - AudioEqualizerEngine.MIN_BAND_DB)
    return (rawDb * 2f).roundToInt() / 2f
}

@Composable
fun AudioEqualizerStudioPanel(
    settings: AppSettings,
    accentColor: Color,
    onToggleEq: (Boolean) -> Unit,
    onSelectPreset: (String) -> Unit,
    onSetBand: (Int, Float) -> Unit,
    onSetBassBoost: (Int) -> Unit,
    onSetAudioBoost: (Float) -> Unit,
    onReset: () -> Unit,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    val bands = remember(settings.eqBands) { AudioEqualizerEngine.sanitizeEqBands(settings.eqBands) }
    val isActive = hasActiveAudioEffects(settings)

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(theme.bgCard)
            .border(1.dp, theme.stroke, RoundedCornerShape(18.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Equalizer & Boost",
                    style = MaterialTheme.typography.titleMedium,
                    color = theme.textPrimary
                )
                Text(
                    text = audioEffectsSummaryLabel(settings),
                    style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                    color = if (isActive) accentColor else theme.textMuted
                )
            }
            if (isActive || settings.eqPreset != "flat") {
                TextButton(
                    onClick = onReset,
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp)
                ) {
                    Icon(
                        imageVector = Icons.Rounded.RestartAlt,
                        contentDescription = "Reset equalizer and boost",
                        tint = theme.textSecondary,
                        modifier = Modifier.size(16.dp)
                    )
                    Spacer(Modifier.width(4.dp))
                    Text("Reset", style = MaterialTheme.typography.labelMedium, color = theme.textSecondary)
                }
            }
            Switch(
                checked = settings.eqEnabled,
                onCheckedChange = onToggleEq,
                colors = SwitchDefaults.colors(
                    checkedThumbColor = theme.accentFg,
                    checkedTrackColor = accentColor
                )
            )
        }

        EqPresetChipRow(
            selectedPreset = settings.eqPreset,
            eqEnabled = settings.eqEnabled,
            accentColor = accentColor,
            onSelectPreset = onSelectPreset
        )

        TenBandEqualizerDeck(
            bands = bands,
            eqEnabled = settings.eqEnabled,
            accentColor = accentColor,
            onSetBand = onSetBand,
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
        )

        AudioBoostSliderRow(
            title = "Audio Boost",
            valueText = formatSignedDb(settings.audioBoostDb),
            isHighlighted = settings.audioBoostDb > 0f,
            value = settings.audioBoostDb,
            valueRange = AudioEqualizerEngine.MIN_AUDIO_BOOST_DB..AudioEqualizerEngine.MAX_AUDIO_BOOST_DB,
            accentColor = accentColor,
            onValueChange = { raw ->
                val snapped = AudioEqualizerEngine.sanitizeAudioBoostDb(raw)
                if (snapped != settings.audioBoostDb) onSetAudioBoost(snapped)
            }
        )

        AudioBoostSliderRow(
            title = "Bass Boost",
            valueText = "${settings.bassBoostPercent}%",
            isHighlighted = settings.bassBoostPercent > 0,
            value = settings.bassBoostPercent.toFloat(),
            valueRange = 0f..100f,
            accentColor = accentColor,
            onValueChange = { raw ->
                val snapped = AudioEqualizerEngine.sanitizeBassBoostPercent((raw / 5f).roundToInt() * 5)
                if (snapped != settings.bassBoostPercent) onSetBassBoost(snapped)
            }
        )
    }
}

@Composable
fun EqualizerDetailScreen(
    settings: AppSettings,
    onBack: () -> Unit,
    onToggleEq: (Boolean) -> Unit,
    onSelectPreset: (String) -> Unit,
    onSetBand: (Int, Float) -> Unit,
    onSetBassBoost: (Int) -> Unit,
    onSetAudioBoost: (Float) -> Unit,
    onReset: () -> Unit
) {
    val theme = LocalPulseTheme.current
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically
        ) {
            IconButton(onClick = onBack) {
                Icon(
                    imageVector = Icons.AutoMirrored.Rounded.ArrowBack,
                    contentDescription = "Back",
                    tint = theme.textPrimary
                )
            }
            Spacer(Modifier.width(4.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "10-Band Equalizer",
                    style = MaterialTheme.typography.headlineMedium,
                    color = theme.textPrimary
                )
                Text(
                    text = "Hardware EQ, Bass Boost & Loudness Enhancer",
                    style = MaterialTheme.typography.bodySmall,
                    color = theme.textMuted
                )
            }
        }

        AudioEqualizerStudioPanel(
            settings = settings,
            accentColor = theme.accent,
            onToggleEq = onToggleEq,
            onSelectPreset = onSelectPreset,
            onSetBand = onSetBand,
            onSetBassBoost = onSetBassBoost,
            onSetAudioBoost = onSetAudioBoost,
            onReset = onReset,
            modifier = Modifier.weight(1f)
        )
    }
}

@Composable
fun EqPresetChipRow(
    selectedPreset: String,
    eqEnabled: Boolean,
    accentColor: Color,
    onSelectPreset: (String) -> Unit
) {
    val theme = LocalPulseTheme.current
    LazyRow(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        items(AudioEqualizerEngine.PRESETS, key = { it.id }) { preset ->
            val selected = eqEnabled && selectedPreset == preset.id
            Surface(
                onClick = { onSelectPreset(preset.id) },
                shape = RoundedCornerShape(999.dp),
                color = if (selected) accentColor else theme.bgElevated,
                border = BorderStroke(1.dp, if (selected) accentColor else theme.stroke)
            ) {
                Text(
                    text = preset.label,
                    style = MaterialTheme.typography.labelMedium,
                    color = if (selected) theme.accentFg else theme.textSecondary,
                    modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp)
                )
            }
        }
        if (eqEnabled && selectedPreset == "custom") {
            item(key = "custom") {
                Surface(
                    shape = RoundedCornerShape(999.dp),
                    color = accentColor,
                    border = BorderStroke(1.dp, accentColor)
                ) {
                    Text(
                        text = "Custom",
                        style = MaterialTheme.typography.labelMedium,
                        color = theme.accentFg,
                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp)
                    )
                }
            }
        }
    }
}

@Composable
fun AudioBoostSliderRow(
    title: String,
    valueText: String,
    isHighlighted: Boolean,
    value: Float,
    valueRange: ClosedFloatingPointRange<Float>,
    accentColor: Color,
    onValueChange: (Float) -> Unit
) {
    val theme = LocalPulseTheme.current
    Column(modifier = Modifier.fillMaxWidth()) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.labelLarge,
                color = theme.textPrimary
            )
            Text(
                text = valueText,
                style = MaterialTheme.typography.labelLarge.copy(fontFeatureSettings = "tnum"),
                color = if (isHighlighted) accentColor else theme.textMuted
            )
        }
        Slider(
            value = value,
            onValueChange = onValueChange,
            valueRange = valueRange,
            colors = SliderDefaults.colors(
                thumbColor = if (isHighlighted) accentColor else theme.textSecondary,
                activeTrackColor = if (isHighlighted) accentColor else theme.strokeStrong,
                inactiveTrackColor = theme.bgElevated
            ),
            modifier = Modifier
                .fillMaxWidth()
                .height(34.dp)
        )
    }
}

@Composable
fun TenBandEqualizerDeck(
    bands: List<Float>,
    eqEnabled: Boolean,
    accentColor: Color,
    onSetBand: (Int, Float) -> Unit,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    var activeBandIndex by remember { mutableStateOf<Int?>(null) }

    Box(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(theme.bgElevated.copy(alpha = 0.72f))
            .border(1.dp, theme.stroke, RoundedCornerShape(14.dp))
            .padding(horizontal = 8.dp, vertical = 10.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxSize(),
            horizontalArrangement = Arrangement.spacedBy(2.dp)
        ) {
            AudioEqualizerEngine.EQ_SHORT_LABELS.forEachIndexed { idx, freqLabel ->
                val gainDb = bands.getOrElse(idx) { 0f }
                val isDragging = activeBandIndex == idx
                val bandActive = eqEnabled && (abs(gainDb) >= 0.1f || isDragging)
                var trackHeightPx by remember { mutableIntStateOf(0) }

                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                    horizontalAlignment = Alignment.CenterHorizontally
                ) {
                    Text(
                        text = formatCompactBandDb(gainDb),
                        style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                        color = if (bandActive) accentColor else theme.textMuted,
                        maxLines = 1,
                        textAlign = TextAlign.Center
                    )
                    Spacer(Modifier.height(4.dp))
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth()
                            .onSizeChanged { trackHeightPx = it.height }
                            .pointerInput(idx, trackHeightPx) {
                                detectTapGestures { offset ->
                                    if (trackHeightPx > 0) {
                                        val nextDb = verticalOffsetToBandDb(offset.y, trackHeightPx.toFloat())
                                        onSetBand(idx, nextDb)
                                    }
                                }
                            }
                            .pointerInput(idx, trackHeightPx) {
                                detectVerticalDragGestures(
                                    onDragStart = { offset ->
                                        activeBandIndex = idx
                                        if (trackHeightPx > 0) {
                                            val nextDb = verticalOffsetToBandDb(offset.y, trackHeightPx.toFloat())
                                            onSetBand(idx, nextDb)
                                        }
                                    },
                                    onDragEnd = { activeBandIndex = null },
                                    onDragCancel = { activeBandIndex = null }
                                ) { change, _ ->
                                    change.consume()
                                    if (trackHeightPx > 0) {
                                        val nextDb = verticalOffsetToBandDb(change.position.y, trackHeightPx.toFloat())
                                        onSetBand(idx, nextDb)
                                    }
                                }
                            }
                    ) {
                        Canvas(modifier = Modifier.fillMaxSize()) {
                            val centerX = size.width / 2f
                            val midY = size.height / 2f
                            val trackWidth = 4.dp.toPx()
                            val normalized = ((gainDb - AudioEqualizerEngine.MIN_BAND_DB) /
                                (AudioEqualizerEngine.MAX_BAND_DB - AudioEqualizerEngine.MIN_BAND_DB))
                                .coerceIn(0f, 1f)
                            val thumbY = (1f - normalized) * size.height

                            drawRoundRect(
                                color = theme.stroke,
                                topLeft = Offset(centerX - trackWidth / 2f, 0f),
                                size = Size(trackWidth, size.height),
                                cornerRadius = CornerRadius(trackWidth, trackWidth)
                            )

                            drawLine(
                                color = theme.strokeStrong,
                                start = Offset(centerX - 6.dp.toPx(), midY),
                                end = Offset(centerX + 6.dp.toPx(), midY),
                                strokeWidth = 1.dp.toPx()
                            )

                            val fillTop = minOf(midY, thumbY)
                            val fillHeight = abs(thumbY - midY)
                            val activeBarColor = if (eqEnabled) accentColor else theme.textMuted.copy(alpha = 0.55f)
                            if (fillHeight > 1f) {
                                drawRoundRect(
                                    color = activeBarColor,
                                    topLeft = Offset(centerX - trackWidth / 2f, fillTop),
                                    size = Size(trackWidth, fillHeight),
                                    cornerRadius = CornerRadius(trackWidth, trackWidth)
                                )
                            }

                            drawCircle(
                                color = if (bandActive) accentColor else theme.textSecondary,
                                radius = if (isDragging) 6.5.dp.toPx() else 5.dp.toPx(),
                                center = Offset(centerX, thumbY.coerceIn(5.dp.toPx(), size.height - 5.dp.toPx()))
                            )
                        }
                    }
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = freqLabel,
                        style = MaterialTheme.typography.labelSmall.copy(fontFeatureSettings = "tnum"),
                        color = if (isDragging) theme.textPrimary else theme.textMuted,
                        maxLines = 1,
                        textAlign = TextAlign.Center
                    )
                }
            }
        }
    }
}

@Composable
fun MiniEqualizerCurvePreview(
    bands: List<Float>,
    eqEnabled: Boolean,
    accentColor: Color,
    modifier: Modifier = Modifier
) {
    val theme = LocalPulseTheme.current
    val safeBands = remember(bands) { AudioEqualizerEngine.sanitizeEqBands(bands) }
    Canvas(
        modifier = modifier
            .fillMaxWidth()
            .height(46.dp)
            .clip(RoundedCornerShape(10.dp))
            .background(theme.bgElevated.copy(alpha = 0.65f))
            .border(1.dp, theme.stroke, RoundedCornerShape(10.dp))
    ) {
        val midY = size.height / 2f
        drawLine(
            color = theme.stroke,
            start = Offset(0f, midY),
            end = Offset(size.width, midY),
            strokeWidth = 1.dp.toPx()
        )
        if (safeBands.size < 2) return@Canvas
        val padX = 12.dp.toPx()
        val padY = 8.dp.toPx()
        val usableW = (size.width - padX * 2f).coerceAtLeast(1f)
        val usableH = (size.height - padY * 2f).coerceAtLeast(1f)
        val path = Path()
        safeBands.forEachIndexed { idx, db ->
            val x = padX + (idx.toFloat() / safeBands.lastIndex.toFloat()) * usableW
            val norm = ((db - AudioEqualizerEngine.MIN_BAND_DB) /
                (AudioEqualizerEngine.MAX_BAND_DB - AudioEqualizerEngine.MIN_BAND_DB))
                .coerceIn(0f, 1f)
            val y = padY + (1f - norm) * usableH
            if (idx == 0) path.moveTo(x, y) else path.lineTo(x, y)
        }
        val strokeColor = if (eqEnabled) accentColor else theme.textMuted
        drawPath(
            path = path,
            color = strokeColor,
            style = Stroke(width = 2.2.dp.toPx(), cap = StrokeCap.Round)
        )
        safeBands.forEachIndexed { idx, db ->
            val x = padX + (idx.toFloat() / safeBands.lastIndex.toFloat()) * usableW
            val norm = ((db - AudioEqualizerEngine.MIN_BAND_DB) /
                (AudioEqualizerEngine.MAX_BAND_DB - AudioEqualizerEngine.MIN_BAND_DB))
                .coerceIn(0f, 1f)
            val y = padY + (1f - norm) * usableH
            drawCircle(color = strokeColor, radius = 2.5.dp.toPx(), center = Offset(x, y))
        }
    }
}

@Composable
fun EqualizerQuickEntryCard(
    settings: AppSettings,
    onToggleEq: (Boolean) -> Unit,
    onSelectPreset: (String) -> Unit,
    onSetBassBoost: (Int) -> Unit,
    onSetAudioBoost: (Float) -> Unit,
    onReset: () -> Unit,
    onOpenFullEqualizer: () -> Unit
) {
    val active = LocalPulseTheme.current
    val hasEffects = hasActiveAudioEffects(settings)

    Surface(
        color = active.bgCard,
        border = BorderStroke(1.dp, active.stroke),
        shape = RoundedCornerShape(14.dp),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.weight(1f)
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Tune,
                        contentDescription = null,
                        tint = if (hasEffects) active.accent else active.textSecondary,
                        modifier = Modifier.size(18.dp)
                    )
                    Spacer(Modifier.width(8.dp))
                    Column {
                        Text(
                            text = "Equalizer & Audio Boost",
                            style = MaterialTheme.typography.titleMedium,
                            color = active.textPrimary
                        )
                        Text(
                            text = audioEffectsSummaryLabel(settings),
                            style = MaterialTheme.typography.bodySmall.copy(fontFeatureSettings = "tnum"),
                            color = if (hasEffects) active.accent else active.textMuted
                        )
                    }
                }
                Switch(
                    checked = settings.eqEnabled,
                    onCheckedChange = onToggleEq,
                    colors = SwitchDefaults.colors(
                        checkedThumbColor = active.accentFg,
                        checkedTrackColor = active.accent
                    )
                )
            }

            MiniEqualizerCurvePreview(
                bands = settings.eqBands,
                eqEnabled = settings.eqEnabled,
                accentColor = active.accent,
                modifier = Modifier.clickable(onClick = onOpenFullEqualizer)
            )

            EqPresetChipRow(
                selectedPreset = settings.eqPreset,
                eqEnabled = settings.eqEnabled,
                accentColor = active.accent,
                onSelectPreset = onSelectPreset
            )

            AudioBoostSliderRow(
                title = "Audio Boost",
                valueText = formatSignedDb(settings.audioBoostDb),
                isHighlighted = settings.audioBoostDb > 0f,
                value = settings.audioBoostDb,
                valueRange = AudioEqualizerEngine.MIN_AUDIO_BOOST_DB..AudioEqualizerEngine.MAX_AUDIO_BOOST_DB,
                accentColor = active.accent,
                onValueChange = { raw ->
                    val snapped = AudioEqualizerEngine.sanitizeAudioBoostDb(raw)
                    if (snapped != settings.audioBoostDb) onSetAudioBoost(snapped)
                }
            )

            AudioBoostSliderRow(
                title = "Bass Boost",
                valueText = "${settings.bassBoostPercent}%",
                isHighlighted = settings.bassBoostPercent > 0,
                value = settings.bassBoostPercent.toFloat(),
                valueRange = 0f..100f,
                accentColor = active.accent,
                onValueChange = { raw ->
                    val snapped = AudioEqualizerEngine.sanitizeBassBoostPercent((raw / 5f).roundToInt() * 5)
                    if (snapped != settings.bassBoostPercent) onSetBassBoost(snapped)
                }
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Surface(
                    onClick = onOpenFullEqualizer,
                    shape = RoundedCornerShape(999.dp),
                    color = active.bgElevated,
                    border = BorderStroke(1.dp, active.strokeStrong)
                ) {
                    Row(
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Tune,
                            contentDescription = null,
                            tint = active.accent,
                            modifier = Modifier.size(16.dp)
                        )
                        Spacer(Modifier.width(6.dp))
                        Text(
                            text = "Customize 10-Band EQ",
                            style = MaterialTheme.typography.labelLarge,
                            color = active.textPrimary
                        )
                    }
                }

                if (hasEffects || settings.eqPreset != "flat") {
                    TextButton(onClick = onReset) {
                        Text(
                            text = "Reset",
                            style = MaterialTheme.typography.labelLarge,
                            color = active.textSecondary
                        )
                    }
                }
            }
        }
    }
}
