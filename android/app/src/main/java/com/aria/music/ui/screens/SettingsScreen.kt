package com.aria.music.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.aria.music.data.formatBytes
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import uniffi.aria_uniffi.FfiWebDavConfig

private val THEME_MODES = listOf("dark" to "深色", "light" to "浅色", "system" to "跟随系统")
private val ACCENTS = listOf("indigo" to "靛紫", "blue" to "海蓝", "pink" to "品红", "orange" to "琥珀", "green" to "翠绿", "teal" to "青碧", "purple" to "紫罗兰")
private val QUALITIES = listOf("128k" to "标准 128k", "320k" to "高品 320k", "flac" to "无损 FLAC", "flac24bit" to "母带 Hi-Res")

@Composable
fun SettingsScreen(state: AriaUiState, vm: AriaViewModel) {
    val settings = state.settings ?: return
    val context = LocalContext.current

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

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Spacer(Modifier.height(12.dp))
            Text("设置", style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold)
        }

        item {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("外观主题", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(THEME_MODES) { (id, label) ->
                            FilterChip(
                                selected = settings.themeMode == id,
                                onClick = { vm.saveSettings(settings.copy(themeMode = id)) },
                                label = { Text(label) }
                            )
                        }
                    }
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(ACCENTS) { (id, label) ->
                            FilterChip(
                                selected = settings.accentColor == id,
                                onClick = { vm.saveSettings(settings.copy(accentColor = id)) },
                                label = { Text(label) }
                            )
                        }
                    }
                }
            }
        }

        item {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("音质与歌词", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        items(QUALITIES) { (id, label) ->
                            FilterChip(
                                selected = settings.quality == id,
                                onClick = { vm.saveSettings(settings.copy(quality = id)) },
                                label = { Text(label) }
                            )
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("显示双语翻译歌词")
                        Switch(
                            checked = settings.showTranslation,
                            onCheckedChange = { vm.saveSettings(settings.copy(showTranslation = it)) }
                        )
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("黑胶唱片封面模式")
                        Switch(
                            checked = settings.npCoverMode == "vinyl",
                            onCheckedChange = { vm.saveSettings(settings.copy(npCoverMode = if (it) "vinyl" else "square")) }
                        )
                    }
                    Text("歌词字号: ${settings.lyricFontSize.toInt()}sp", style = MaterialTheme.typography.bodySmall)
                    Slider(
                        value = settings.lyricFontSize.toFloat().coerceIn(16f, 34f),
                        onValueChange = { v -> vm.previewSettings { it.copy(lyricFontSize = v.toDouble()) } },
                        onValueChangeFinished = { vm.persistCurrentSettings() },
                        valueRange = 16f..34f
                    )
                    Text("歌词行间距: ${settings.lyricLineGap.toInt()}dp", style = MaterialTheme.typography.bodySmall)
                    Slider(
                        value = settings.lyricLineGap.toFloat().coerceIn(8f, 40f),
                        onValueChange = { v -> vm.previewSettings { it.copy(lyricLineGap = v.toDouble()) } },
                        onValueChangeFinished = { vm.persistCurrentSettings() },
                        valueRange = 8f..40f
                    )
                    Text("高亮行放大: ${"%.2f".format(settings.lyricActiveScale)}x", style = MaterialTheme.typography.bodySmall)
                    Slider(
                        value = settings.lyricActiveScale.toFloat().coerceIn(1.0f, 1.25f),
                        onValueChange = { v -> vm.previewSettings { it.copy(lyricActiveScale = v.toDouble()) } },
                        onValueChangeFinished = { vm.persistCurrentSettings() },
                        valueRange = 1.0f..1.25f
                    )
                    val anchorOffset = settings.lyricAnchorOffset.toFloat().coerceIn(-0.20f, 0.30f)
                    val anchorLabel = when {
                        kotlin.math.abs(anchorOffset) < 0.01f -> "默认位置"
                        anchorOffset < 0f -> "偏高 -${(kotlin.math.abs(anchorOffset) * 100).toInt()}%"
                        else -> "偏低 +${(anchorOffset * 100).toInt()}%"
                    }
                    Text("高亮行高度位置: $anchorLabel", style = MaterialTheme.typography.bodySmall)
                    Slider(
                        value = anchorOffset,
                        onValueChange = { v ->
                            val stepped = kotlin.math.round(v * 50f) / 50f
                            vm.previewSettings { it.copy(lyricAnchorOffset = stepped.toDouble()) }
                        },
                        onValueChangeFinished = { vm.persistCurrentSettings() },
                        valueRange = -0.20f..0.30f
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("歌词对齐方式", style = MaterialTheme.typography.bodySmall)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            FilterChip(
                                selected = settings.lyricAlign != "left",
                                onClick = { vm.saveSettings(settings.copy(lyricAlign = "center")) },
                                label = { Text("居中") }
                            )
                            FilterChip(
                                selected = settings.lyricAlign == "left",
                                onClick = { vm.saveSettings(settings.copy(lyricAlign = "left")) },
                                label = { Text("左对齐") }
                            )
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        OutlinedButton(onClick = { vm.setShowEqSheet(true) }) {
                            Text("打开 10 段均衡器 (${settings.eqPreset.uppercase()})")
                        }
                        TextButton(onClick = { vm.resetLyricStyle() }) {
                            Text("恢复默认排版")
                        }
                    }
                }
            }
        }

        item {
            val fc = state.favoriteCache
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("收藏歌曲提前缓存", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("自动提前缓存已收藏/喜欢歌曲")
                            Text(
                                "以真实音乐文件保存；切换音源、取消收藏或不足45秒将自动清除",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        Switch(
                            checked = fc.enabled,
                            onCheckedChange = { vm.setAutoCacheFavorites(it) }
                        )
                    }
                    Text(
                        text = "缓存路径：${fc.displayPath}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = { cacheDirPickerLauncher.launch(null) }) {
                            Text("选择路径")
                        }
                        if (fc.customTreeUri != null) {
                            TextButton(onClick = { vm.setFavoriteCacheTreeUri(null) }) {
                                Text("恢复默认路径")
                            }
                        }
                    }
                    Text(
                        text = "已缓存：${fc.cachedCount} / ${state.favorites.count { it.source != "local" }} 首 (${formatBytes(fc.totalBytes)})",
                        style = MaterialTheme.typography.bodySmall
                    )
                    if (fc.isSyncing && fc.syncingTotal > 0) {
                        val frac = (fc.syncingDone.toFloat() / fc.syncingTotal.toFloat()).coerceIn(0f, 1f)
                        LinearProgressIndicator(progress = { frac }, modifier = Modifier.fillMaxWidth())
                        Text(
                            text = "正在缓存 (${fc.syncingDone}/${fc.syncingTotal})：${fc.syncingTrackName.orEmpty()}",
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.primary
                        )
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            onClick = { vm.syncFavoritesCacheNow() },
                            enabled = !fc.isSyncing
                        ) {
                            Text(if (fc.isSyncing) "缓存中…" else "立即同步缓存")
                        }
                        OutlinedButton(onClick = { vm.clearFavoriteCache() }) {
                            Text("清空喜欢缓存")
                        }
                    }
                    if (fc.unrecognizedKeys.isNotEmpty()) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = "已过滤无法识别(<45s)曲目：${fc.unrecognizedKeys.size} 首",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.error
                            )
                            TextButton(onClick = { vm.clearUnrecognizedMarks() }) {
                                Text("清除标记")
                            }
                        }
                    }
                }
            }
        }

        item {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("存储与普通缓存", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    val cs = state.cacheStats
                    Text(
                        "在线试听缓存：${cs?.audioCount ?: 0} 首 (${formatBytes((cs?.audioBytes ?: 0UL).toLong())})",
                        style = MaterialTheme.typography.bodySmall
                    )
                    Text(
                        "歌词缓存：${cs?.lyricCount ?: 0} 首 (${formatBytes((cs?.lyricBytes ?: 0UL).toLong())})",
                        style = MaterialTheme.typography.bodySmall
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = { vm.clearCache("all") }) { Text("清空普通缓存") }
                        if ((cs?.libraryDownloadCount ?: 0UL) > 0UL) {
                            OutlinedButton(onClick = { vm.clearCache("library_downloads") }) { Text("清理旧版曲库缓存") }
                        }
                    }
                }
            }
        }

        item {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("备份与 WebDAV 同步（坚果云兼容）", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    OutlinedTextField(value = webdavUrl, onValueChange = { webdavUrl = it }, label = { Text("服务器地址") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                    OutlinedTextField(value = webdavUser, onValueChange = { webdavUser = it }, label = { Text("用户名（邮箱）") }, singleLine = true, modifier = Modifier.fillMaxWidth())
                    OutlinedTextField(
                        value = webdavPass,
                        onValueChange = { webdavPass = it },
                        label = { Text("应用专用密码") },
                        visualTransformation = PasswordVisualTransformation(),
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    OutlinedTextField(value = webdavPath, onValueChange = { webdavPath = it }, label = { Text("远程路径") }, singleLine = true, modifier = Modifier.fillMaxWidth())

                    val cfg = FfiWebDavConfig(webdavUrl, webdavUser, webdavPass, webdavPath)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text("恢复模式", style = MaterialTheme.typography.bodySmall)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            FilterChip(
                                selected = mergeRestore,
                                onClick = { mergeRestore = true },
                                label = { Text("合并去重") }
                            )
                            FilterChip(
                                selected = !mergeRestore,
                                onClick = { mergeRestore = false },
                                label = { Text("覆盖替换") }
                            )
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = { vm.testWebDav(cfg) { webdavMsg = it } }) { Text("测试") }
                        Button(onClick = { vm.uploadWebDav(cfg) { webdavMsg = it } }) { Text("上传") }
                        OutlinedButton(onClick = { vm.downloadWebDav(cfg, mergeRestore) { webdavMsg = it } }) { Text("拉取恢复") }
                    }
                    if (webdavMsg.isNotEmpty()) {
                        Text(webdavMsg, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary)
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedButton(onClick = { exportLauncher.launch("aria-backup.json") }) { Text("导出 JSON") }
                        OutlinedButton(onClick = { importLauncher.launch(arrayOf("application/json", "*/*")) }) { Text("导入 JSON") }
                    }
                }
            }
        }

        item {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    val curVer = state.appVersion.ifBlank { "1.3.0" }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("软件更新与关于", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                            Text(
                                "当前版本：v$curVer",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedButton(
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
                            TextButton(onClick = { vm.openReleasePage() }) {
                                Text("发布页")
                            }
                        }
                    }

                    val upd = state.updateInfo
                    if (upd != null) {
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
                                    modifier = Modifier.fillMaxWidth()
                                )
                                Text(
                                    text = "正在下载更新包 ${(prog * 100).toInt()}%…",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Button(
                                    onClick = { vm.downloadAndInstallUpdate() },
                                    enabled = !state.isDownloadingUpdate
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
                                OutlinedButton(onClick = { vm.openReleasePage(upd.htmlUrl) }) {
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

        item { Spacer(Modifier.height(80.dp)) }
    }
}
