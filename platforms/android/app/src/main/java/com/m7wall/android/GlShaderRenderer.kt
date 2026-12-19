package com.m7wall.android

import android.opengl.GLES30

class GlShaderRenderer(private val vertexSource: String) {

    private var program = 0
    private var uViewport = -1
    private var uTint = -1
    private var uAudio = -1
    private var uGeometry = -1
    private var uMouse = -1
    private var vao = 0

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
    ) {
        if (program == 0) return
        val w = width.coerceAtLeast(1)
        val h = height.coerceAtLeast(1)
        GLES30.glViewport(0, 0, w, h)
        GLES30.glClearColor(0f, 0f, 0f, 1f)
        GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT)
        GLES30.glUseProgram(program)
        if (uViewport >= 0) {
            GLES30.glUniform4f(uViewport, w.toFloat(), h.toFloat(), elapsedSeconds, w.toFloat() / h.toFloat())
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
        GLES30.glBindVertexArray(vao)
        GLES30.glDrawArrays(GLES30.GL_TRIANGLES, 0, 3)
        GLES30.glBindVertexArray(0)
    }

    fun release() {
        if (program != 0) {
            GLES30.glDeleteProgram(program)
            program = 0
        }
        if (vao != 0) {
            GLES30.glDeleteVertexArrays(1, intArrayOf(vao), 0)
            vao = 0
        }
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
}
