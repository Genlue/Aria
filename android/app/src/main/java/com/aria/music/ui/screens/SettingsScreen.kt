package com.aria.music.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.aria.music.data.formatBytes
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassChip
import com.aria.music.ui.liquidglass.LiquidGlassDivider
import com.aria.music.ui.liquidglass.LiquidGlassSection
import com.aria.music.ui.liquidglass.LiquidGlassSlider
import com.aria.music.ui.liquidglass.LiquidGlassSwitch
import com.aria.music.ui.liquidglass.LiquidGlassTextField
import com.aria.music.ui.liquidglass.LiquidGlassTopHeader
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.theme.resolveAccentColor
import uniffi.aria_uniffi.FfiWebDavConfig

private val THEME_MODES = listOf("dark" to "深色", "light" to "浅色", "system" to "跟随系统")
private val ACCENTS = listOf("indigo" to "靛紫", "blue" to "海蓝", "pink" to "品红", "orange" to "琥珀", "green" to "翠绿", "teal" to "青碧", "purple" to "紫罗兰")
private val QUALITIES = listOf("128k" to "标准 128k", "320k" to "高品 320k", "flac" to "无损 FLAC", "flac24bit" to "母带 Hi-Res")

@Composable
fun SettingsScreen(state: AriaUiState, vm: AriaViewModel) {
    val settings = state.settings ?: return
    val context = LocalContext.current
    val bottomPad = LocalLiquidContentPadding.current.calculateBottomPadding()

    var webdavUrl by remember(settings.webdavUrl) { mutableStateOf(settings.webdavUrl) }
    var webdavUser by remember(settings.webdavUsername) { mutableStateOf(settings.webdavUsername) }
    var webdavPass by remember(settings.webdavPassword) { mutableStateOf(settings.webdavPassword) }
    var webdavPath by remember(settings.webdavRemotePath) { mutableStateOf(settings.webdavRemotePath) }
    var mergeRestore by remember { mutableStateOf(true) }
    var webdavMsg by remember { mutableStateOf("") }

    LaunchedEffect(Unit) { vm.refreshCacheStats() }

    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri: Uri? ->
        if (uri != null) {
            vm.exportBackupJson { json ->
                context.contentResolver.openOutputStream(uri)?.use { it.write(json.toByteArray()) }
                vm.showToast("已导出备份 JSON")
            }
        }
    }

    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) {
            val json = context.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }
            if (!json.isNullOrBlank()) {
                vm.importBackupJson(json, mergeRestore)
            }
        }
    }

    val cacheDirPickerLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri: Uri? ->
        if (uri != null) {
            vm.setFavoriteCacheTreeUri(uri)
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        LiquidGlassTopHeader(
            title = "设置",
            subtitle = "外观主题、音质歌词、缓存与云同步"
        )

        LazyColumn(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = bottomPad + 16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            item {
                LiquidGlassSection(
                    title = "外观主题",
                    subtitle = "切换明暗风格与强调色"
                ) {
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(THEME_MODES) { (id, label) ->
                            LiquidGlassChip(
                                selected = settings.themeMode == id,
                                onClick = { vm.saveSettings(settings.copy(themeMode = id)) },
                                label = label
                            )
                        }
                    }

                    LiquidGlassDivider(modifier = Modifier.padding(vertical = 2.dp))

                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(10.dp)
                                .clip(CircleShape)
                                .background(resolveAccentColor(settings.accentColor))
                        )
                        Text(
                            text = "强调色",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }

                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(ACCENTS) { (id, label) ->
                            LiquidGlassChip(
                                selected = settings.accentColor == id,
                                onClick = { vm.saveSettings(settings.copy(accentColor = id)) },
                                label = label,
                                selectedTint = resolveAccentColor(id)
                            )
                        }
                    }
                }
            }

            item {
                LiquidGlassSection(
                    title = "音质与歌词",
                    subtitle = "默认流媒体音质、歌词排版与音效"
                ) {
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(QUALITIES) { (id, label) ->
                            LiquidGlassChip(
                                selected = settings.quality == id,
                                onClick = { vm.saveSettings(settings.copy(quality = id)) },
                                label = label
                            )
                        }
                    }

                    LiquidGlassDivider(modifier = Modifier.padding(vertical = 2.dp))

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("显示双语翻译歌词", style = MaterialTheme.typography.bodyMedium)
                        LiquidGlassSwitch(
                            checked = settings.showTranslation,
                            onCheckedChange = { vm.saveSettings(settings.copy(showTranslation = it)) }
                        )
                    }

                    LiquidGlassDivider()

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("黑胶唱片封面模式", style = MaterialTheme.typography.bodyMedium)
                        LiquidGlassSwitch(
                            checked = settings.npCoverMode == "vinyl",
                            onCheckedChange = { vm.saveSettings(settings.copy(npCoverMode = if (it) "vinyl" else "square")) }
                        )
                    }

                    LiquidGlassDivider()

                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("歌词字号", style = MaterialTheme.typography.bodySmall)
                            Text(
                                "${settings.lyricFontSize.toInt()}sp",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.primary,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                        LiquidGlassSlider(
                            value = settings.lyricFontSize.toFloat().coerceIn(16f, 34f),
                            onValueChange = { v -> vm.previewSettings { it.copy(lyricFontSize = v.toDouble()) } },
                            onValueChangeFinished = { vm.persistCurrentSettings() },
                            valueRange = 16f..34f
                        )
                    }

                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("歌词行间距", style = MaterialTheme.typography.bodySmall)
                            Text(
                                "${settings.lyricLineGap.toInt()}dp",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.primary,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                        LiquidGlassSlider(
                            value = settings.lyricLineGap.toFloat().coerceIn(8f, 40f),
                            onValueChange = { v -> vm.previewSettings { it.copy(lyricLineGap = v.toDouble()) } },
                            onValueChangeFinished = { vm.persistCurrentSettings() },
                            valueRange = 8f..40f
                        )
                    }

                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("高亮行放大", style = MaterialTheme.typography.bodySmall)
                            Text(
                                "${"%.2f".format(settings.lyricActiveScale)}x",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.primary,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                        LiquidGlassSlider(
                            value = settings.lyricActiveScale.toFloat().coerceIn(1.0f, 1.25f),
                            onValueChange = { v -> vm.previewSettings { it.copy(lyricActiveScale = v.toDouble()) } },
                            onValueChangeFinished = { vm.persistCurrentSettings() },
                            valueRange = 1.0f..1.25f
                        )
                    }

                    val anchorOffset = settings.lyricAnchorOffset.toFloat().coerceIn(-0.20f, 0.30f)
                    val anchorLabel = when {
                        kotlin.math.abs(anchorOffset) < 0.01f -> "默认位置"
                        anchorOffset < 0f -> "偏高 -${(kotlin.math.abs(anchorOffset) * 100).toInt()}%"
                        else -> "偏低 +${(anchorOffset * 100).toInt()}%"
                    }
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("高亮行高度位置", style = MaterialTheme.typography.bodySmall)
                            Text(
                                anchorLabel,
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.primary,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                        LiquidGlassSlider(
                            value = anchorOffset,
                            onValueChange = { v ->
                                val stepped = kotlin.math.round(v * 50f) / 50f
                                vm.previewSettings { it.copy(lyricAnchorOffset = stepped.toDouble()) }
                            },
                            onValueChangeFinished = { vm.persistCurrentSettings() },
                            valueRange = -0.20f..0.30f
                        )
                    }

                    LiquidGlassDivider()

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("歌词对齐方式", style = MaterialTheme.typography.bodySmall)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            LiquidGlassChip(
                                selected = settings.lyricAlign != "left",
                                onClick = { vm.saveSettings(settings.copy(lyricAlign = "center")) },
                                label = "居中"
                            )
                            LiquidGlassChip(
                                selected = settings.lyricAlign == "left",
                                onClick = { vm.saveSettings(settings.copy(lyricAlign = "left")) },
                                label = "左对齐"
                            )
                        }
                    }

                    LiquidGlassDivider()

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        LiquidGlassButton(
                            onClick = { vm.setShowEqSheet(true) },
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 8.dp)
                        ) {
                            Text("打开 10 段均衡器 (${settings.eqPreset.uppercase()})")
                        }
                        LiquidGlassButton(
                            onClick = { vm.resetLyricStyle() },
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 8.dp)
                        ) {
                            Text("恢复默认排版")
                        }
                    }
                }
            }

            item {
                val fc = state.favoriteCache
                LiquidGlassSection(title = "收藏歌曲提前缓存") {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .padding(end = 12.dp),
                            verticalArrangement = Arrangement.spacedBy(2.dp)
                        ) {
                            Text("自动提前缓存已收藏/喜欢歌曲", style = MaterialTheme.typography.bodyMedium)
                            Text(
                                text = "以真实音乐文件保存；切换音源、取消收藏或不足45秒将自动清除",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        LiquidGlassSwitch(
                            checked = fc.enabled,
                            onCheckedChange = { vm.setAutoCacheFavorites(it) }
                        )
                    }

                    LiquidGlassDivider()

                    Text(
                        text = "缓存路径：${fc.displayPath}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        LiquidGlassButton(onClick = { cacheDirPickerLauncher.launch(null) }) {
                            Text("选择路径")
                        }
                        if (fc.customTreeUri != null) {
                            LiquidGlassButton(onClick = { vm.setFavoriteCacheTreeUri(null) }) {
                                Text("恢复默认路径")
                            }
                        }
                    }

                    LiquidGlassDivider()

                    Text(
                        text = "已缓存：${fc.cachedCount} / ${state.favorites.count { it.source != "local" }} 首 (${formatBytes(fc.totalBytes)})",
                        style = MaterialTheme.typography.bodySmall
                    )

                    if (fc.isSyncing && fc.syncingTotal > 0) {
                        val frac = (fc.syncingDone.toFloat() / fc.syncingTotal.toFloat()).coerceIn(0f, 1f)
                        LinearProgressIndicator(
                            progress = { frac },
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(6.dp)
                                .clip(CircleShape)
                        )
                        Text(
                            text = "正在缓存 (${fc.syncingDone}/${fc.syncingTotal})：${fc.syncingTrackName.orEmpty()}",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        LiquidGlassButton(
                            onClick = { vm.syncFavoritesCacheNow() },
                            enabled = !fc.isSyncing,
                            accent = true
                        ) {
                            Text(if (fc.isSyncing) "缓存中…" else "立即同步缓存")
                        }
                        LiquidGlassButton(
                            onClick = { vm.scanExistingFavoriteCache() },
                            enabled = !fc.isSyncing
                        ) {
                            Text("识别已有缓存")
                        }
                        LiquidGlassButton(onClick = { vm.clearFavoriteCache() }) {
                            Text("清空喜欢缓存")
                        }
                    }

                    if (fc.unrecognizedKeys.isNotEmpty()) {
                        LiquidGlassDivider()
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = "已过滤无法识别(<45s)曲目：${fc.unrecognizedKeys.size} 首",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.error,
                                modifier = Modifier.weight(1f)
                            )
                            LiquidGlassButton(
                                onClick = { vm.clearUnrecognizedMarks() },
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                            ) {
                                Text("清除标记", style = MaterialTheme.typography.labelMedium)
                            }
                        }
                    }
                }
            }

            item {
                val cs = state.cacheStats
                LiquidGlassSection(title = "存储与普通缓存") {
                    Text(
                        text = "在线试听缓存：${cs?.audioCount ?: 0} 首 (${formatBytes((cs?.audioBytes ?: 0UL).toLong())})",
                        style = MaterialTheme.typography.bodySmall
                    )
                    Text(
                        text = "歌词缓存：${cs?.lyricCount ?: 0} 首 (${formatBytes((cs?.lyricBytes ?: 0UL).toLong())})",
                        style = MaterialTheme.typography.bodySmall
                    )
                    LiquidGlassDivider()
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        LiquidGlassButton(onClick = { vm.clearCache("all") }) {
                            Text("清空普通缓存")
                        }
                        if ((cs?.libraryDownloadCount ?: 0UL) > 0UL) {
                            LiquidGlassButton(onClick = { vm.clearCache("library_downloads") }) {
                                Text("清理旧版曲库缓存")
                            }
                        }
                    }
                }
            }

            item {
                LiquidGlassSection(
                    title = "备份与 WebDAV 同步",
                    subtitle = "坚果云兼容 · 支持本地 JSON 导出与恢复"
                ) {
                    LiquidGlassTextField(
                        value = webdavUrl,
                        onValueChange = { webdavUrl = it },
                        label = "服务器地址",
                        placeholder = "https://dav.jianguoyun.com/dav/",
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    LiquidGlassTextField(
                        value = webdavUser,
                        onValueChange = { webdavUser = it },
                        label = "用户名（邮箱）",
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    LiquidGlassTextField(
                        value = webdavPass,
                        onValueChange = { webdavPass = it },
                        label = "应用专用密码",
                        visualTransformation = PasswordVisualTransformation(),
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    LiquidGlassTextField(
                        value = webdavPath,
                        onValueChange = { webdavPath = it },
                        label = "远程路径",
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )

                    val cfg = FfiWebDavConfig(webdavUrl, webdavUser, webdavPass, webdavPath)

                    LiquidGlassDivider(modifier = Modifier.padding(vertical = 2.dp))

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("恢复模式", style = MaterialTheme.typography.bodySmall)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            LiquidGlassChip(
                                selected = mergeRestore,
                                onClick = { mergeRestore = true },
                                label = "合并去重"
                            )
                            LiquidGlassChip(
                                selected = !mergeRestore,
                                onClick = { mergeRestore = false },
                                label = "覆盖替换"
                            )
                        }
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        LiquidGlassButton(onClick = { vm.testWebDav(cfg) { webdavMsg = it } }) {
                            Text("测试")
                        }
                        LiquidGlassButton(
                            onClick = { vm.uploadWebDav(cfg) { webdavMsg = it } },
                            accent = true
                        ) {
                            Text("上传")
                        }
                        LiquidGlassButton(onClick = { vm.downloadWebDav(cfg, mergeRestore) { webdavMsg = it } }) {
                            Text("拉取恢复")
                        }
                    }

                    if (webdavMsg.isNotEmpty()) {
                        Text(
                            text = webdavMsg,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }

                    LiquidGlassDivider(modifier = Modifier.padding(vertical = 2.dp))

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        LiquidGlassButton(onClick = { exportLauncher.launch("aria-backup.json") }) {
                            Text("导出 JSON")
                        }
                        LiquidGlassButton(onClick = { importLauncher.launch(arrayOf("application/json", "*/*")) }) {
                            Text("导入 JSON")
                        }
                    }
                }
            }

            item {
                val curVer = state.appVersion.ifBlank { "1.6.3" }
                LiquidGlassSection {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        AriaBrandBadge(size = 44.dp)
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = "Aria · 软件更新与关于",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.SemiBold
                            )
                            Text(
                                text = "当前版本：v$curVer",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        LiquidGlassButton(
                            onClick = { vm.checkForUpdates(silent = false) },
                            enabled = !state.isCheckingUpdate && !state.isDownloadingUpdate
                        ) {
                            if (state.isCheckingUpdate) {
                                CircularProgressIndicator(modifier = Modifier.size(14.dp), strokeWidth = 2.dp)
                                Spacer(Modifier.width(6.dp))
                                Text("检查中")
                            } else {
                                Text("检查更新")
                            }
                        }
                        LiquidGlassButton(onClick = { vm.openReleasePage() }) {
                            Text("发布页")
                        }
                    }

                    val upd = state.updateInfo
                    if (upd != null) {
                        LiquidGlassDivider(modifier = Modifier.padding(vertical = 2.dp))
                        if (upd.hasUpdate) {
                            val sizeLabel = if (upd.assetSize > 0L) " (${formatBytes(upd.assetSize)})" else ""
                            Text(
                                text = "发现新版本 v${upd.latestVersion}${upd.assetName?.let { " · $it$sizeLabel" } ?: ""}",
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.SemiBold,
                                color = MaterialTheme.colorScheme.primary
                            )
                            if (upd.releaseNotes.isNotBlank()) {
                                Text(
                                    text = upd.releaseNotes,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            val prog = state.updateDownloadProgress
                            if (state.isDownloadingUpdate && prog != null) {
                                LinearProgressIndicator(
                                    progress = { prog.coerceIn(0f, 1f) },
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(6.dp)
                                        .clip(CircleShape)
                                )
                                Text(
                                    text = "正在下载更新包 ${(prog * 100).toInt()}%…",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                LiquidGlassButton(
                                    onClick = { vm.downloadAndInstallUpdate() },
                                    enabled = !state.isDownloadingUpdate,
                                    accent = true
                                ) {
                                    Text(
                                        when {
                                            state.isDownloadingUpdate -> "下载中..."
                                            !state.downloadedApkPath.isNullOrBlank() -> "立即安装 APK"
                                            !upd.downloadUrl.isNullOrBlank() -> "下载并安装更新"
                                            else -> "前往下载页"
                                        }
                                    )
                                }
                                LiquidGlassButton(onClick = { vm.openReleasePage(upd.htmlUrl) }) {
                                    Text("浏览器下载")
                                }
                            }
                        } else {
                            Text(
                                text = "当前已是最新版本 (v${upd.currentVersion})",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.primary
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun AriaBrandBadge(size: androidx.compose.ui.unit.Dp = 44.dp) {
    Box(
        modifier = Modifier
            .size(size)
            .clip(androidx.compose.foundation.shape.RoundedCornerShape(size * 0.25f))
            .background(Color.White)
            .padding(size * 0.14f),
        contentAlignment = Alignment.Center
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val s = kotlin.math.min(this.size.width, this.size.height) / 300f
            val shiftX = 6f
            val red = Color(0xFFFF0000)
            val stroke = Stroke(width = 24f * s, cap = StrokeCap.Round, join = StrokeJoin.Round)

            fun p(x: Float, y: Float) = Offset((x + shiftX) * s, y * s)

            drawCircle(color = red, radius = 12f * s, center = p(46f, 150f))
            drawLine(color = red, start = p(80f, 126f), end = p(80f, 174f), strokeWidth = 24f * s, cap = StrokeCap.Round)
            drawLine(color = red, start = p(114f, 92f), end = p(114f, 208f), strokeWidth = 24f * s, cap = StrokeCap.Round)
            drawLine(color = red, start = p(148f, 162f), end = p(201f, 109f), strokeWidth = 24f * s, cap = StrokeCap.Round)

            val path = Path().apply {
                val p0 = p(178f, 214f)
                moveTo(p0.x, p0.y)
                lineTo(p(148f, 244f).x, p(148f, 244f).y)
                lineTo(p(148f, 56f).x, p(148f, 56f).y)
                lineTo(p(242f, 150f).x, p(242f, 150f).y)
                lineTo(p(216f, 176f).x, p(216f, 176f).y)
            }
            drawPath(path = path, color = red, style = stroke)
        }
    }
}
