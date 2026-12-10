package com.pulseplay.android.playback

import kotlin.math.ln
import kotlin.math.roundToInt

data class EqPresetSpec(
    val id: String,
    val label: String,
    val bands: List<Float>
)

object AudioEqualizerEngine {
    const val MIN_BAND_DB = -12f
    const val MAX_BAND_DB = 12f
    const val MIN_AUDIO_BOOST_DB = 0f
    const val MAX_AUDIO_BOOST_DB = 12f
    const val LOUDNESS_NORM_GAIN_MB = 450
    const val MAX_TOTAL_LOUDNESS_MB = 1500

    val EQ_FREQUENCIES_HZ: List<Int> = listOf(32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000)
    val EQ_LABELS: List<String> = listOf("32 Hz", "64 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz")
    val EQ_SHORT_LABELS: List<String> = listOf("32", "64", "125", "250", "500", "1K", "2K", "4K", "8K", "16K")
    val FLAT_BANDS: List<Float> = List(EQ_FREQUENCIES_HZ.size) { 0f }

    val PRESETS: List<EqPresetSpec> = listOf(
        EqPresetSpec("flat", "Flat", listOf(0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f, 0f)),
        EqPresetSpec("bass-boost", "Bass Boost", listOf(6f, 5f, 4f, 2f, 0f, 0f, 1f, 2f, 2.5f, 2f)),
        EqPresetSpec("vocal", "Vocal", listOf(-2f, -1f, 0f, 2f, 4f, 4.5f, 3f, 1.5f, 0f, -1f)),
        EqPresetSpec("electronic", "Electronic", listOf(5f, 4f, 2f, 0f, -1f, 1.5f, 3f, 4f, 4.5f, 3.5f)),
        EqPresetSpec("acoustic", "Acoustic", listOf(2f, 1.5f, 1f, 0.5f, 1.5f, 1.5f, 2f, 2.5f, 2f, 1f)),
        EqPresetSpec("late-night", "Late Night", listOf(-4f, -2.5f, -1f, 1f, 2f, 1.5f, 0f, -1.5f, -3f, -4f))
    )

    private val presetById: Map<String, EqPresetSpec> = PRESETS.associateBy { it.id }

    fun sanitizeEqPreset(raw: String): String {
        val clean = raw.trim().lowercase()
        return if (clean == "custom" || presetById.containsKey(clean)) clean else "flat"
    }

    fun presetBands(presetId: String): List<Float>? = presetById[presetId.trim().lowercase()]?.bands

    fun sanitizeEqBands(bands: List<Float>): List<Float> {
        return List(EQ_FREQUENCIES_HZ.size) { idx ->
            val raw = bands.getOrNull(idx) ?: 0f
            val safe = if (raw.isFinite()) raw.coerceIn(MIN_BAND_DB, MAX_BAND_DB) else 0f
            (safe * 10f).roundToInt() / 10f
        }
    }

    fun sanitizeBassBoostPercent(percent: Int): Int = percent.coerceIn(0, 100)

    fun sanitizeAudioBoostDb(db: Float): Float {
        val safe = if (db.isFinite()) db.coerceIn(MIN_AUDIO_BOOST_DB, MAX_AUDIO_BOOST_DB) else 0f
        return (safe * 2f).roundToInt() / 2f
    }

    fun bassBoostPercentToStrength(percent: Int): Short =
        (sanitizeBassBoostPercent(percent) * 10).coerceIn(0, 1000).toShort()

    fun computeEffectiveLoudnessGainMb(audioBoostDb: Float, loudnessNormEnabled: Boolean): Int {
        val boostMb = (sanitizeAudioBoostDb(audioBoostDb) * 100f).roundToInt()
        val normMb = if (loudnessNormEnabled) LOUDNESS_NORM_GAIN_MB else 0
        return (boostMb + normMb).coerceIn(0, MAX_TOTAL_LOUDNESS_MB)
    }

    fun mapTenBandToHardwareMillibels(
        tenBandDb: List<Float>,
        hardwareCenterFreqHz: List<Int>,
        minLevelMb: Int,
        maxLevelMb: Int
    ): List<Short> {
        val safeBands = sanitizeEqBands(tenBandDb)
        val lo = minOf(minLevelMb, maxLevelMb)
        val hi = maxOf(minLevelMb, maxLevelMb)
        return hardwareCenterFreqHz.map { centerHz ->
            val db = interpolateDbAtFrequency(safeBands, centerHz.coerceAtLeast(1))
            val mb = (db * 100f).roundToInt().coerceIn(lo, hi)
            mb.toShort()
        }
    }

    private fun interpolateDbAtFrequency(tenBandDb: List<Float>, freqHz: Int): Float {
        if (freqHz <= EQ_FREQUENCIES_HZ.first()) return tenBandDb.first()
        if (freqHz >= EQ_FREQUENCIES_HZ.last()) return tenBandDb.last()
        for (i in 0 until EQ_FREQUENCIES_HZ.lastIndex) {
            val f0 = EQ_FREQUENCIES_HZ[i]
            val f1 = EQ_FREQUENCIES_HZ[i + 1]
            if (freqHz in f0..f1) {
                val logF = ln(freqHz.toDouble())
                val log0 = ln(f0.toDouble())
                val log1 = ln(f1.toDouble())
                val t = ((logF - log0) / (log1 - log0)).toFloat().coerceIn(0f, 1f)
                return tenBandDb[i] + (tenBandDb[i + 1] - tenBandDb[i]) * t
            }
        }
        return 0f
    }
}
