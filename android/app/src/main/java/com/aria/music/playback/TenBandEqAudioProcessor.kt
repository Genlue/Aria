package com.aria.music.playback

import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor.AudioFormat
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.common.util.UnstableApi
import java.nio.ByteBuffer
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * 10-band parametric/shelving biquad IIR equalizer AudioProcessor for ExoPlayer.
 * Works directly inside DefaultAudioSink PCM pipeline so it functions reliably
 * across all Android devices, speakers, and Bluetooth outputs regardless of OEM AudioEffect support.
 */
@OptIn(UnstableApi::class)
class TenBandEqAudioProcessor : BaseAudioProcessor() {

    companion object {
        val BAND_FREQUENCIES = doubleArrayOf(
            32.0, 64.0, 125.0, 250.0, 500.0,
            1000.0, 2000.0, 4000.0, 8000.0, 16000.0
        )
        const val BAND_COUNT = 10
        private const val Q_FACTOR = 1.4
        private const val MAX_GAIN_DB = 12.0
    }

    private val lock = Any()
    private val bandGainsDb = DoubleArray(BAND_COUNT) { 0.0 }
    @Volatile
    private var bypass = true

    // Coefficients per band: [b0, b1, b2, a1, a2]
    private var coeffs = Array(BAND_COUNT) { doubleArrayOf(1.0, 0.0, 0.0, 0.0, 0.0) }
    // State per band per channel: [z1, z2] (Direct Form II Transposed)
    private var states = Array(BAND_COUNT) { Array(2) { DoubleArray(2) } }

    fun setBandGains(gainsDb: DoubleArray) {
        synchronized(lock) {
            var anyNonZero = false
            for (i in 0 until BAND_COUNT) {
                val g = if (i < gainsDb.size) gainsDb[i].coerceIn(-MAX_GAIN_DB, MAX_GAIN_DB) else 0.0
                bandGainsDb[i] = g
                if (kotlin.math.abs(g) > 0.05) {
                    anyNonZero = true
                }
            }
            bypass = !anyNonZero
            recomputeCoefficientsLocked(inputAudioFormat.sampleRate.takeIf { it > 0 } ?: 44100)
        }
    }

    override fun onConfigure(inputAudioFormat: AudioFormat): AudioFormat {
        if (inputAudioFormat.encoding != C.ENCODING_PCM_16BIT &&
            inputAudioFormat.encoding != C.ENCODING_PCM_FLOAT
        ) {
            return AudioFormat.NOT_SET
        }
        synchronized(lock) {
            val ch = inputAudioFormat.channelCount.coerceAtLeast(1)
            states = Array(BAND_COUNT) { Array(ch) { DoubleArray(2) } }
            recomputeCoefficientsLocked(inputAudioFormat.sampleRate.coerceAtLeast(8000))
        }
        return inputAudioFormat
    }

    override fun onFlush() {
        synchronized(lock) {
            for (b in 0 until BAND_COUNT) {
                for (c in states[b].indices) {
                    states[b][c][0] = 0.0
                    states[b][c][1] = 0.0
                }
            }
        }
    }

    override fun onReset() {
        onFlush()
    }

    override fun queueInput(inputBuffer: ByteBuffer) {
        val remaining = inputBuffer.remaining()
        if (remaining == 0) return

        if (bypass) {
            val out = replaceOutputBuffer(remaining)
            out.put(inputBuffer)
            out.flip()
            return
        }

        val channels = inputAudioFormat.channelCount.coerceAtLeast(1)
        val encoding = inputAudioFormat.encoding
        val out = replaceOutputBuffer(remaining)

        synchronized(lock) {
            val localCoeffs = coeffs
            val localStates = states
            val numBands = BAND_COUNT

            if (encoding == C.ENCODING_PCM_16BIT) {
                val frameCount = remaining / (2 * channels)
                for (f in 0 until frameCount) {
                    for (c in 0 until channels) {
                        var x = inputBuffer.short.toDouble() / 32768.0
                        val chIdx = c.coerceAtMost(localStates[0].size - 1)
                        for (b in 0 until numBands) {
                            if (kotlin.math.abs(bandGainsDb[b]) <= 0.05) continue
                            val co = localCoeffs[b]
                            val st = localStates[b][chIdx]
                            val y = co[0] * x + st[0]
                            st[0] = co[1] * x - co[3] * y + st[1]
                            st[1] = co[2] * x - co[4] * y
                            x = y
                        }
                        val clamped = (x * 32767.0).coerceIn(-32768.0, 32767.0).toInt().toShort()
                        out.putShort(clamped)
                    }
                }
                while (inputBuffer.hasRemaining()) {
                    out.put(inputBuffer.get())
                }
            } else if (encoding == C.ENCODING_PCM_FLOAT) {
                val frameCount = remaining / (4 * channels)
                for (f in 0 until frameCount) {
                    for (c in 0 until channels) {
                        var x = inputBuffer.float.toDouble()
                        val chIdx = c.coerceAtMost(localStates[0].size - 1)
                        for (b in 0 until numBands) {
                            if (kotlin.math.abs(bandGainsDb[b]) <= 0.05) continue
                            val co = localCoeffs[b]
                            val st = localStates[b][chIdx]
                            val y = co[0] * x + st[0]
                            st[0] = co[1] * x - co[3] * y + st[1]
                            st[1] = co[2] * x - co[4] * y
                            x = y
                        }
                        out.putFloat(x.coerceIn(-1.0, 1.0).toFloat())
                    }
                }
                while (inputBuffer.hasRemaining()) {
                    out.put(inputBuffer.get())
                }
            } else {
                out.put(inputBuffer)
            }
        }
        out.flip()
    }

