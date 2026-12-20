package com.m7wall.android

import android.media.audiofx.Visualizer
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger

// Lock-free audio levels shared between capture service, Visualizer, and GL thread.
object AudioReactiveBridge {

    private val bits = Array(4) { AtomicInteger(0) }
    private val captureActive = AtomicBoolean(false)
    private val visibleEngines = HashSet<Int>()
    private val surfaceVisible = AtomicBoolean(false)
    private val fallbackProcessor = AudioFftProcessor(44_100f)

    @Volatile
    private var visualizer: Visualizer? = null

    @Synchronized
    fun setEngineVisible(engineToken: Int, visible: Boolean) {
        if (visible) {
            visibleEngines.add(engineToken)
        } else {
            visibleEngines.remove(engineToken)
        }
        val anyVisible = visibleEngines.isNotEmpty()
        surfaceVisible.set(anyVisible)
        runCatching {
            val viz = visualizer ?: return@runCatching
            if (viz.enabled != anyVisible) {
                viz.enabled = anyVisible
            }
        }
        if (!anyVisible && !captureActive.get()) {
            publish(floatArrayOf(0f, 0f, 0f, 0f))
        }
    }

    @Synchronized
    fun setSurfaceVisible(visible: Boolean) {
        setEngineVisible(0, visible)
    }

    fun publish(bands: FloatArray) {
        for (i in 0 until 4) {
            val raw = if (i < bands.size && bands[i].isFinite()) bands[i].coerceIn(0f, 1f) else 0f
            bits[i].set(java.lang.Float.floatToRawIntBits(raw))
        }
    }

    fun setCaptureActive(active: Boolean) {
        captureActive.set(active)
        if (!active) {
            publish(floatArrayOf(0f, 0f, 0f, 0f))
        }
    }

    fun isCaptureActive(): Boolean = captureActive.get()

    fun readInto(out: FloatArray, gain: Float, elapsedSeconds: Float, enabled: Boolean) {
        if (!enabled || !surfaceVisible.get()) {
            out[0] = 0f; out[1] = 0f; out[2] = 0f; out[3] = 0f
            return
        }
        val safeGain = if (gain.isFinite()) gain.coerceIn(0f, 3f) else 1f
        if (captureActive.get() || visualizer != null) {
            for (i in 0 until 4) {
                val v = java.lang.Float.intBitsToFloat(bits[i].get())
                out[i] = (v * safeGain).coerceIn(0f, 1f)
            }
        } else {
            // Return silence honestly when no audio capture/visualizer source is running.
            out[0] = 0f; out[1] = 0f; out[2] = 0f; out[3] = 0f
        }
    }

    @Synchronized
    fun startVisualizerFallback() {
        if (visualizer != null || captureActive.get()) return
        runCatching {
            val viz = Visualizer(0).apply {
                captureSize = Visualizer.getCaptureSizeRange()[0].coerceAtLeast(128)
                setDataCaptureListener(
                    object : Visualizer.OnDataCaptureListener {
                        override fun onWaveFormDataCapture(
                            v: Visualizer?,
                            waveform: ByteArray?,
                            samplingRate: Int,
                        ) {
                            if (waveform != null && surfaceVisible.get()) {
                                publish(fallbackProcessor.processFftBytes(waveform))
                            }
                        }

                        override fun onFftDataCapture(
                            v: Visualizer?,
                            fft: ByteArray?,
                            samplingRate: Int,
                        ) = Unit
                    },
                    Visualizer.getMaxCaptureRate() / 2,
                    true,
                    false,
                )
                enabled = surfaceVisible.get()
            }
            visualizer = viz
        }
    }

    @Synchronized
    fun stopVisualizerFallback() {
        runCatching { visualizer?.enabled = false }
        runCatching { visualizer?.release() }
        visualizer = null
        fallbackProcessor.reset()
        if (!captureActive.get()) {
            publish(floatArrayOf(0f, 0f, 0f, 0f))
        }
    }
}
