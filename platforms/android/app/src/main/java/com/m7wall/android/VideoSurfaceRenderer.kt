package com.m7wall.android

import android.content.Context
import android.graphics.SurfaceTexture
import android.media.MediaMetadataRetriever
import android.media.MediaPlayer
import android.net.Uri
import android.opengl.GLES11Ext
import android.opengl.GLES30
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Surface
import java.io.File

// MediaPlayer -> SurfaceTexture (OES) zero-copy video wallpaper renderer.
class VideoSurfaceRenderer(private val context: Context) {

    private val tag = "M7Video"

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
    @Volatile private var videoRotationDegrees = 0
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
            // The GL thread has no Looper, so the one-arg listener would throw on
            // modern Android. Deliver frames on the main looper instead.
            setOnFrameAvailableListener({ frameAvailable = true }, Handler(Looper.getMainLooper()))
        }
        surface = Surface(surfaceTexture)
        Log.d(tag, "init complete program=$program oesTex=$oesTex vao=$vao")
    }

    private fun releaseOutput() {
        surface?.release()
        surface = null
        surfaceTexture?.release()
        surfaceTexture = null
    }

    // Full reset of the video output; used when the decoder keeps failing.
    fun recover(source: String) {
        Log.d(tag, "recovering video pipeline")
        stopPlayer()
        releaseOutput()
        if (oesTex == 0) {
            lastError = "Video output unavailable"
            return
        }
        surfaceTexture = SurfaceTexture(oesTex).apply {
            setOnFrameAvailableListener({ frameAvailable = true }, Handler(Looper.getMainLooper()))
        }
        surface = Surface(surfaceTexture)
        prepare(source)
    }

    fun prepare(source: String) {
        if (source == activeSource && mediaPlayer != null) {
            return
        }
        stopPlayer()
        activeSource = source
        lastError = null
        videoRotationDegrees = readVideoRotation(source)
        val targetSurface = surface ?: return
        Log.d(tag, "prepare source=$source rotation=$videoRotationDegrees")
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
                // Live wallpapers are strictly silent.
                setVolume(0f, 0f)
                // Completion-based loop is gentler than isLooping on some decoders.
                setOnCompletionListener { player ->
                    if (mediaPlayer !== player) return@setOnCompletionListener
                    runCatching {
                        player.seekTo(0)
                        player.start()
                    }
                }
                setOnVideoSizeChangedListener { player, w, h ->
                    if (mediaPlayer !== player) return@setOnVideoSizeChangedListener
                    Log.d(tag, "video size changed ${w}x$h")
                    if (w > 0 && h > 0) {
                        // Qualify: inside apply {} MediaPlayer's read-only
                        // videoWidth/videoHeight would shadow our fields.
                        this@VideoSurfaceRenderer.videoWidth = w
                        this@VideoSurfaceRenderer.videoHeight = h
                    }
                }
                setOnErrorListener { player, what, extra ->
                    if (mediaPlayer !== player) return@setOnErrorListener true
                    Log.e(tag, "MediaPlayer error what=$what extra=$extra")
                    lastError = "Video decoder error ($what/$extra)"
                    true
                }
                setOnPreparedListener { player ->
                    if (mediaPlayer !== player) return@setOnPreparedListener
                    Log.d(tag, "prepared ${player.videoWidth}x${player.videoHeight} dur=${player.duration}ms")
                    if (player.videoWidth > 0 && player.videoHeight > 0) {
                        this@VideoSurfaceRenderer.videoWidth = player.videoWidth
                        this@VideoSurfaceRenderer.videoHeight = player.videoHeight
                    }
                    // Keep wallpapers silent and avoid holding audio tracks on media-capable players.
                    runCatching { player.setVolume(0f, 0f) }
                    runCatching {
                        player.trackInfo.forEachIndexed { index, info ->
                            if (info.trackType == MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_AUDIO) {
                                runCatching { player.deselectTrack(index) }
                            }
                        }
                    }
                    if (!paused) {
                        player.start()
                    }
                }
                prepareAsync()
            }
            mediaPlayer = mp
        } catch (ex: Exception) {
            Log.e(tag, "prepare failed", ex)
            lastError = WallpaperStore.redactUserText(ex.message ?: "Video unavailable")
            stopPlayer()
        }
    }

    // Called when the screen turns back on so playback starts from the beginning.
    fun restart() {
        Log.d(tag, "restart from beginning")
        hasRenderedOnce = false
        frameAvailable = false
        val mp = mediaPlayer ?: return
        runCatching {
            mp.seekTo(0)
            mp.start()
        }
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
        if (!frameAvailable) return false
        frameAvailable = false
        runCatching { st.updateTexImage() }
        val firstFrame = !hasRenderedOnce
        hasRenderedOnce = true
        if (firstFrame) Log.d(tag, "first video frame drawn ${videoWidth}x$videoHeight")
        st.getTransformMatrix(texMatrix)
        val normalizedRotation = ((videoRotationDegrees % 360) + 360) % 360
        val displayW = if (normalizedRotation == 90 || normalizedRotation == 270) videoHeight else videoWidth
        val displayH = if (normalizedRotation == 90 || normalizedRotation == 270) videoWidth else videoHeight
        val (gx, gy) = WallpaperStore.computeGeometry(viewW, viewH, displayW, displayH, scaling)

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
        releaseOutput()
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

    private fun readVideoRotation(source: String): Int {
        val retriever = MediaMetadataRetriever()
        return try {
            if (source.startsWith("content://") || source.startsWith("file://")) {
                retriever.setDataSource(context, Uri.parse(source))
            } else {
                retriever.setDataSource(source)
            }
            retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION)
                ?.toIntOrNull() ?: 0
        } catch (_: Exception) {
            0
        } finally {
            runCatching { retriever.release() }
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
