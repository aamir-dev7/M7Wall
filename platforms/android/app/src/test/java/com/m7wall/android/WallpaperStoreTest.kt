package com.m7wall.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WallpaperStoreTest {

    @Test
    fun sanitizeRestoresBuiltinsAndClampsSpeed() {
        val dirty = AppConfig(
            currentId = "nonexistent",
            shaderSpeed = 99f,
            audioGain = Float.NaN,
            library = listOf(
                WallpaperItem(id = "bad id!", title = "x", kind = WallpaperKind.VIDEO),
                WallpaperItem(
                    id = "saved_1",
                    title = "Saved Video",
                    kind = WallpaperKind.VIDEO,
                    localPath = "/data/user/0/com.m7wall.android/files/wallpapers/saved_1.mp4",
                ),
            ),
        )
        val clean = WallpaperStore.sanitizeConfig(dirty)
        assertEquals("anime_multiverse", clean.currentId)
        assertEquals(3.0f, clean.shaderSpeed, 0.001f)
        assertEquals(1.0f, clean.audioGain, 0.001f)
        assertEquals(4, clean.library.size)
        val saved = clean.library.first { it.id == "saved_1" }
        assertEquals(saved.localPath, saved.playbackSource())
    }

    @Test
    fun redactRemovesUrisPathsAndFileNames() {
        val raw = "Failed content://com.android/doc/99 at /storage/emulated/0/clip.mp4"
        val redacted = WallpaperStore.redactUserText(raw)
        assertFalse(redacted.contains("clip.mp4"))
        assertFalse(redacted.contains("content://"))
        assertFalse(redacted.contains("/storage"))
    }

    @Test
    fun diagnosticsUrlValidatorLocksHosts() {
        assertTrue(
            DiagnosticsClient.isTrustedTelemetryUrl(
                "https://firestore.googleapis.com/v1/projects/p/databases/d/documents:commit"
            )
        )
        assertFalse(DiagnosticsClient.isTrustedTelemetryUrl("http://firestore.googleapis.com/v1"))
        assertFalse(DiagnosticsClient.isTrustedTelemetryUrl("https://evil.example/v1"))
        assertTrue(
            DiagnosticsClient.isTrustedReleaseUrl(
                "https://api.github.com/repos/aamir-dev7/M7Wall/releases/latest"
            )
        )
    }

    @Test
    fun computeGeometryMatchesScalingModes() {
        val (sx, sy) = WallpaperStore.computeGeometry(1080, 1920, 1920, 1080, ScalingMode.STRETCH)
        assertEquals(1f, sx, 0.001f)
        assertEquals(1f, sy, 0.001f)
    }

    @Test
    fun updaterChecksTagsChecksumsAndHosts() {
        assertEquals(
            UpdateChecker.Version(0, 2, 1),
            UpdateChecker.parseVersion("android-v0.2.1")
        )
        assertEquals(null, UpdateChecker.parseVersion("android-v0.2.1-rc1"))
        val digest = "a".repeat(64)
        assertEquals(
            digest,
            UpdateChecker.parseChecksum("$digest  ./app-debug.apk\n", "app-debug.apk")
        )
        assertTrue(
            UpdateChecker.isTrustedUrl(
                "https://api.github.com/repos/aamir-dev7/M7Wall/releases?per_page=20"
            )
        )
        assertFalse(UpdateChecker.isTrustedUrl("http://github.com/a/b.apk"))
        assertFalse(UpdateChecker.isTrustedUrl("https://evil.example/app.apk"))
    }

    @Test
    fun safeExtensionsAndGpuVendorNormalization() {
        assertEquals("webm", WallpaperStore.safeExtensionFor(WallpaperKind.VIDEO, "loop.WEBM"))
        assertEquals("mp4", WallpaperStore.safeExtensionFor(WallpaperKind.VIDEO, "clip.exe"))
        assertEquals("glsl", WallpaperStore.safeExtensionFor(WallpaperKind.SHADER, "sky.glsl"))
        assertEquals("frag", WallpaperStore.safeExtensionFor(WallpaperKind.SHADER, "sky.txt"))
        assertEquals("qualcomm", WallpaperStore.normalizeGpuVendor("Qualcomm"))
        assertEquals("arm_mali", WallpaperStore.normalizeGpuVendor("ARM Mali-G710"))
        assertEquals("unknown", WallpaperStore.normalizeGpuVendor(null))
        assertEquals("other", WallpaperStore.normalizeGpuVendor("Imagination PowerVR"))
    }
}
