package com.m7wall.android

import android.opengl.GLES30

class GlShaderRenderer(private val vertexSource: String) {

    private var program = 0
    private var uViewport = -1
    private var uTint = -1
    private var uAudio = -1
    private var uGeometry = -1
    private var uMouse = -1
    private var uHero = -1
    private var uHeroAnim = -1
    private var uCamera = -1
    private var uStats = -1
    private var uCursorState = -1
    private var uEnemies = -1
    private var uEnemyMeta = -1
    private var uSlashes = -1
    private var uSlashMeta = -1
    private var uSparks = -1
    private var vao = 0

    // Offscreen scaled render target used when renderWidth < width || renderHeight < height.
    private var fbo = 0
    private var fboTex = 0
    private var fboWidth = 0
    private var fboHeight = 0
    private var fboFailed = false
    private var blitProgram = 0
    private var uBlitTex = -1

    var lastError: String? = null
        private set

    fun initVao() {
        val ids = IntArray(1)
        GLES30.glGenVertexArrays(1, ids, 0)
        vao = ids[0]
    }

    fun compileFragment(fragmentSource: String): Boolean {
        val vs = compileShader(GLES30.GL_VERTEX_SHADER, vertexSource)
        if (vs == 0) return false
        val fs = compileShader(GLES30.GL_FRAGMENT_SHADER, fragmentSource)
        if (fs == 0) {
            GLES30.glDeleteShader(vs)
            return false
        }
        val nextProgram = GLES30.glCreateProgram()
        GLES30.glAttachShader(nextProgram, vs)
        GLES30.glAttachShader(nextProgram, fs)
        GLES30.glLinkProgram(nextProgram)
        GLES30.glDeleteShader(vs)
        GLES30.glDeleteShader(fs)

        val linked = IntArray(1)
        GLES30.glGetProgramiv(nextProgram, GLES30.GL_LINK_STATUS, linked, 0)
        if (linked[0] == 0) {
            lastError = GLES30.glGetProgramInfoLog(nextProgram)
            GLES30.glDeleteProgram(nextProgram)
            return false
        }

        if (program != 0) {
            GLES30.glDeleteProgram(program)
        }
        program = nextProgram
        uViewport = GLES30.glGetUniformLocation(program, "uViewport")
        uTint = GLES30.glGetUniformLocation(program, "uTint")
        uAudio = GLES30.glGetUniformLocation(program, "uAudio")
        uGeometry = GLES30.glGetUniformLocation(program, "uGeometry")
        uMouse = GLES30.glGetUniformLocation(program, "uMouse")
        uHero = GLES30.glGetUniformLocation(program, "uHero")
        uHeroAnim = GLES30.glGetUniformLocation(program, "uHeroAnim")
        uCamera = GLES30.glGetUniformLocation(program, "uCamera")
        uStats = GLES30.glGetUniformLocation(program, "uStats")
        uCursorState = GLES30.glGetUniformLocation(program, "uCursorState")
        uEnemies = GLES30.glGetUniformLocation(program, "uEnemies")
        uEnemyMeta = GLES30.glGetUniformLocation(program, "uEnemyMeta")
        uSlashes = GLES30.glGetUniformLocation(program, "uSlashes")
        uSlashMeta = GLES30.glGetUniformLocation(program, "uSlashMeta")
        uSparks = GLES30.glGetUniformLocation(program, "uSparks")
        lastError = null
        return true
    }

