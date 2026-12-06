@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package com.aria.music.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.CloudSync
import androidx.compose.material.icons.rounded.Keyboard
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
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
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.aria.music.data.formatBytes
import com.aria.music.data.sourceLabel
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassChip
import com.aria.music.ui.liquidglass.LiquidGlassDivider
import com.aria.music.ui.liquidglass.LiquidGlassSearchBar
import com.aria.music.ui.liquidglass.LiquidGlassSection
import com.aria.music.ui.liquidglass.LiquidGlassSlider
import com.aria.music.ui.liquidglass.LiquidGlassSwitch
import com.aria.music.ui.liquidglass.LiquidGlassTextField
import com.aria.music.ui.liquidglass.LiquidGlassTopHeader
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.liquidglass.liquidGlassSurface
import com.aria.music.ui.theme.accentColorLabel
import com.aria.music.ui.theme.normalizeAccentKey
import com.aria.music.ui.theme.resolveAccentColor
import kotlinx.coroutines.launch
import uniffi.aria_uniffi.FfiAppSettings
import uniffi.aria_uniffi.FfiWebDavConfig

private enum class SettingsCategory(val label: String, val icon: ImageVector) {
    AUDIO("常规与音频", Icons.Rounded.Tune),
    STORAGE("缓存与存储", Icons.Rounded.Storage),
    APPEARANCE("外观与歌词", Icons.Rounded.Palette),
    BACKUP("备份与云同步", Icons.Rounded.CloudSync),
    ABOUT("快捷键与关于", Icons.Rounded.Keyboard)
}

private data class SettingsSearchEntry(
    val category: SettingsCategory,
    val title: String,
    val subtitle: String,
    val keywords: String
)

private val SETTINGS_SEARCH_ENTRIES = listOf(
    SettingsSearchEntry(SettingsCategory.AUDIO, "默认音质", "播放音质与下载音质偏好", "128k 320k flac 无损 Hi-Res 母带 音质"),
    SettingsSearchEntry(SettingsCategory.AUDIO, "默认搜索音源", "聚合搜索默认平台", "音源 网易云 QQ 酷我 酷狗 搜索"),
    SettingsSearchEntry(SettingsCategory.AUDIO, "均衡器", "10 段 EQ 音效调节", "EQ 均衡器 音效 频段"),
    SettingsSearchEntry(SettingsCategory.AUDIO, "列表每页数量", "搜索与分页列表单页曲目数", "分页 20 50 100 200 数量"),
    SettingsSearchEntry(SettingsCategory.AUDIO, "下载目录", "本地下载歌曲保存路径", "下载 路径 文件夹 保存"),
    SettingsSearchEntry(SettingsCategory.STORAGE, "普通缓存", "启用在线试听音频与歌词缓存", "缓存 自动 预缓存 下一首 收藏 保护 上限"),
    SettingsSearchEntry(SettingsCategory.STORAGE, "曲库歌曲自动离线缓存", "将曲库歌曲保存为离线缓存", "曲库 离线 缓存"),
    SettingsSearchEntry(SettingsCategory.STORAGE, "存储占用与清理", "查看并清空普通缓存与旧版缓存", "清理 占用 音频 歌词"),
    SettingsSearchEntry(SettingsCategory.STORAGE, "收藏歌曲提前缓存", "独立缓存目录、同步与识别缓存", "收藏 喜欢 提前 缓存 路径 同步"),
    SettingsSearchEntry(SettingsCategory.APPEARANCE, "外观主题与强调色", "深色、浅色、跟随系统与主题色", "深色 浅色 跟随系统 强调色 主题"),
    SettingsSearchEntry(SettingsCategory.APPEARANCE, "封面模式与背景动效", "方形封面/黑胶唱片、流体极光动效", "封面 黑胶 流体 极光 漩涡 脉冲 棱镜 速度 强度"),
    SettingsSearchEntry(SettingsCategory.APPEARANCE, "歌词排版与翻译", "字号、行距、缩放、柔焦、对齐与双语翻译", "歌词 字号 行间距 放大 压暗 柔焦 高度 对齐 翻译"),
    SettingsSearchEntry(SettingsCategory.BACKUP, "本地备份", "导出或导入 JSON 快照", "导出 导入 JSON 备份 恢复"),
    SettingsSearchEntry(SettingsCategory.BACKUP, "WebDAV 云同步", "坚果云兼容上传与拉取恢复", "WebDAV 坚果云 同步 服务器 密码 合并 覆盖"),
    SettingsSearchEntry(SettingsCategory.ABOUT, "快捷键与操作", "返回键、Aa 歌词设置与快捷操作", "快捷键 操作 返回"),
    SettingsSearchEntry(SettingsCategory.ABOUT, "软件更新与关于", "检查 GitHub 新版本并下载安装", "更新 版本 下载 APK GitHub 关于"),
)

