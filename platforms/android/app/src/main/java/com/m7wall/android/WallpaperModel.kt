package com.m7wall.android

enum class WallpaperKind(val label: String) {
    BUILTIN("Built-in"),
    SHADER("Shader"),
    VIDEO("Video");

    val isShader: Boolean
        get() = this == BUILTIN || this == SHADER
}

enum class FpsMode(val label: String, val capHz: Int) {
    AUTO("Auto (Smart 30/60)", 60),
    THIRTY("30 FPS (Battery Saver)", 30),
    SIXTY("60 FPS (Smooth)", 60),
}

enum class ScalingMode(val label: String) {
    FILL("Fill"),
    FIT("Fit"),
    STRETCH("Stretch"),
}

data class WallpaperItem(
    val id: String,
    val title: String,
    val kind: WallpaperKind,
    val uri: String? = null,
    val localPath: String? = null,
    val thumbPath: String? = null,
    val assetName: String? = null,
    val favorite: Boolean = false,
) {
    fun playbackSource(): String? = localPath?.takeIf { it.isNotBlank() } ?: uri
}

data class AppConfig(
    val currentId: String = "anime_multiverse",
    val fpsMode: FpsMode = FpsMode.AUTO,
    val scalingMode: ScalingMode = ScalingMode.FILL,
    val shaderSpeed: Float = 1.0f,
    val tintColor: Int = 0xFFFFFFFF.toInt(),
    val muted: Boolean = true,
    val pauseOnBatterySaver: Boolean = true,
    val audioReactive: Boolean = false,
    val audioGain: Float = 1.0f,
    val autoUpdate: Boolean = true,
    val diagnosticsEnabled: Boolean = false,
    val diagnosticsPromptShown: Boolean = false,
    val library: List<WallpaperItem> = builtinWallpapers(),
) {
    fun activeWallpaper(): WallpaperItem {
        return library.firstOrNull { it.id == currentId } ?: builtinWallpapers().first()
    }
}

fun builtinWallpapers(): List<WallpaperItem> = listOf(
    WallpaperItem(
        id = "anime_multiverse",
        title = "Anime Multiverse",
        kind = WallpaperKind.BUILTIN,
        assetName = "shaders/anime_multiverse.frag",
    ),
    WallpaperItem(
        id = "nebula_drift",
        title = "Nebula Drift",
        kind = WallpaperKind.BUILTIN,
        assetName = "shaders/nebula_drift.frag",
    ),
    WallpaperItem(
        id = "synthwave_grid",
        title = "Synthwave Grid",
        kind = WallpaperKind.BUILTIN,
        assetName = "shaders/synthwave_grid.frag",
    ),
)