    fun draw(
        width: Int,
        height: Int,
        elapsedSeconds: Float,
        tintRgb: FloatArray,
        audioBands: FloatArray,
        geomX: Float,
        geomY: Float,
        touchX: Float,
        touchY: Float,
        touchPressed: Float,
        touchActive: Float,
        arena: RoninArena.Uniforms? = null,
        renderWidth: Int = width,
        renderHeight: Int = height,
    ) {
        if (program == 0) return
        val w = width.coerceAtLeast(1)
        val h = height.coerceAtLeast(1)
        val rw = renderWidth.coerceIn(1, w)
        val rh = renderHeight.coerceIn(1, h)
        val useFbo = (rw < w || rh < h) && ensureScaledTarget(rw, rh)
        val targetW = if (useFbo) rw else w
        val targetH = if (useFbo) rh else h

        if (useFbo) {
            GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, fbo)
        } else {
            GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0)
            if (rw >= w && rh >= h && fbo != 0) {
                releaseFbo()
            }
        }

        GLES30.glViewport(0, 0, targetW, targetH)
        GLES30.glClearColor(0f, 0f, 0f, 1f)
        GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT)
        GLES30.glUseProgram(program)
        if (uViewport >= 0) {
            GLES30.glUniform4f(
                uViewport,
                targetW.toFloat(),
                targetH.toFloat(),
                elapsedSeconds,
                w.toFloat() / h.toFloat(),
            )
        }
        if (uTint >= 0) {
            GLES30.glUniform4f(uTint, tintRgb[0], tintRgb[1], tintRgb[2], 1f)
        }
        if (uAudio >= 0) {
            GLES30.glUniform4f(uAudio, audioBands[0], audioBands[1], audioBands[2], audioBands[3])
        }
        if (uGeometry >= 0) {
            GLES30.glUniform4f(uGeometry, geomX, geomY, 0f, 0f)
        }
        if (uMouse >= 0) {
            GLES30.glUniform4f(uMouse, touchX, touchY, touchPressed, touchActive)
        }
        if (arena != null) {
            if (uHero >= 0) GLES30.glUniform4fv(uHero, 1, arena.hero, 0)
            if (uHeroAnim >= 0) GLES30.glUniform4fv(uHeroAnim, 1, arena.heroAnim, 0)
            if (uCamera >= 0) GLES30.glUniform4fv(uCamera, 1, arena.camera, 0)
            if (uStats >= 0) GLES30.glUniform4fv(uStats, 1, arena.stats, 0)
            if (uCursorState >= 0) GLES30.glUniform4fv(uCursorState, 1, arena.cursorState, 0)
            if (uEnemies >= 0) GLES30.glUniform4fv(uEnemies, RoninArena.MAX_ENEMIES, arena.enemies, 0)
            if (uEnemyMeta >= 0) GLES30.glUniform4fv(uEnemyMeta, RoninArena.MAX_ENEMIES, arena.enemyMeta, 0)
            if (uSlashes >= 0) GLES30.glUniform4fv(uSlashes, RoninArena.MAX_SLASHES, arena.slashes, 0)
            if (uSlashMeta >= 0) GLES30.glUniform4fv(uSlashMeta, RoninArena.MAX_SLASHES, arena.slashMeta, 0)
            if (uSparks >= 0) GLES30.glUniform4fv(uSparks, RoninArena.MAX_SPARKS, arena.sparks, 0)
        }
        GLES30.glBindVertexArray(vao)
        GLES30.glDrawArrays(GLES30.GL_TRIANGLES, 0, 3)

        if (useFbo) {
            GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0)
            GLES30.glViewport(0, 0, w, h)
            GLES30.glUseProgram(blitProgram)
            GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
            GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, fboTex)
            if (uBlitTex >= 0) {
                GLES30.glUniform1i(uBlitTex, 0)
            }
            GLES30.glDrawArrays(GLES30.GL_TRIANGLES, 0, 3)
            GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, 0)
        }
        GLES30.glBindVertexArray(0)
    }

    fun release() {
        releaseFbo()
        if (blitProgram != 0) {
            GLES30.glDeleteProgram(blitProgram)
            blitProgram = 0
            uBlitTex = -1
        }
        if (program != 0) {
            GLES30.glDeleteProgram(program)
            program = 0
        }
        if (vao != 0) {
            GLES30.glDeleteVertexArrays(1, intArrayOf(vao), 0)
            vao = 0
        }
    }

    private fun ensureScaledTarget(rw: Int, rh: Int): Boolean {
        if (fboWidth != rw || fboHeight != rh) {
            releaseFbo()
            fboFailed = false
        }
        if (fboFailed) return false

        if (blitProgram == 0) {
            val vs = compileShader(GLES30.GL_VERTEX_SHADER, BLIT_VERT)
            if (vs == 0) {
                return markFboFailed(rw, rh)
            }
            val fs = compileShader(GLES30.GL_FRAGMENT_SHADER, BLIT_FRAG)
            if (fs == 0) {
                GLES30.glDeleteShader(vs)
                return markFboFailed(rw, rh)
            }
            val nextBlit = GLES30.glCreateProgram()
            GLES30.glAttachShader(nextBlit, vs)
            GLES30.glAttachShader(nextBlit, fs)
            GLES30.glLinkProgram(nextBlit)
            GLES30.glDeleteShader(vs)
            GLES30.glDeleteShader(fs)
            val linked = IntArray(1)
            GLES30.glGetProgramiv(nextBlit, GLES30.GL_LINK_STATUS, linked, 0)
            if (linked[0] == 0) {
                lastError = GLES30.glGetProgramInfoLog(nextBlit)
                GLES30.glDeleteProgram(nextBlit)
                return markFboFailed(rw, rh)
            }
            blitProgram = nextBlit
            uBlitTex = GLES30.glGetUniformLocation(blitProgram, "uTex")
        }

        if (fbo != 0 && fboTex != 0) return true

        val texIds = IntArray(1)
        GLES30.glGenTextures(1, texIds, 0)
        val tex = texIds[0]
        if (tex == 0) {
            return markFboFailed(rw, rh)
        }
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, tex)
        GLES30.glTexImage2D(
            GLES30.GL_TEXTURE_2D,
            0,
            GLES30.GL_RGBA8,
            rw,
            rh,
            0,
            GLES30.GL_RGBA,
            GLES30.GL_UNSIGNED_BYTE,
            null,
        )
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MIN_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_MAG_FILTER, GLES30.GL_LINEAR)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_S, GLES30.GL_CLAMP_TO_EDGE)
        GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, GLES30.GL_TEXTURE_WRAP_T, GLES30.GL_CLAMP_TO_EDGE)

        val fboIds = IntArray(1)
        GLES30.glGenFramebuffers(1, fboIds, 0)
        val nextFbo = fboIds[0]
        if (nextFbo == 0) {
            GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, 0)
            GLES30.glDeleteTextures(1, intArrayOf(tex), 0)
            return markFboFailed(rw, rh)
        }
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, nextFbo)
        GLES30.glFramebufferTexture2D(
            GLES30.GL_FRAMEBUFFER,
            GLES30.GL_COLOR_ATTACHMENT0,
            GLES30.GL_TEXTURE_2D,
            tex,
            0,
        )
        val status = GLES30.glCheckFramebufferStatus(GLES30.GL_FRAMEBUFFER)
        GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0)
        GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, 0)
        if (status != GLES30.GL_FRAMEBUFFER_COMPLETE) {
            GLES30.glDeleteFramebuffers(1, intArrayOf(nextFbo), 0)
            GLES30.glDeleteTextures(1, intArrayOf(tex), 0)
            return markFboFailed(rw, rh)
        }
        fbo = nextFbo
        fboTex = tex
        fboWidth = rw
        fboHeight = rh
        return true
    }

    private fun markFboFailed(rw: Int, rh: Int): Boolean {
        fboFailed = true
        fboWidth = rw
        fboHeight = rh
        return false
    }

    private fun releaseFbo() {
        if (fbo != 0) {
            GLES30.glDeleteFramebuffers(1, intArrayOf(fbo), 0)
            fbo = 0
        }
        if (fboTex != 0) {
            GLES30.glDeleteTextures(1, intArrayOf(fboTex), 0)
            fboTex = 0
        }
        fboWidth = 0
        fboHeight = 0
    }

    private fun compileShader(type: Int, source: String): Int {
        val shader = GLES30.glCreateShader(type)
        GLES30.glShaderSource(shader, source)
        GLES30.glCompileShader(shader)
        val status = IntArray(1)
        GLES30.glGetShaderiv(shader, GLES30.GL_COMPILE_STATUS, status, 0)
        if (status[0] == 0) {
            lastError = GLES30.glGetShaderInfoLog(shader)
            GLES30.glDeleteShader(shader)
            return 0
        }
        return shader
    }

    private companion object {
        const val BLIT_VERT = """#version 300 es
precision highp float;
out vec2 vUv;
void main() {
    float x = float((gl_VertexID << 1) & 2);
    float y = float(gl_VertexID & 2);
    vUv = vec2(x, y);
    gl_Position = vec4(x * 2.0 - 1.0, y * 2.0 - 1.0, 0.0, 1.0);
}
"""
        const val BLIT_FRAG = """#version 300 es
precision mediump float;
in highp vec2 vUv;
out vec4 fragColor;
uniform sampler2D uTex;
void main() {
    fragColor = texture(uTex, vUv);
}
"""
    }
}