private val THEME_MODES = listOf("dark" to "深色", "light" to "浅色", "system" to "跟随系统")
private val ACCENTS = listOf("indigo" to "靛紫", "blue" to "海蓝", "pink" to "品红", "orange" to "琥珀", "green" to "翠绿", "teal" to "青碧", "purple" to "紫罗兰")
private val QUALITIES = listOf("128k" to "标准 128k", "320k" to "高品 320k", "flac" to "无损 FLAC", "flac24bit" to "母带 Hi-Res")
private val SOURCES = listOf("all" to "全部音源", "wy" to "网易云", "tx" to "QQ 音乐", "kw" to "酷我", "kg" to "酷狗")
private val CACHE_LIMITS = listOf("256" to "256 MB", "512" to "512 MB", "1024" to "1 GB", "2048" to "2 GB", "4096" to "4 GB", "0" to "无限制")
private val PAGE_SIZES = listOf(20U, 50U, 100U, 200U)
private val BACKGROUND_EFFECTS = listOf("fluid" to "流体", "aurora" to "极光", "vortex" to "漩涡", "pulse" to "脉冲", "prism" to "棱镜")

@Composable
fun SettingsScreen(state: AriaUiState, vm: AriaViewModel) {
    val context = LocalContext.current
    val settings = state.settings
    val bottomPad = LocalLiquidContentPadding.current.calculateBottomPadding()
    val wideScreen = LocalConfiguration.current.screenWidthDp >= 1000
    var selectedCategory by rememberSaveable { mutableStateOf(SettingsCategory.AUDIO.ordinal) }
    var settingsQuery by rememberSaveable { mutableStateOf("") }
    val tabRowState = rememberLazyListState()
    val scope = rememberCoroutineScope()

    var webdavUrl by remember(settings?.webdavUrl) { mutableStateOf(settings?.webdavUrl.orEmpty()) }
    var webdavUser by remember(settings?.webdavUsername) { mutableStateOf(settings?.webdavUsername.orEmpty()) }
    var webdavPass by remember(settings?.webdavPassword) { mutableStateOf(settings?.webdavPassword.orEmpty()) }
    var webdavPath by remember(settings?.webdavRemotePath) { mutableStateOf(settings?.webdavRemotePath.orEmpty()) }
    var mergeRestore by remember { mutableStateOf(true) }
    var webdavMsg by remember { mutableStateOf("") }
    var pendingConfirmation by remember { mutableStateOf<Pair<String, () -> Unit>?>(null) }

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
                if (mergeRestore) vm.importBackupJson(json, true)
                else pendingConfirmation = "覆盖替换恢复？" to { vm.importBackupJson(json, false) }
            }
        }
    }
    val cacheDirPickerLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri: Uri? ->
        if (uri != null) {
            runCatching { context.contentResolver.takePersistableUriPermission(uri, android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION) }
            vm.setFavoriteCacheTreeUri(uri)
        }
    }
    val downloadDirPickerLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri: Uri? ->
        if (uri != null && settings != null) {
            runCatching { context.contentResolver.takePersistableUriPermission(uri, android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION) }
            vm.saveSettings(settings.copy(downloadDir = uri.toString()))
        }
    }

    Column(modifier = Modifier.fillMaxSize().imePadding()) {
        LiquidGlassTopHeader(title = "设置", subtitle = "音频、存储、外观、备份与关于")
        LiquidGlassSearchBar(
            query = settingsQuery,
            onQueryChange = { settingsQuery = it },
            placeholder = "搜索设置项",
            modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 10.dp)
        )
        if (settings == null) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    CircularProgressIndicator()
                    Text("正在加载设置…", color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text("若长时间未加载，请返回后重试", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            return
        }

        pendingConfirmation?.let { (title, action) ->
            AlertDialog(
                onDismissRequest = { pendingConfirmation = null },
                containerColor = MaterialTheme.colorScheme.surface,
                titleContentColor = MaterialTheme.colorScheme.onSurface,
                textContentColor = MaterialTheme.colorScheme.onSurfaceVariant,
                title = { Text(title) },
                text = { Text("此操作可能移除本地数据，且无法撤销。请确认后继续。") },
                confirmButton = {
                    TextButton(onClick = {
                        pendingConfirmation = null
                        action()
                    }) { Text("确认", color = MaterialTheme.colorScheme.error) }
                },
                dismissButton = {
                    TextButton(onClick = { pendingConfirmation = null }) { Text("取消") }
                }
            )
        }

        val content: @Composable (SettingsCategory) -> Unit = { category ->
            SettingsCategoryList(
                category = category,
                state = state,
                settings = settings,
                vm = vm,
                bottomPad = bottomPad,
                webdavUrl = webdavUrl,
                webdavUser = webdavUser,
                webdavPass = webdavPass,
                webdavPath = webdavPath,
                mergeRestore = mergeRestore,
                webdavMsg = webdavMsg,
                onWebdavUrl = { webdavUrl = it },
                onWebdavUser = { webdavUser = it },
                onWebdavPass = { webdavPass = it },
                onWebdavPath = { webdavPath = it },
                onMergeRestore = { mergeRestore = it },
                onWebdavMessage = { webdavMsg = it },
                onPickCacheDir = { cacheDirPickerLauncher.launch(null) },
                onPickDownloadDir = { downloadDirPickerLauncher.launch(settings.downloadDir.takeIf { it.isNotBlank() }?.let(Uri::parse)) },
                onExport = { exportLauncher.launch("aria-backup.json") },
                onImport = { importLauncher.launch(arrayOf("application/json", "*/*")) },
                onConfirm = { title, action -> pendingConfirmation = title to action }
            )
        }

        val queryLower = settingsQuery.trim().lowercase()
        val matchedEntries = remember(queryLower) {
            if (queryLower.isEmpty()) emptyList()
            else SETTINGS_SEARCH_ENTRIES.filter { entry ->
                entry.title.lowercase().contains(queryLower) ||
                    entry.subtitle.lowercase().contains(queryLower) ||
                    entry.category.label.lowercase().contains(queryLower) ||
                    entry.keywords.lowercase().contains(queryLower)
            }
        }

        if (queryLower.isNotEmpty()) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = bottomPad + 20.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                item {
                    Text(
                        text = if (matchedEntries.isEmpty()) "未找到匹配的设置项" else "找到 ${matchedEntries.size} 项设置",
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(horizontal = 4.dp, vertical = 2.dp)
                    )
                }
                items(matchedEntries) { entry ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(16.dp))
                            .liquidGlassSurface(shape = RoundedCornerShape(16.dp))
                            .clickable {
                                selectedCategory = entry.category.ordinal
                                settingsQuery = ""
                            }
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        Icon(
                            imageVector = entry.category.icon,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(20.dp)
                        )
                        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = entry.title,
                                style = MaterialTheme.typography.bodyMedium,
                                fontWeight = FontWeight.SemiBold
                            )
                            Text(
                                text = "${entry.category.label} · ${entry.subtitle}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
        } else if (wideScreen) {
            val selected = SettingsCategory.entries.getOrElse(selectedCategory) { SettingsCategory.AUDIO }
            Row(Modifier.fillMaxSize()) {
                SettingsCategoryRail(
                    selected = selected,
                    onSelect = { selectedCategory = it.ordinal },
                    modifier = Modifier.width(220.dp).fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)
                )
                Box(Modifier.weight(1f).fillMaxSize(), contentAlignment = Alignment.TopCenter) {
                    Box(Modifier.widthIn(max = 760.dp).fillMaxSize()) { content(selected) }
                }
            }
        } else {
            val selected = SettingsCategory.entries.getOrElse(selectedCategory) { SettingsCategory.AUDIO }
            val pagerState = rememberPagerState(initialPage = selectedCategory.coerceIn(0, 4)) { SettingsCategory.entries.size }
            LazyRow(
                state = tabRowState,
                contentPadding = PaddingValues(horizontal = 16.dp, vertical = 2.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                itemsIndexed(SettingsCategory.entries) { idx, category ->
                    LiquidGlassChip(
                        selected = category == selected,
                        onClick = {
                            selectedCategory = idx
                            scope.launch { pagerState.animateScrollToPage(idx) }
                        },
                        label = category.label
                    )
                }
            }
            Spacer(Modifier.height(6.dp))
            LaunchedEffect(pagerState.currentPage) {
                selectedCategory = pagerState.currentPage
                tabRowState.animateScrollToItem(pagerState.currentPage)
            }
            HorizontalPager(state = pagerState, modifier = Modifier.fillMaxWidth().weight(1f)) { page ->
                content(SettingsCategory.entries[page])
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SettingsCategoryRail(selected: SettingsCategory, onSelect: (SettingsCategory) -> Unit, modifier: Modifier = Modifier) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SettingsCategory.entries.forEach { category ->
            val active = category == selected
            Row(
                modifier = Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp))
                    .background(if (active) MaterialTheme.colorScheme.primary.copy(alpha = 0.18f) else Color.Transparent)
                    .clickable(role = androidx.compose.ui.semantics.Role.Tab) { onSelect(category) }
                    .padding(horizontal = 14.dp, vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Icon(category.icon, contentDescription = null, tint = if (active) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant)
                Text(category.label, color = if (active) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface, fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal)
            }
        }
    }
}

