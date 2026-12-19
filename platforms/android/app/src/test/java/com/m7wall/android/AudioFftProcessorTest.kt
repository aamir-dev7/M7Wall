package com.m7wall.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.PI
import kotlin.math.sin

class AudioFftProcessorTest {

    @Test
    fun silenceYieldsZeroBands() {
        val processor = AudioFftProcessor(44_100f)
        val out = processor.processPcm16(ShortArray(AudioFftProcessor.FFT_SIZE))
        assertEquals(4, out.size)
        out.forEach { assertEquals(0f, it, 0.0001f) }
    }

    @Test
    fun lowFrequencySineDrivesBassAboveTreble() {
        val processor = AudioFftProcessor(44_100f)
        val samples = ShortArray(AudioFftProcessor.FFT_SIZE) { i ->
            (sin(2.0 * PI * 100.0 * i / 44_100.0) * 28_000.0).toInt().toShort()
        }
        val out = processor.processPcm16(samples)
        assertTrue("Expected bass > treble, got bass=${out[0]}, treble=${out[2]}", out[0] > out[2])
        assertTrue("Bands must stay normalized <= 1.0", out.all { it in 0f..1f })
    }
}
