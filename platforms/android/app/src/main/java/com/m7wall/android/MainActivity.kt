package com.m7wall.android

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.app.WallpaperManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.media.projection.MediaProjectionManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.Gravity
import android.view.View
import android.widget.AdapterView
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.Spinner
import android.widget.Switch
import android.widget.TextView
import android.widget.Toast
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AppCompatActivity
import androidx.core.content.ContextCompat
import java.io.File
import java.util.UUID

class MainActivity : AppCompatActivity() {

    private lateinit var store: WallpaperStore
    private lateinit var config: AppConfig
    private lateinit var libraryContainer: LinearLayout
    private lateinit var statusLabel: TextView
    private lateinit var errorBanner: TextView
    private lateinit var updateBanner: LinearLayout
    private lateinit var updateText: TextView
    private lateinit var updateActionBtn: Button
    private lateinit var updateOpenBtn: Button
    private lateinit var checkUpdatesBtn: Button
    private lateinit var audioSwitch: Switch
    private var favoritesOnly = false
    private var updateBusy = false
    private var pendingUpdate: UpdateChecker.UpdateInfo? = null
    private var downloadedApk: File? = null

    private val pickVideoLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri: Uri? ->
        if (uri != null) importUriAsync(uri, WallpaperKind.VIDEO)
    }

    private val pickShaderLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocument()
    ) { uri: Uri? ->
        if (uri != null) importUriAsync(uri, WallpaperKind.SHADER)
    }

    private val audioProjectionLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult()
    ) { result ->
        if (result.resultCode == Activity.RESULT_OK && result.data != null) {
            val svc = Intent(this, AudioCaptureService::class.java).apply {
                action = AudioCaptureService.ACTION_START
                putExtra(AudioCaptureService.EXTRA_RESULT_CODE, result.resultCode)
                putExtra(AudioCaptureService.EXTRA_RESULT_DATA, result.data)
            }
            ContextCompat.startForegroundService(this, svc)
            config = config.copy(audioReactive = true)
            store.save(config)
            statusLabel.text = "Audio-reactive capture running"
        } else {
            audioSwitch.isChecked = false
            config = config.copy(audioReactive = false)
            store.save(config)
            statusLabel.text = "Audio capture cancelled"
        }
    }

    private val recordPermLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission()
    ) { granted ->
        if (granted) {
            AudioReactiveBridge.startVisualizerFallback()
            config = config.copy(audioReactive = true)
            store.save(config)
            statusLabel.text = "Audio visualizer fallback active"
        } else {
            audioSwitch.isChecked = false
            statusLabel.text = "Permission denied; audio reactivity off"
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = WallpaperStore(this)
        config = store.load()
        setContentView(buildUi())
        refreshErrorBanner()
        renderLibrary()
        UpdateChecker.cleanupOldUpdates(this)
        DiagnosticsClient.syncHeartbeatIfEnabled(this, config)
        if (config.autoUpdate) {
            runUpdateCheck(manual = false)
        }
    }

    override fun onResume() {
        super.onResume()
        refreshErrorBanner()
    }

    private fun refreshErrorBanner() {
        val lastErr = store.getLastError()
        if (lastErr.isNullOrBlank()) {
            errorBanner.visibility = View.GONE
        } else {
            errorBanner.text = "Last engine notice: $lastErr"
            errorBanner.visibility = View.VISIBLE
        }
    }

    private fun buildUi(): View {
        val scroll = ScrollView(this).apply {
            setBackgroundColor(getColor(R.color.m7_bg))
        }
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(24), dp(20), dp(36))
        }
        scroll.addView(root)

        root.addView(text("M7Wallpaper", 26f, R.color.m7_text, bold = true))
        val ver = UpdateChecker.currentVersionName(this)
        root.addView(text("Android Studio v$ver · GLES 3.0 + MediaCodec", 12f, R.color.m7_muted))
        root.addView(spacer(14))

        val setBtn = primaryButton("Set as Live Wallpaper") {
            val intent = Intent(WallpaperManager.ACTION_CHANGE_LIVE_WALLPAPER).apply {
                putExtra(
                    WallpaperManager.EXTRA_LIVE_WALLPAPER_COMPONENT,
                    ComponentName(this@MainActivity, M7WallpaperService::class.java)
                )
            }
            runCatching { startActivity(intent) }.onFailure {
                toast("Your launcher does not support live wallpaper picker.")
            }
        }
        root.addView(setBtn)
        root.addView(spacer(10))

        val addRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val addVideo = secondaryButton("+ Add Video") {
            pickVideoLauncher.launch(arrayOf("video/*"))
        }
        val addShader = secondaryButton("+ Add Shader") {
            pickShaderLauncher.launch(arrayOf("*/*"))
        }
        val half = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
        addRow.addView(addVideo, LinearLayout.LayoutParams(half).apply { marginEnd = dp(8) })
        addRow.addView(addShader, half)
        root.addView(addRow)
        root.addView(spacer(10))

        statusLabel = text("Ready · tap any wallpaper to apply", 12f, R.color.m7_ok)
        root.addView(statusLabel)

        errorBanner = text("", 12f, R.color.m7_warn).apply {
            visibility = View.GONE
            setPadding(0, dp(4), 0, 0)
        }
        root.addView(errorBanner)
        root.addView(spacer(14))

        if (!config.diagnosticsPromptShown) {
            val diagCard = cardContainer()
            diagCard.addView(text("Help improve M7Wallpaper?", 15f, R.color.m7_text, bold = true))
            diagCard.addView(
                text(
                    "Optional anonymous version & crash counts (OFF by default). " +
                        "Never sends video names, URIs, or screenshots.",
                    12f,
                    R.color.m7_muted
                )
            )
            diagCard.addView(spacer(8))
            val btnRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            val enableBtn = primaryButton("Enable") {
                config = config.copy(diagnosticsEnabled = true, diagnosticsPromptShown = true)
                store.save(config)
                DiagnosticsClient.syncHeartbeatIfEnabled(this, config)
                diagCard.visibility = View.GONE
            }
            val skipBtn = secondaryButton("No thanks") {
                config = config.copy(diagnosticsEnabled = false, diagnosticsPromptShown = true)
                store.save(config)
                diagCard.visibility = View.GONE
            }
            btnRow.addView(enableBtn, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) })
            btnRow.addView(skipBtn, LinearLayout.LayoutParams(0, -2, 1f))
            diagCard.addView(btnRow)
            root.addView(diagCard)
            root.addView(spacer(14))
        }

        val libHeader = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        libHeader.addView(
            text("Library", 18f, R.color.m7_text, bold = true),
            LinearLayout.LayoutParams(0, -2, 1f)
        )
        val favFilter = secondaryButton("★ Favorites") {
            favoritesOnly = !favoritesOnly
            renderLibrary()
        }
        libHeader.addView(favFilter)
        root.addView(libHeader)
        root.addView(spacer(8))

        libraryContainer = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        root.addView(libraryContainer)
        root.addView(spacer(16))

        // Controls card
        val ctrl = cardContainer()
        ctrl.addView(text("Playback & Visuals", 16f, R.color.m7_text, bold = true))
        ctrl.addView(spacer(8))

        ctrl.addView(text("Frame Rate Cap", 12f, R.color.m7_muted))
        ctrl.addView(Spinner(this).apply {
            adapter = ArrayAdapter(
                this@MainActivity,
                android.R.layout.simple_spinner_dropdown_item,
                FpsMode.entries.map { it.label }
            )
            setSelection(config.fpsMode.ordinal)
            onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
                override fun onItemSelected(p: AdapterView<*>?, v: View?, pos: Int, id: Long) {
                    val mode = FpsMode.entries[pos]
                    if (config.fpsMode != mode) {
                        config = config.copy(fpsMode = mode)
                        store.save(config)
                    }
                }
                override fun onNothingSelected(p: AdapterView<*>?) = Unit
            }
        })
        ctrl.addView(spacer(8))

        ctrl.addView(text("Video Scaling", 12f, R.color.m7_muted))
        ctrl.addView(Spinner(this).apply {
            adapter = ArrayAdapter(
                this@MainActivity,
                android.R.layout.simple_spinner_dropdown_item,
                ScalingMode.entries.map { it.label }
            )
            setSelection(config.scalingMode.ordinal)
            onItemSelectedListener = object : AdapterView.OnItemSelectedListener {
                override fun onItemSelected(p: AdapterView<*>?, v: View?, pos: Int, id: Long) {
                    val mode = ScalingMode.entries[pos]
                    if (config.scalingMode != mode) {
                        config = config.copy(scalingMode = mode)
                        store.save(config)
                    }
                }
                override fun onNothingSelected(p: AdapterView<*>?) = Unit
            }
        })
        ctrl.addView(spacer(10))

        ctrl.addView(text("Shader Speed", 12f, R.color.m7_muted))
        ctrl.addView(SeekBar(this).apply {
            max = 29
            progress = ((config.shaderSpeed - 0.1f) * 10f).toInt().coerceIn(0, 29)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(sb: SeekBar?, prog: Int, fromUser: Boolean) {
                    if (fromUser) {
                        config = config.copy(shaderSpeed = 0.1f + prog / 10f)
                        store.save(config)
                    }
                }
                override fun onStartTrackingTouch(sb: SeekBar?) = Unit
                override fun onStopTrackingTouch(sb: SeekBar?) = Unit
            })
        })
        ctrl.addView(spacer(10))

        ctrl.addView(toggle("Mute video audio", config.muted) { checked ->
            config = config.copy(muted = checked)
            store.save(config)
        })
        ctrl.addView(toggle("Pause on Battery Saver", config.pauseOnBatterySaver) { checked ->
            config = config.copy(pauseOnBatterySaver = checked)
            store.save(config)
        })

        audioSwitch = toggle("Audio-reactive shaders", config.audioReactive) { checked ->
            handleAudioToggle(checked)
        }
        ctrl.addView(audioSwitch)
        val audioNote = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            "Uses Android 10+ playback capture. On Xiaomi/Oppo/Samsung phones, allow " +
                "unrestricted battery if audio sync stops in the background."
        } else {
            "Android 8-9 uses Visualizer fallback (needs mic permission) or gentle idle pulse."
        }
        ctrl.addView(text(audioNote, 11f, R.color.m7_muted))
        ctrl.addView(spacer(8))

        ctrl.addView(toggle("Auto-check updates (GitHub Releases)", config.autoUpdate) { checked ->
            config = config.copy(autoUpdate = checked)
            store.save(config)
        })
        ctrl.addView(toggle("Share anonymous diagnostics (opt-in)", config.diagnosticsEnabled) { checked ->
            config = config.copy(diagnosticsEnabled = checked, diagnosticsPromptShown = true)
            store.save(config)
            if (checked) DiagnosticsClient.syncHeartbeatIfEnabled(this, config)
        })
        root.addView(ctrl)
        root.addView(spacer(14))

        updateBanner = cardContainer(highlighted = true).apply {
            visibility = View.GONE
        }
        updateText = text("", 13f, R.color.m7_text, bold = true)
        updateBanner.addView(updateText)
        updateBanner.addView(spacer(8))
        val updateBtns = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        updateActionBtn = primaryButton("Download & Install") {
            val ready = downloadedApk
            val info = pendingUpdate
            if (ready != null && ready.isFile) {
                triggerApkInstall(ready)
            } else if (info != null) {
                startUpdateDownload(info)
            }
        }
        updateOpenBtn = secondaryButton("Open Release") {
            pendingUpdate?.let { UpdateChecker.openReleasePage(this, it.releaseUrl) }
        }
        updateBtns.addView(
            updateActionBtn,
            LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) }
        )
        updateBtns.addView(updateOpenBtn, LinearLayout.LayoutParams(0, -2, 1f))
        updateBanner.addView(updateBtns)
        root.addView(updateBanner)
        root.addView(spacer(10))

        val toolsRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val copyBtn = secondaryButton("Copy Bug Report") {
            val report = store.buildRedactedReport(config, null)
            val clip = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
            clip.setPrimaryClip(ClipData.newPlainText("M7Wallpaper Report", report))
            toast("Copied redacted report")
        }
        checkUpdatesBtn = secondaryButton("Check for Updates") {
            runUpdateCheck(manual = true)
        }
        toolsRow.addView(copyBtn, LinearLayout.LayoutParams(0, -2, 1f).apply { marginEnd = dp(8) })
        toolsRow.addView(checkUpdatesBtn, LinearLayout.LayoutParams(0, -2, 1f))
        root.addView(toolsRow)

        return scroll
    }

    private fun runUpdateCheck(manual: Boolean) {
        if (updateBusy) return
        updateBusy = true
        checkUpdatesBtn.isEnabled = false
        if (manual) {
            statusLabel.text = "Checking GitHub releases…"
        }
        val appCtx = applicationContext
        Thread({
            val result = UpdateChecker.checkLatest(appCtx)
            runOnUiThread {
                updateBusy = false
                if (isFinishing || isDestroyed) return@runOnUiThread
                checkUpdatesBtn.isEnabled = true
                when (result) {
                    is UpdateChecker.CheckResult.Available -> {
                        if (!manual && UpdateChecker.recentlyFailed(appCtx, result.info.version)) {
                            return@runOnUiThread
                        }
                        pendingUpdate = result.info
                        downloadedApk = null
                        updateText.text =
                            "Update available: v${result.info.version} (${result.info.assetName})"
                        updateActionBtn.text = "Download & Install"
                        updateActionBtn.isEnabled = true
                        updateBanner.visibility = View.VISIBLE
                        statusLabel.text = "Update v${result.info.version} available"
                    }
                    is UpdateChecker.CheckResult.UpToDate -> {
                        if (manual) {
                            val ver = UpdateChecker.currentVersionName(appCtx)
                            statusLabel.text = "Up to date (v$ver)"
                        }
                    }
                    is UpdateChecker.CheckResult.Error -> {
                        if (manual) {
                            statusLabel.text = "Update check failed: ${result.message}"
                        }
                    }
                }
            }
        }, "m7wall-update-check").start()
    }

    private fun startUpdateDownload(info: UpdateChecker.UpdateInfo) {
        if (updateBusy) return
        updateBusy = true
        updateActionBtn.isEnabled = false
        checkUpdatesBtn.isEnabled = false
        val appCtx = applicationContext
        UpdateChecker.recordAttempt(appCtx, info.version)
        Thread({
            try {
                val file = UpdateChecker.downloadAndVerify(appCtx, info) { done, total ->
                    val doneMb = done / (1024.0 * 1024.0)
                    val totalMb = total / (1024.0 * 1024.0)
                    runOnUiThread {
                        if (isFinishing || isDestroyed) return@runOnUiThread
                        updateText.text = String.format(
                            "Downloading v%s (%.1f / %.1f MB)…",
                            info.version, doneMb, totalMb
                        )
                    }
                }
                runOnUiThread {
                    updateBusy = false
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    downloadedApk = file
                    updateActionBtn.isEnabled = true
                    updateActionBtn.text = "Install Update"
                    checkUpdatesBtn.isEnabled = true
                    updateText.text = "v${info.version} verified (SHA-256). Ready to install."
                    triggerApkInstall(file)
                }
            } catch (e: Exception) {
                runOnUiThread {
                    updateBusy = false
                    if (isFinishing || isDestroyed) return@runOnUiThread
                    updateActionBtn.isEnabled = true
                    checkUpdatesBtn.isEnabled = true
                    val msg = e.message?.take(120) ?: "Download failed"
                    updateText.text = "Update failed: $msg"
                    statusLabel.text = "Update failed: $msg"
                }
            }
        }, "m7wall-update-dl").start()
    }

    private fun triggerApkInstall(file: File) {
        when (val res = UpdateChecker.installApk(this, file)) {
            is UpdateChecker.InstallResult.Launched -> {
                statusLabel.text = "Installer opened"
            }
            is UpdateChecker.InstallResult.NeedsPermission -> {
                statusLabel.text = "Allow 'Install unknown apps', then tap Install Update"
                toast("Enable Install unknown apps for M7Wallpaper")
            }
            is UpdateChecker.InstallResult.Error -> {
                statusLabel.text = "Install failed: ${res.message}"
            }
        }
    }

    private fun handleAudioToggle(enable: Boolean) {
        if (!enable) {
            val stopIntent = Intent(this, AudioCaptureService::class.java).apply {
                action = AudioCaptureService.ACTION_STOP
            }
            stopService(stopIntent)
            AudioReactiveBridge.stopVisualizerFallback()
            config = config.copy(audioReactive = false)
            store.save(config)
            statusLabel.text = "Audio reactivity off"
            return
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val mgr = getSystemService(Context.MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
            audioProjectionLauncher.launch(mgr.createScreenCaptureIntent())
        } else {
            val hasPerm = ContextCompat.checkSelfPermission(
                this, Manifest.permission.RECORD_AUDIO
            ) == PackageManager.PERMISSION_GRANTED
            if (hasPerm) {
                AudioReactiveBridge.startVisualizerFallback()
                config = config.copy(audioReactive = true)
                store.save(config)
                statusLabel.text = "Audio visualizer fallback active"
            } else {
                recordPermLauncher.launch(Manifest.permission.RECORD_AUDIO)
            }
        }
    }

    private fun importUriAsync(uri: Uri, kind: WallpaperKind) {
        store.persistUriPermission(uri)
        val rawName = queryDisplayName(uri) ?: if (kind == WallpaperKind.VIDEO) "Video" else "Shader"
        val title = rawName.substringBeforeLast('.').take(80).ifBlank { rawName }
        val id = "wp_${UUID.randomUUID().toString().replace("-", "").take(12)}"
        statusLabel.text = "Importing \"$title\" safely for reboot persistence…"

        Thread({
            val localPath = store.copyToPrivateStorage(id, uri, kind)
            val thumbPath = if (kind == WallpaperKind.VIDEO) {
                store.generateVideoThumbnail(id, localPath ?: uri.toString())
            } else null
            val item = WallpaperItem(
                id = id,
                title = title,
                kind = kind,
                uri = uri.toString(),
                localPath = localPath,
                thumbPath = thumbPath,
            )
            runOnUiThread {
                if (isFinishing || isDestroyed) return@runOnUiThread
                config = config.copy(library = config.library + item, currentId = item.id)
                store.save(config)
                renderLibrary()
                statusLabel.text = if (localPath != null) {
                    "Added & saved locally: ${item.title}"
                } else {
                    "Added (linked URI): ${item.title}"
                }
            }
        }, "m7wall-import").start()
    }

    private fun showRenameDialog(item: WallpaperItem) {
        val input = EditText(this).apply {
            setText(item.title)
            setTextColor(getColor(R.color.m7_text))
        }
        AlertDialog.Builder(this)
            .setTitle("Rename wallpaper")
            .setView(input)
            .setPositiveButton("Save") { _, _ ->
                val clean = input.text.toString().trim().take(80)
                if (clean.isNotEmpty()) {
                    val updated = config.library.map {
                        if (it.id == item.id) it.copy(title = clean) else it
                    }
                    config = config.copy(library = updated)
                    store.save(config)
                    renderLibrary()
                }
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun queryDisplayName(uri: Uri): String? {
        return runCatching {
            contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) c.getString(0) else null
            }
        }.getOrNull()
    }

    private fun renderLibrary() {
        libraryContainer.removeAllViews()
        val shown = if (favoritesOnly) config.library.filter { it.favorite } else config.library
        if (shown.isEmpty()) {
            libraryContainer.addView(text("No matching wallpapers yet.", 13f, R.color.m7_muted))
            return
        }
        for (item in shown) {
            val active = item.id == config.currentId
            val card = cardContainer(highlighted = active)
            val row = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
            }

            // Thumbnail or shader gradient badge
            val thumb = buildThumbnailView(item)
            row.addView(thumb, LinearLayout.LayoutParams(dp(64), dp(42)).apply { marginEnd = dp(10) })

            val meta = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
            meta.addView(text(item.title, 14f, R.color.m7_text, bold = true))
            val storageTag = if (item.localPath != null) " · Saved" else ""
            meta.addView(text("${item.kind.label}$storageTag", 11f, R.color.m7_muted))
            row.addView(meta, LinearLayout.LayoutParams(0, -2, 1f))

            val favBtn = secondaryButton(if (item.favorite) "★" else "☆") {
                val updated = config.library.map {
                    if (it.id == item.id) it.copy(favorite = !it.favorite) else it
                }
                config = config.copy(library = updated)
                store.save(config)
                renderLibrary()
            }
            row.addView(favBtn, LinearLayout.LayoutParams(-2, -2).apply { marginEnd = dp(4) })

            val applyBtn = if (active) {
                primaryButton("Active") {}
            } else {
                secondaryButton("Apply") {
                    config = config.copy(currentId = item.id)
                    store.save(config)
                    renderLibrary()
                    statusLabel.text = "Applied: ${item.title}"
                }
            }
            row.addView(applyBtn)

            if (item.kind != WallpaperKind.BUILTIN) {
                val renameBtn = secondaryButton("✎") { showRenameDialog(item) }
                row.addView(renameBtn, LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(4) })

                val removeBtn = secondaryButton("×") {
                    store.deleteItemFiles(item)
                    val remaining = config.library.filterNot { it.id == item.id }
                    val nextId = if (config.currentId == item.id) "anime_multiverse" else config.currentId
                    config = config.copy(library = remaining, currentId = nextId)
                    store.save(config)
                    renderLibrary()
                }
                row.addView(removeBtn, LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(4) })
            }

            card.addView(row)
            libraryContainer.addView(card)
            libraryContainer.addView(spacer(8))
        }
    }

    private fun buildThumbnailView(item: WallpaperItem): View {
        val thumbFile = item.thumbPath?.let { File(it) }
        if (thumbFile != null && thumbFile.isFile) {
            val bmp = runCatching { BitmapFactory.decodeFile(thumbFile.absolutePath) }.getOrNull()
            if (bmp != null) {
                return ImageView(this).apply {
                    setImageBitmap(bmp)
                    scaleType = ImageView.ScaleType.CENTER_CROP
                }
            }
        }
        val colors = when (item.id) {
            "anime_multiverse" -> intArrayOf(0xFF101630.toInt(), 0xFF38BDF8.toInt())
            "nebula_drift" -> intArrayOf(0xFF1A0C3A.toInt(), 0xFFD946EF.toInt())
            "synthwave_grid" -> intArrayOf(0xFF521662.toInt(), 0xFFFB923C.toInt())
            else -> intArrayOf(0xFF1E293B.toInt(), 0xFF6366F1.toInt())
        }
        return View(this).apply {
            background = GradientDrawable(GradientDrawable.Orientation.TL_BR, colors).apply {
                cornerRadius = dp(6).toFloat()
            }
        }
    }

    private fun cardContainer(highlighted: Boolean = false): LinearLayout {
        val bg = GradientDrawable().apply {
            setColor(getColor(R.color.m7_card))
            cornerRadius = dp(12).toFloat()
            setStroke(
                dp(if (highlighted) 2 else 1),
                getColor(if (highlighted) R.color.m7_accent else R.color.m7_border)
            )
        }
        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = bg
            setPadding(dp(12), dp(10), dp(12), dp(10))
        }
    }

    private fun primaryButton(label: String, onClick: () -> Unit): Button {
        val bg = GradientDrawable().apply {
            setColor(getColor(R.color.m7_accent))
            cornerRadius = dp(8).toFloat()
        }
        return Button(this).apply {
            text = label
            isAllCaps = false
            setTextColor(Color.WHITE)
            background = bg
            setPadding(dp(12), dp(6), dp(12), dp(6))
            minWidth = 0
            minimumWidth = 0
            setOnClickListener { onClick() }
        }
    }

    private fun secondaryButton(label: String, onClick: () -> Unit): Button {
        val bg = GradientDrawable().apply {
            setColor(getColor(R.color.m7_surface))
            cornerRadius = dp(8).toFloat()
            setStroke(dp(1), getColor(R.color.m7_border))
        }
        return Button(this).apply {
            text = label
            isAllCaps = false
            setTextColor(getColor(R.color.m7_text))
            background = bg
            setPadding(dp(10), dp(6), dp(10), dp(6))
            minWidth = 0
            minimumWidth = 0
            setOnClickListener { onClick() }
        }
    }

    private fun toggle(label: String, checked: Boolean, onChanged: (Boolean) -> Unit): Switch {
        return Switch(this).apply {
            text = label
            isChecked = checked
            setTextColor(getColor(R.color.m7_text))
            setPadding(0, dp(6), 0, dp(6))
            setOnCheckedChangeListener { _, isChecked -> onChanged(isChecked) }
        }
    }

    private fun text(value: String, sizeSp: Float, colorRes: Int, bold: Boolean = false): TextView {
        return TextView(this).apply {
            text = value
            textSize = sizeSp
            setTextColor(getColor(colorRes))
            if (bold) setTypeface(typeface, android.graphics.Typeface.BOLD)
        }
    }

    private fun spacer(heightDp: Int): View = View(this).apply {
        layoutParams = LinearLayout.LayoutParams(-1, dp(heightDp))
    }

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    private fun toast(msg: String) {
        Toast.makeText(this, msg, Toast.LENGTH_SHORT).show()
    }
}