@Composable
private fun SettingsCategoryList(
    category: SettingsCategory,
    state: AriaUiState,
    settings: FfiAppSettings,
    vm: AriaViewModel,
    bottomPad: androidx.compose.ui.unit.Dp,
    webdavUrl: String,
    webdavUser: String,
    webdavPass: String,
    webdavPath: String,
    mergeRestore: Boolean,
    webdavMsg: String,
    onWebdavUrl: (String) -> Unit,
    onWebdavUser: (String) -> Unit,
    onWebdavPass: (String) -> Unit,
    onWebdavPath: (String) -> Unit,
    onMergeRestore: (Boolean) -> Unit,
    onWebdavMessage: (String) -> Unit,
    onPickCacheDir: () -> Unit,
    onPickDownloadDir: () -> Unit,
    onExport: () -> Unit,
    onImport: () -> Unit,
    onConfirm: (String, () -> Unit) -> Unit
) {
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 8.dp, bottom = bottomPad + 20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        when (category) {
            SettingsCategory.AUDIO -> audioSettings(settings, vm, onPickDownloadDir)
            SettingsCategory.STORAGE -> storageSettings(state, settings, vm, onPickCacheDir, onConfirm)
            SettingsCategory.APPEARANCE -> appearanceSettings(settings, vm)
            SettingsCategory.BACKUP -> backupSettings(settings, vm, webdavUrl, webdavUser, webdavPass, webdavPath, mergeRestore, webdavMsg, onWebdavUrl, onWebdavUser, onWebdavPass, onWebdavPath, onMergeRestore, onWebdavMessage, onExport, onImport, onConfirm)
            SettingsCategory.ABOUT -> aboutSettings(state, vm)
        }
    }
}

