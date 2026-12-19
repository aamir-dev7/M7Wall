package com.m7wall.android

import android.content.Context
import android.graphics.SurfaceTexture
import android.media.MediaPlayer
import android.net.Uri
import android.opengl.GLES11Ext
import android.opengl.GLES30
import android.view.Surface
import java.io.File

// MediaPlayer -> SurfaceTexture (OES) zero-copy video wallpaper renderer.
class VideoSurfaceRenderer(private val context: Context) {

    private var program = 0
    private var oesTex = 0
    private var vao = 0
    private var uTexMatrix = -1
    private var uGeometry = -1
    private var uTint = -1
    private val texMatrix = FloatArray(16)

    private var surfaceTexture: SurfaceTexture? = null
    private var surface: Surface? = null
    private var mediaPlayer: MediaPlayer? = null
    private var activeSource: String? = null
    @Volatile private var frameAvailable = false
    private var hasRenderedOnce = false
    @Volatile private var videoWidth = 1920
    @Volatile private var videoHeight = 1080
    private var paused = false

    var lastError: String? = null
        private set

    fun init() {
        val vs = compile(GLES30.GL_VERTEX_SHADER, VIDEO_VERT)
        val fs = compile(GLES30.GL_FRAGMENT_SHADER, VIDEO_FRAG)
        program = GLES30.glCreateProgram()
        GLES30.glAttachShader(program, vs)
        GLES30.glAttachShader(program, fs)
        GLES30.glLinkProgram(program)
        GLES30.glDeleteShader(vs)
        GLES30.glDeleteShader(fs)
        val linked = IntArray(1)
        GLES30.glGetProgramiv(program, GLES30.GL_LINK_STATUS, linked, 0)
        if (linked[0] == 0) {
            lastError = "Video shader link failed on this GPU"
            GLES30.glDeleteProgram(program)
            program = 0
            return
        }
        uTexMatrix = GLES30.glGetUniformLocation(program, "uTexMatrix")
        uGeometry = GLES30.glGetUniformLocation(program, "uGeometry")
        uTint = GLES30.glGetUniformLocation(program, "uTint")

        val texIds = IntArray(1)
        GLES30.glGenTextures(1, texIds, 0)
        oesTex = texIds[0]
        GLES30.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, oesTex)
        GLES30.glTexParameteri(
            GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR
        )
        GLES30.glTexParameteri(
            GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR
        )
        GLES30.glTexParameteri(
            GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE
        )
        GLES30.glTexParameteri(
            GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE
        )

        val vaoIds = IntArray(1)
        GLES30.glGenVertexArrays(1, vaoIds, 0)
        vao = vaoIds[0]