    private fun recomputeCoefficientsLocked(sampleRate: Int) {
        val sr = sampleRate.toDouble().coerceAtLeast(8000.0)
        for (i in 0 until BAND_COUNT) {
            val gainDb = bandGainsDb[i]
            if (kotlin.math.abs(gainDb) <= 0.05) {
                coeffs[i] = doubleArrayOf(1.0, 0.0, 0.0, 0.0, 0.0)
                continue
            }
            val freq = BAND_FREQUENCIES[i].coerceAtMost(sr * 0.45)
            val w0 = 2.0 * PI * freq / sr
            val cosW0 = cos(w0)
            val sinW0 = sin(w0)

            val b0: Double
            val b1: Double
            val b2: Double
            val a0: Double
            val a1: Double
            val a2: Double

            when (i) {
                0 -> {
                    // Low-shelf at 32Hz
                    val a = 10.0.pow(gainDb / 40.0)
                    val sqrtA = sqrt(a)
                    val alpha = sinW0 / 2.0 * sqrt((a + 1.0 / a) * (1.0 / 0.9 - 1.0) + 2.0)
                    val twoSqrtAAlpha = 2.0 * sqrtA * alpha
                    b0 = a * ((a + 1.0) - (a - 1.0) * cosW0 + twoSqrtAAlpha)
                    b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cosW0)
                    b2 = a * ((a + 1.0) - (a - 1.0) * cosW0 - twoSqrtAAlpha)
                    a0 = (a + 1.0) + (a - 1.0) * cosW0 + twoSqrtAAlpha
                    a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cosW0)
                    a2 = (a + 1.0) + (a - 1.0) * cosW0 - twoSqrtAAlpha
                }
                BAND_COUNT - 1 -> {
                    // High-shelf at 16kHz
                    val a = 10.0.pow(gainDb / 40.0)
                    val sqrtA = sqrt(a)
                    val alpha = sinW0 / 2.0 * sqrt((a + 1.0 / a) * (1.0 / 0.9 - 1.0) + 2.0)
                    val twoSqrtAAlpha = 2.0 * sqrtA * alpha
                    b0 = a * ((a + 1.0) + (a - 1.0) * cosW0 + twoSqrtAAlpha)
                    b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cosW0)
                    b2 = a * ((a + 1.0) + (a - 1.0) * cosW0 - twoSqrtAAlpha)
                    a0 = (a + 1.0) - (a - 1.0) * cosW0 + twoSqrtAAlpha
                    a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cosW0)
                    a2 = (a + 1.0) - (a - 1.0) * cosW0 - twoSqrtAAlpha
                }
                else -> {
                    // Peaking EQ
                    val a = 10.0.pow(gainDb / 40.0)
                    val alpha = sinW0 / (2.0 * Q_FACTOR)
                    b0 = 1.0 + alpha * a
                    b1 = -2.0 * cosW0
                    b2 = 1.0 - alpha * a
                    a0 = 1.0 + alpha / a
                    a1 = -2.0 * cosW0
                    a2 = 1.0 - alpha / a
                }
            }

            coeffs[i] = doubleArrayOf(
                b0 / a0,
                b1 / a0,
                b2 / a0,
                a1 / a0,
                a2 / a0
            )
        }
    }
}