private fun androidx.compose.foundation.lazy.LazyListScope.audioSettings(
    settings: FfiAppSettings,
    vm: AriaViewModel,
    onPickDownloadDir: () -> Unit
) {
    item {
        LiquidGlassSection(title = "音质与默认音源", subtitle = "播放音质与搜索默认来源") {
            SettingsChips(QUALITIES, settings.quality, label = "默认音质") { vm.saveSettings(settings.copy(quality = it)) }
            LiquidGlassDivider()
            SettingsChips(SOURCES, settings.defaultSource, label = "默认搜索音源") { vm.saveSettings(settings.copy(defaultSource = it)) }
            LiquidGlassDivider()
                    Text("默认搜索音源：${sourceLabel(settings.defaultSource)}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            LiquidGlassButton(onClick = { vm.setShowEqSheet(true) }) { Text("打开均衡器 (${settings.eqPreset.uppercase()})") }
        }
    }
    item {
        LiquidGlassSection(title = "列表与下载") {
            SettingsChips(PAGE_SIZES.map { it.toString() to "${it} 条" }, settings.pageSize.toString(), label = "列表每页数量", hint = "用于搜索结果及支持分页的列表") {
                vm.saveSettings(settings.copy(pageSize = it.toUInt()))
            }
            LiquidGlassDivider()
            Text("下载目录", style = MaterialTheme.typography.bodyMedium)
            Text(settings.downloadDir.ifBlank { "未设置，使用应用默认目录" }, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassButton(onClick = onPickDownloadDir) { Text("选择下载目录") }
                if (settings.downloadDir.isNotBlank()) {
                    LiquidGlassButton(onClick = { vm.saveSettings(settings.copy(downloadDir = "")) }) { Text("恢复默认目录") }
                }
            }
        }
    }
}

private fun androidx.compose.foundation.lazy.LazyListScope.storageSettings(
    state: AriaUiState,
    settings: FfiAppSettings,
    vm: AriaViewModel,
    onPickCacheDir: () -> Unit,
    onConfirm: (String, () -> Unit) -> Unit
) {
    item {
        LiquidGlassSection(title = "普通缓存", subtitle = "在线试听音频与歌词缓存") {
            SettingsSwitch("启用普通缓存", "关闭后不再写入新的试听缓存", settings.cacheEnabled) { vm.saveSettings(settings.copy(cacheEnabled = it)) }
            LiquidGlassDivider()
            SettingsSwitch("预缓存下一首", "播放当前歌曲时提前缓存下一首", settings.prefetchNext, settings.cacheEnabled) { vm.saveSettings(settings.copy(prefetchNext = it)) }
            LiquidGlassDivider()
            SettingsSwitch("收藏/歌单缓存保护", "清理普通缓存时保留收藏与歌单缓存", settings.protectFavoriteCache) { vm.saveSettings(settings.copy(protectFavoriteCache = it)) }
            LiquidGlassDivider()
            SettingsChips(CACHE_LIMITS, settings.cacheMaxMb.toString(), label = "普通缓存容量上限") {
                vm.saveSettings(settings.copy(cacheMaxMb = it.toULong()))
            }
            LiquidGlassDivider()
            SettingsSwitch("曲库歌曲自动离线缓存", "将曲库歌曲保存为可离线播放的缓存", settings.libraryDownloadCacheEnabled) {
                vm.saveSettings(settings.copy(libraryDownloadCacheEnabled = it))
            }
        }
    }
    item {
        val cs = state.cacheStats
        LiquidGlassSection(title = "存储占用与清理") {
            Text("在线试听缓存：${cs?.audioCount ?: 0} 首 (${formatBytes((cs?.audioBytes ?: 0UL).toLong())})", style = MaterialTheme.typography.bodySmall)
            Text("歌词缓存：${cs?.lyricCount ?: 0} 首 (${formatBytes((cs?.lyricBytes ?: 0UL).toLong())})", style = MaterialTheme.typography.bodySmall)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassButton(onClick = { onConfirm("清空普通缓存？") { vm.clearCache("all") } }) { Text("清空普通缓存") }
                if ((cs?.libraryDownloadCount ?: 0UL) > 0UL) {
                    LiquidGlassButton(onClick = { onConfirm("清理旧版曲库缓存？") { vm.clearCache("library_downloads") } }) { Text("清理旧版曲库缓存") }
                }
            }
        }
    }
    item {
        val fc = state.favoriteCache
        LiquidGlassSection(title = "收藏歌曲提前缓存") {
            SettingsSwitch("自动提前缓存已收藏/喜欢歌曲", "以真实音乐文件保存；切换音源、取消收藏或不足45秒将自动清除", fc.enabled) { vm.setAutoCacheFavorites(it) }
            LiquidGlassDivider()
            Text("缓存路径：${fc.displayPath}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassButton(onClick = onPickCacheDir) { Text("选择路径") }
                if (fc.customTreeUri != null) LiquidGlassButton(onClick = { vm.setFavoriteCacheTreeUri(null) }) { Text("恢复默认路径") }
            }
            LiquidGlassDivider()
            Text("已缓存：${fc.cachedCount} / ${state.favorites.count { it.source != "local" }} 首 (${formatBytes(fc.totalBytes)})", style = MaterialTheme.typography.bodySmall)
            if (fc.isSyncing && fc.syncingTotal > 0) {
                val frac = (fc.syncingDone.toFloat() / fc.syncingTotal.toFloat()).coerceIn(0f, 1f)
                LinearProgressIndicator(progress = { frac }, modifier = Modifier.fillMaxWidth().height(6.dp).clip(CircleShape))
                Text("正在缓存 (${fc.syncingDone}/${fc.syncingTotal})：${fc.syncingTrackName.orEmpty()}", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassButton(onClick = { vm.syncFavoritesCacheNow() }, enabled = !fc.isSyncing, accent = true) { Text(if (fc.isSyncing) "缓存中…" else "立即同步缓存") }
                LiquidGlassButton(onClick = { vm.scanExistingFavoriteCache() }, enabled = !fc.isSyncing) { Text("识别已有缓存") }
                LiquidGlassButton(onClick = { onConfirm("清空喜欢缓存？") { vm.clearFavoriteCache() } }) { Text("清空喜欢缓存") }
            }
            if (fc.unrecognizedKeys.isNotEmpty()) {
                LiquidGlassDivider()
                Text("已过滤无法识别(<45s)曲目：${fc.unrecognizedKeys.size} 首", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
                LiquidGlassButton(onClick = { vm.clearUnrecognizedMarks() }) { Text("清除标记") }
            }
        }
    }
}

private fun androidx.compose.foundation.lazy.LazyListScope.appearanceSettings(settings: FfiAppSettings, vm: AriaViewModel) {
    item {
        LiquidGlassSection(title = "外观主题", subtitle = "切换明暗风格与强调色") {
            SettingsChips(THEME_MODES, settings.themeMode) { vm.saveSettings(settings.copy(themeMode = it)) }
            LiquidGlassDivider()
            val activeAccentKey = normalizeAccentKey(settings.accentColor)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Box(Modifier.size(10.dp).clip(CircleShape).background(resolveAccentColor(activeAccentKey)))
                Text("强调色 · ${accentColorLabel(activeAccentKey)}", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                ACCENTS.forEach { (id, label) -> LiquidGlassChip(selected = activeAccentKey == id, onClick = { vm.saveSettings(settings.copy(accentColor = id)) }, label = label, selectedTint = resolveAccentColor(id)) }
            }
            LiquidGlassDivider()
            SettingsChips(listOf("square" to "方形封面", "vinyl" to "黑胶唱片"), settings.npCoverMode, label = "封面模式") { vm.saveSettings(settings.copy(npCoverMode = it)) }
            LiquidGlassDivider()
            SettingsSwitch("播放页背景流动", "封面背景缓慢流动", settings.npBgFlow) { vm.saveSettings(settings.copy(npBgFlow = it)) }
            SettingsChips(BACKGROUND_EFFECTS, settings.npBgEffect, label = "背景动效") {
                vm.saveSettings(settings.copy(npBgEffect = it, npBgFlow = true))
            }
            SettingsSlider(
                "背景动效强度",
                settings.npBgIntensity.toFloat(),
                "%.2f".format(settings.npBgIntensity),
                0.2f..1.8f,
                step = 0.01f,
                onChange = { value -> vm.previewSettings { it.copy(npBgIntensity = value.toDouble()) } },
                onFinished = { vm.persistCurrentSettings() }
            )
            SettingsSlider(
                "背景流动速度",
                settings.npBgSpeed.toFloat(),
                "%.2f".format(settings.npBgSpeed),
                0.4f..2.5f,
                step = 0.01f,
                onChange = { value -> vm.previewSettings { it.copy(npBgSpeed = value.toDouble()) } },
                onFinished = { vm.persistCurrentSettings() }
            )
        }
    }
    item {
        LiquidGlassSection(title = "歌词排版", subtitle = "设置会实时预览，停止拖动后保存") {
            SettingsSwitch("显示双语翻译歌词", null, settings.showTranslation) { vm.saveSettings(settings.copy(showTranslation = it)) }
            LiquidGlassDivider()
            SettingsSlider("歌词字号", settings.lyricFontSize.toFloat(), "${settings.lyricFontSize.toInt()}sp", 16f..40f, onChange = { v -> vm.previewSettings { it.copy(lyricFontSize = v.toDouble()) } }, onFinished = { vm.persistCurrentSettings() })
            SettingsSlider("歌词行间距", settings.lyricLineGap.toFloat(), "${settings.lyricLineGap.toInt()}dp", 8f..44f, onChange = { v -> vm.previewSettings { it.copy(lyricLineGap = v.toDouble()) } }, onFinished = { vm.persistCurrentSettings() })
            SettingsSlider("高亮行放大", settings.lyricActiveScale.toFloat(), "${"%.2f".format(settings.lyricActiveScale)}x", 1.0f..1.36f, step = 0.01f, onChange = { v -> vm.previewSettings { it.copy(lyricActiveScale = v.toDouble()) } }, onFinished = { vm.persistCurrentSettings() })
            SettingsSlider("非当前行压暗", settings.lyricDimStrength.toFloat(), "${"%.2f".format(settings.lyricDimStrength)}", 0f..1.5f, step = 0.01f, onChange = { v -> vm.previewSettings { it.copy(lyricDimStrength = v.toDouble()) } }, onFinished = { vm.persistCurrentSettings() })
            SettingsSlider("远景柔焦", settings.lyricBlurStrength.toFloat(), "${"%.2f".format(settings.lyricBlurStrength)}", 0f..1.5f, step = 0.01f, onChange = { v -> vm.previewSettings { it.copy(lyricBlurStrength = v.toDouble()) } }, onFinished = { vm.persistCurrentSettings() })
            val anchor = settings.lyricAnchorOffset.toFloat().coerceIn(-0.20f, 0.30f)
            SettingsSlider("高亮行高度位置", anchor, if (kotlin.math.abs(anchor) < 0.01f) "默认位置" else "${if (anchor < 0) "偏高 -" else "偏低 +"}${(kotlin.math.abs(anchor) * 100).toInt()}%", -0.20f..0.30f, 0.02f, onChange = { value ->
                vm.previewSettings { it.copy(lyricAnchorOffset = (kotlin.math.round(value * 50f) / 50f).toDouble()) }
            }, onFinished = { vm.persistCurrentSettings() })
            LiquidGlassDivider()
            SettingsChips(listOf("left" to "左对齐", "center" to "居中"), settings.lyricAlign, label = "歌词对齐方式") { vm.saveSettings(settings.copy(lyricAlign = it)) }
            LiquidGlassButton(onClick = { vm.resetLyricStyle() }) { Text("恢复默认排版") }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
private fun androidx.compose.foundation.lazy.LazyListScope.backupSettings(
    settings: FfiAppSettings,
    vm: AriaViewModel,
    webdavUrl: String,
    webdavUser: String,
    webdavPass: String,
    webdavPath: String,
    mergeRestore: Boolean,
    webdavMsg: String,
    onWebdavUrl: (String) -> Unit,
    onWebdavUser: (String) -> Unit,
    onWebdavPass: (String) -> Unit,
    onWebdavPath: (String) -> Unit,
    onMergeRestore: (Boolean) -> Unit,
    onWebdavMessage: (String) -> Unit,
    onExport: () -> Unit,
    onImport: () -> Unit,
    onConfirm: (String, () -> Unit) -> Unit
) {
    item {
        LiquidGlassSection(title = "本地备份", subtitle = "收藏、歌单、音源与设置的 JSON 快照") {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassButton(onClick = onExport) { Text("导出 JSON") }
                LiquidGlassButton(onClick = onImport) { Text("导入 JSON") }
            }
        }
    }
    item {
        LiquidGlassSection(title = "WebDAV 云同步", subtitle = "坚果云兼容 · 支持上传与拉取恢复") {
            LiquidGlassTextField(value = webdavUrl, onValueChange = onWebdavUrl, label = "服务器地址", placeholder = "https://dav.jianguoyun.com/dav/", singleLine = true, modifier = Modifier.fillMaxWidth())
            LiquidGlassTextField(value = webdavUser, onValueChange = onWebdavUser, label = "用户名（邮箱）", singleLine = true, modifier = Modifier.fillMaxWidth())
            LiquidGlassTextField(value = webdavPass, onValueChange = onWebdavPass, label = "应用专用密码", visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
            LiquidGlassTextField(value = webdavPath, onValueChange = onWebdavPath, label = "远程路径", singleLine = true, modifier = Modifier.fillMaxWidth())
            val cfg = FfiWebDavConfig(webdavUrl, webdavUser, webdavPass, webdavPath)
            LiquidGlassDivider()
            Text("恢复模式", style = MaterialTheme.typography.bodySmall)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassChip(selected = mergeRestore, onClick = { onMergeRestore(true) }, label = "合并去重")
                LiquidGlassChip(selected = !mergeRestore, onClick = { onMergeRestore(false) }, label = "覆盖替换")
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassButton(onClick = { vm.testWebDav(cfg) { onWebdavMessage(it) } }) { Text("测试") }
                LiquidGlassButton(onClick = { vm.uploadWebDav(cfg) { onWebdavMessage(it) } }, accent = true) { Text("上传") }
                LiquidGlassButton(onClick = {
                    if (mergeRestore) vm.downloadWebDav(cfg, true) { onWebdavMessage(it) }
                    else onConfirm("覆盖替换恢复？") { vm.downloadWebDav(cfg, false) { onWebdavMessage(it) } }
                }) { Text("拉取恢复") }
            }
            if (webdavMsg.isNotEmpty()) Text(webdavMsg, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary)
            settings.webdavLastSyncAt?.let { Text("上次同步时间戳：$it", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
private fun androidx.compose.foundation.lazy.LazyListScope.aboutSettings(state: AriaUiState, vm: AriaViewModel) {
    item {
        LiquidGlassSection(title = "快捷键与操作") {
            Text("返回键：收起播放页或关闭当前弹层", style = MaterialTheme.typography.bodyMedium)
            Text("播放页 Aa：打开歌词排版设置", style = MaterialTheme.typography.bodyMedium)
            Text("均衡器：在「常规与音频」中打开", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    item {
        val curVer = state.appVersion.ifBlank { "1.6.7" }
        LiquidGlassSection(title = "软件更新与关于") {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                AriaBrandBadge(size = 44.dp)
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("Aria", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    Text("当前版本：v$curVer", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassButton(onClick = { vm.checkForUpdates(silent = false) }, enabled = !state.isCheckingUpdate && !state.isDownloadingUpdate) {
                    if (state.isCheckingUpdate) {
                        CircularProgressIndicator(modifier = Modifier.size(14.dp), strokeWidth = 2.dp)
                        Spacer(Modifier.width(6.dp))
                    }
                    Text(if (state.isCheckingUpdate) "检查中" else "检查更新")
                }
                LiquidGlassButton(onClick = { vm.openReleasePage() }) { Text("发布页") }
            }
            val upd = state.updateInfo
            if (upd != null) {
                LiquidGlassDivider()
                if (upd.hasUpdate) {
                    val sizeLabel = if (upd.assetSize > 0L) " (${formatBytes(upd.assetSize)})" else ""
                    Text("发现新版本 v${upd.latestVersion}${upd.assetName?.let { " · $it$sizeLabel" } ?: ""}", style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.primary)
                    if (upd.releaseNotes.isNotBlank()) Text(upd.releaseNotes, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    val prog = state.updateDownloadProgress
                    if (state.isDownloadingUpdate && prog != null) {
                        LinearProgressIndicator(progress = { prog.coerceIn(0f, 1f) }, modifier = Modifier.fillMaxWidth().height(6.dp).clip(CircleShape))
                        Text("正在下载更新包 ${(prog * 100).toInt()}%…", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        LiquidGlassButton(onClick = { vm.downloadAndInstallUpdate() }, enabled = !state.isDownloadingUpdate, accent = true) {
                            Text(when {
                                state.isDownloadingUpdate -> "下载中..."
                                !state.downloadedApkPath.isNullOrBlank() -> "立即安装 APK"
                                !upd.downloadUrl.isNullOrBlank() -> "下载并安装更新"
                                else -> "前往下载页"
                            })
                        }
                        LiquidGlassButton(onClick = { vm.openReleasePage(upd.htmlUrl) }) { Text("浏览器下载") }
                    }
                } else Text("当前已是最新版本 (v${upd.currentVersion})", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary)
            }
            Text("Aria · 为聆听而生", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth())
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SettingsChips(options: List<Pair<String, String>>, selected: String, label: String? = null, hint: String? = null, onSelect: (String) -> Unit) {
    if (label != null) Text(label, style = MaterialTheme.typography.bodyMedium)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        options.forEach { (id, text) -> LiquidGlassChip(selected = selected == id, onClick = { onSelect(id) }, label = text) }
    }
    if (hint != null) Text(hint, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
private fun SettingsSwitch(title: String, subtitle: String?, checked: Boolean, enabled: Boolean = true, onChange: (Boolean) -> Unit) {
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, style = MaterialTheme.typography.bodyMedium)
            if (subtitle != null) Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        LiquidGlassSwitch(checked = checked, onCheckedChange = onChange, enabled = enabled)
    }
}

@Composable
private fun SettingsSlider(label: String, value: Float, valueLabel: String, range: ClosedFloatingPointRange<Float>, step: Float = 1f, enabled: Boolean = true, onChange: (Float) -> Unit, onFinished: () -> Unit = {}) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(label, style = MaterialTheme.typography.bodySmall)
            Text(valueLabel, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary, fontWeight = FontWeight.SemiBold)
        }
        LiquidGlassSlider(
            value = value.coerceIn(range),
            onValueChange = { v -> onChange(kotlin.math.round(v / step) * step) },
            onValueChangeFinished = onFinished,
            valueRange = range,
            enabled = enabled
        )
    }
}

@Composable
private fun AriaBrandBadge(size: androidx.compose.ui.unit.Dp = 44.dp) {
    Box(
        modifier = Modifier.size(size).clip(RoundedCornerShape(size * 0.25f)).background(Color.White).padding(size * 0.14f),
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
