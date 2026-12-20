package com.m7wall.android

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.math.sqrt

// 256-sample FFT outputting smoothed [bass, mid, treble, overall] in 0..1.
class AudioFftProcessor(private val sampleRateHz: Float = 44_100f) {

    private val real = FloatArray(FFT_SIZE)
    private val imag = FloatArray(FFT_SIZE)
    private val smooth = FloatArray(4)

    @Synchronized
    fun processPcm16(samples: ShortArray, count: Int = samples.size): FloatArray {
        val n = count.coerceAtMost(FFT_SIZE)
        for (i in 0 until FFT_SIZE) {
            val s = if (i < n) samples[i] / 32_768f else 0f
            val hann = 0.5f * (1f - cos((2.0 * PI * i) / FFT_SIZE).toFloat())
            real[i] = s * hann
            imag[i] = 0f
        }
        return finishBands(scale = 12f)
    }

    @Synchronized
    fun processFftBytes(waveformOrBytes: ByteArray): FloatArray {
        val n = waveformOrBytes.size.coerceAtMost(FFT_SIZE)
        for (i in 0 until FFT_SIZE) {
            val s = if (i < n) ((waveformOrBytes[i].toInt() and 0xFF) - 128) / 128f else 0f
            val hann = 0.5f * (1f - cos((2.0 * PI * i) / FFT_SIZE).toFloat())
            real[i] = s * hann
            imag[i] = 0f
        }
        return finishBands(scale = 10f)
    }

    @Synchronized
    fun reset() {
        smooth.fill(0f)
    }

    private fun finishBands(scale: Float): FloatArray {
        fftInPlace(real, imag)
        val binHz = sampleRateHz / FFT_SIZE.toFloat()
        val bass = averageRange(20f, 180f, binHz, scale)
        val mid = averageRange(180f, 1_500f, binHz, scale)
        val treble = averageRange(1_500f, 10_000f, binHz, scale)
        val overall = (bass * 0.5f + mid * 0.35f + treble * 0.15f).coerceIn(0f, 1f)
        val next = floatArrayOf(bass, mid, treble, overall)
        for (i in 0 until 4) {
            smooth[i] = if (next[i] > smooth[i]) {
                smooth[i] * 0.45f + next[i] * 0.55f
            } else {
                smooth[i] * 0.85f + next[i] * 0.15f
            }
        }
        return smooth.copyOf()
    }

    private fun averageRange(loHz: Float, hiHz: Float, binHz: Float, scale: Float): Float {
        val lo = (loHz / binHz).toInt().coerceIn(1, FFT_SIZE / 2 - 1)
        val hi = (hiHz / binHz).toInt().coerceAtLeast(lo + 1).coerceAtMost(FFT_SIZE / 2)
        var sum = 0f
        for (i in lo until hi) {
            sum += sqrt(real[i] * real[i] + imag[i] * imag[i])
        }
        val avg = sum / (hi - lo).coerceAtLeast(1)
        val normalized = if (avg.isFinite()) avg / scale else 0f
        return normalized.coerceIn(0f, 1f)
    }

    private fun fftInPlace(re: FloatArray, im: FloatArray) {
        val n = re.size
        var j = 0
        for (i in 1 until n) {
            var bit = n shr 1
            while ((j and bit) != 0) {
                j = j xor bit
                bit = bit shr 1
            }
            j = j xor bit
            if (i < j) {
                val tr = re[i]; re[i] = re[j]; re[j] = tr
                val ti = im[i]; im[i] = im[j]; im[j] = ti
            }
        }
        var len = 2
        while (len <= n) {
            val half = len shr 1
            val angle = -2.0 * PI / len
            val wStepR = cos(angle).toFloat()
            val wStepI = sin(angle).toFloat()
            var start = 0
            while (start < n) {
                var wr = 1f
                var wi = 0f
                for (k in 0 until half) {
                    val i1 = start + k
                    val i2 = i1 + half
                    val vr = re[i2] * wr - im[i2] * wi
                    val vi = re[i2] * wi + im[i2] * wr
                    re[i2] = re[i1] - vr
                    im[i2] = im[i1] - vi
                    re[i1] += vr
                    im[i1] += vi
                    val nextWr = wr * wStepR - wi * wStepI
                    wi = wr * wStepI + wi * wStepR
                    wr = nextWr
                }
                start += len
            }
            len = len shl 1
        }
    }

    companion object {
        const val FFT_SIZE = 256
    }
}