        surfaceTexture = SurfaceTexture(oesTex).apply {
            setOnFrameAvailableListener { frameAvailable = true }
        }
        surface = Surface(surfaceTexture)
    }

    fun prepare(source: String, muted: Boolean) {
        if (source == activeSource && mediaPlayer != null) {
            setMuted(muted)
            return
        }
        stopPlayer()
        activeSource = source
        lastError = null
        val targetSurface = surface ?: return
        try {
            val mp = MediaPlayer().apply {
                setSurface(targetSurface)
                if (source.startsWith("content://") || source.startsWith("file://")) {
                    setDataSource(context, Uri.parse(source))
                } else {
                    val file = File(source)
                    if (!file.isFile) throw IllegalStateException("Video file unavailable")
                    setDataSource(file.absolutePath)
                }
                isLooping = true
                val vol = if (muted) 0f else 1f
                setVolume(vol, vol)
                setOnVideoSizeChangedListener { _, w, h ->
                    if (w > 0 && h > 0) {
                        videoWidth = w
                        videoHeight = h
                    }
                }
                setOnErrorListener { _, what, extra ->
                    lastError = "Video decoder error ($what/$extra)"
                    true
                }
                setOnPreparedListener { player ->
                    if (!paused) {
                        player.start()
                    }
                }
                prepareAsync()
            }
            mediaPlayer = mp
        } catch (ex: Exception) {
            lastError = WallpaperStore.redactUserText(ex.message ?: "Video unavailable")
            stopPlayer()
        }
    }

    fun setMuted(muted: Boolean) {
        val vol = if (muted) 0f else 1f
        runCatching { mediaPlayer?.setVolume(vol, vol) }
    }

    fun setPaused(shouldPause: Boolean) {
        if (paused == shouldPause) return
        paused = shouldPause
        runCatching {
            val mp = mediaPlayer ?: return
            if (shouldPause && mp.isPlaying) {
                mp.pause()
            } else if (!shouldPause && !mp.isPlaying) {
                mp.start()
            }
        }
    }

    // Returns true only when a new frame arrived so callers skip redundant EGL swaps.
    fun draw(viewW: Int, viewH: Int, scaling: ScalingMode, tintRgb: FloatArray): Boolean {
        val st = surfaceTexture ?: return false
        val gotFrame = frameAvailable
        if (!gotFrame && hasRenderedOnce) {
            return false
        }
        if (gotFrame) {
            frameAvailable = false
            runCatching { st.updateTexImage() }
            hasRenderedOnce = true
        }
        st.getTransformMatrix(texMatrix)
        val (gx, gy) = WallpaperStore.computeGeometry(viewW, viewH, videoWidth, videoHeight, scaling)

        GLES30.glViewport(0, 0, viewW.coerceAtLeast(1), viewH.coerceAtLeast(1))
        GLES30.glClearColor(0f, 0f, 0f, 1f)
        GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT)
        GLES30.glUseProgram(program)
        GLES30.glUniformMatrix4fv(uTexMatrix, 1, false, texMatrix, 0)
        GLES30.glUniform4f(uGeometry, gx, gy, 0f, 0f)
        GLES30.glUniform4f(uTint, tintRgb[0], tintRgb[1], tintRgb[2], 1f)
        GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
        GLES30.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, oesTex)
        GLES30.glBindVertexArray(vao)
        GLES30.glDrawArrays(GLES30.GL_TRIANGLES, 0, 3)
        GLES30.glBindVertexArray(0)
        return true
    }

    fun invalidateFrame() {
        hasRenderedOnce = false
    }

    fun stopPlayer() {
        runCatching { mediaPlayer?.stop() }
        runCatching { mediaPlayer?.release() }
        mediaPlayer = null
        activeSource = null
        frameAvailable = false
        hasRenderedOnce = false
    }

    fun release() {
        stopPlayer()
        surface?.release()
        surface = null
        surfaceTexture?.release()
        surfaceTexture = null
        if (program != 0) {
            GLES30.glDeleteProgram(program)
            program = 0
        }
        if (oesTex != 0) {
            GLES30.glDeleteTextures(1, intArrayOf(oesTex), 0)
            oesTex = 0
        }
        if (vao != 0) {
            GLES30.glDeleteVertexArrays(1, intArrayOf(vao), 0)
            vao = 0
        }
    }

    private fun compile(type: Int, source: String): Int {
        val shader = GLES30.glCreateShader(type)
        GLES30.glShaderSource(shader, source)
        GLES30.glCompileShader(shader)
        return shader
    }

    companion object {
        private const val VIDEO_VERT = """#version 300 es
precision highp float;
uniform mat4 uTexMatrix;
uniform vec4 uGeometry;
out vec2 vTexUv;
void main() {
    float x = float((gl_VertexID << 1) & 2);
    float y = float(gl_VertexID & 2);
    vec2 uv = (vec2(x, y) - 0.5) * uGeometry.xy + 0.5;
    vTexUv = (uTexMatrix * vec4(uv, 0.0, 1.0)).xy;
    gl_Position = vec4(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}
"""
        private const val VIDEO_FRAG = """#version 300 es
#extension GL_OES_EGL_image_external_essl3 : require
precision mediump float;
in vec2 vTexUv;
out vec4 fragColor;
uniform samplerExternalOES uVideoTex;
uniform vec4 uTint;
void main() {
    if (vTexUv.x < 0.0 || vTexUv.y < 0.0 || vTexUv.x > 1.0 || vTexUv.y > 1.0) {
        fragColor = vec4(0.0, 0.0, 0.0, 1.0);
        return;
    }
    vec3 rgb = texture(uVideoTex, vTexUv).rgb * uTint.rgb;
    fragColor = vec4(rgb, 1.0);
}
"""
    }
}
