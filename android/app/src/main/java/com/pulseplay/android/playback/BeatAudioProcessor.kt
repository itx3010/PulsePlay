package com.pulseplay.android.playback

import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.common.util.UnstableApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.nio.ByteBuffer
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.ln
import kotlin.math.sin

data class BeatTelemetry(
    val energy: Float = 0f,
    val beatScale: Float = 1f,
    val beatHitCount: Long = 0L,
    val spectrum: List<Float> = List(48) { 0f }
)

object PulseAudioTelemetry {
    private val _state = MutableStateFlow(BeatTelemetry())
    val state: StateFlow<BeatTelemetry> = _state.asStateFlow()

    internal fun publish(telemetry: BeatTelemetry) {
        _state.value = telemetry
    }

    fun decayToIdle() {
        val current = _state.value
        if (current.energy < 0.005f && current.spectrum.all { it < 0.005f }) return
        val nextEnergy = (current.energy * 0.84f).let { if (it < 0.004f) 0f else it }
        _state.value = current.copy(
            energy = nextEnergy,
            beatScale = 1f + nextEnergy * 0.032f,
            spectrum = current.spectrum.map { (it * 0.80f).let { v -> if (v < 0.004f) 0f else v } }
        )
    }
}

/**
 * Custom Media3 AudioProcessor that intercepts decoded 16-bit PCM frames with zero extra
 * Android permissions (no RECORD_AUDIO needed) and computes real-time bass energy, beat hits,
 * and a 48-bar frequency spectrum matching PulsePlay's desktop Web Audio analyser.
 */
@UnstableApi
class BeatAudioProcessor : BaseAudioProcessor() {

    private val fftSize = 256
    private val ring = FloatArray(fftSize)
    private var ringPos = 0
    private val re = FloatArray(fftSize)
    private val im = FloatArray(fftSize)
    private val hann = FloatArray(fftSize) { i ->
        (0.5 * (1.0 - cos(2.0 * PI * i / (fftSize - 1)))).toFloat()
    }
    private val smoothedBands = FloatArray(48)

    private var smoothedEnergy = 0f
    private var prevBass = 0f
    private var lastEmitNs = 0L
    private var lastBeatHitMs = 0L
    private var beatHitCount = 0L

    override fun onConfigure(inputAudioFormat: AudioProcessor.AudioFormat): AudioProcessor.AudioFormat {
        if (inputAudioFormat.encoding != C.ENCODING_PCM_16BIT) {
            return AudioProcessor.AudioFormat.NOT_SET
        }
        return inputAudioFormat
    }

    override fun queueInput(inputBuffer: ByteBuffer) {
        val remaining = inputBuffer.remaining()
        if (remaining <= 0) return

        val channels = inputAudioFormat.channelCount.coerceAtLeast(1)
        val frameBytes = channels * 2
        val startPos = inputBuffer.position()

        // Tap PCM samples for FFT without mutating the audio stream
        var offset = startPos
        val limit = inputBuffer.limit()
        while (offset + frameBytes <= limit) {
            var sum = 0f
            for (ch in 0 until channels) {
                val sample = inputBuffer.getShort(offset + ch * 2).toInt()
                sum += sample / 32768f
            }
            ring[ringPos] = sum / channels
            ringPos = (ringPos + 1) and (fftSize - 1)
            offset += frameBytes
        }

        // Throttle FFT updates to ~30fps (~33ms) for smooth visuals and minimal CPU
        val nowNs = System.nanoTime()
        if (nowNs - lastEmitNs >= 33_000_000L) {
            lastEmitNs = nowNs
            analyzeAndPublish()
        }

        // Copy audio buffer straight through untouched
        val out = replaceOutputBuffer(remaining)
        out.put(inputBuffer)
        out.flip()
    }

    override fun onReset() {
        ring.fill(0f)
        smoothedBands.fill(0f)
        smoothedEnergy = 0f
        prevBass = 0f
        PulseAudioTelemetry.publish(BeatTelemetry())
    }

    private fun analyzeAndPublish() {
        // Unwrap circular ring buffer with Hann window
        for (i in 0 until fftSize) {
            val idx = (ringPos + i) and (fftSize - 1)
            re[i] = ring[idx] * hann[i]
            im[i] = 0f
        }

        fftInPlace(re, im)

        // Compute normalized magnitudes for bins 1..48 (matching desktop freqData[1..=48])
        var bassAccum = 0f
        val bands = ArrayList<Float>(48)
        for (bin in 1..48) {
            val mag = hypot(re[bin].toDouble(), im[bin].toDouble()).toFloat() / (fftSize / 4f)
            val norm = (ln(1f + mag * 14f) / 2.6f).coerceIn(0f, 1f)
            val smoothed = smoothedBands[bin - 1] * 0.62f + norm * 0.38f
            smoothedBands[bin - 1] = smoothed
            bands.add(smoothed)
            if (bin <= 7) bassAccum += smoothed
        }

        val bass = (bassAccum / 7f).coerceIn(0f, 1f)
        smoothedEnergy = (smoothedEnergy * 0.72f + bass * 0.28f).coerceIn(0f, 1f)

        val nowMs = System.currentTimeMillis()
        if (bass > 0.56f && (bass - prevBass) > 0.075f && (nowMs - lastBeatHitMs) >= 230L) {
            lastBeatHitMs = nowMs
            beatHitCount++
        }
        prevBass = bass

        PulseAudioTelemetry.publish(
            BeatTelemetry(
                energy = smoothedEnergy,
                beatScale = 1f + smoothedEnergy * 0.032f,
                beatHitCount = beatHitCount,
                spectrum = bands
            )
        )
    }

    private fun fftInPlace(real: FloatArray, imag: FloatArray) {
        val n = real.size
        var j = 0
        for (i in 1 until n) {
            var bit = n shr 1
            while (j and bit != 0) {
                j = j xor bit
                bit = bit shr 1
            }
            j = j xor bit
            if (i < j) {
                val tr = real[i]; real[i] = real[j]; real[j] = tr
                val ti = imag[i]; imag[i] = imag[j]; imag[j] = ti
            }
        }
        var len = 2
        while (len <= n) {
            val ang = -2.0 * PI / len
            val wLenRe = cos(ang).toFloat()
            val wLenIm = sin(ang).toFloat()
            var i = 0
            while (i < n) {
                var wRe = 1f
                var wIm = 0f
                val half = len shr 1
                for (k in 0 until half) {
                    val uRe = real[i + k]
                    val uIm = imag[i + k]
                    val vRe = real[i + k + half] * wRe - imag[i + k + half] * wIm
                    val vIm = real[i + k + half] * wIm + imag[i + k + half] * wRe
                    real[i + k] = uRe + vRe
                    imag[i + k] = uIm + vIm
                    real[i + k + half] = uRe - vRe
                    imag[i + k + half] = uIm - vIm
                    val nextRe = wRe * wLenRe - wIm * wLenIm
                    wIm = wRe * wLenIm + wIm * wLenRe
                    wRe = nextRe
                }
                i += len
            }
            len = len shl 1
        }
    }
}
