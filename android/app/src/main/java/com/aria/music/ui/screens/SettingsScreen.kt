@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package com.aria.music.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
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
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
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
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.KeyboardArrowRight
import androidx.compose.material.icons.rounded.CloudSync
import androidx.compose.material.icons.rounded.Keyboard
import androidx.compose.material.icons.rounded.Palette
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.res.painterResource
import com.aria.music.R
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.aria.music.data.formatBytes
import com.aria.music.data.sourceLabel
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.liquidglass.BottomBarSquircleShape
import com.aria.music.ui.liquidglass.LiquidGlassBadgeIcon
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassChip
import com.aria.music.ui.liquidglass.LiquidGlassDialog
import com.aria.music.ui.liquidglass.LiquidGlassDivider
import androidx.compose.ui.unit.LayoutDirection
import com.aria.music.ui.liquidglass.LiquidGlassFloatingTopBar
import com.aria.music.ui.liquidglass.LiquidGlassPageStage
import com.aria.music.ui.liquidglass.LiquidGlassProgressBar
import com.aria.music.ui.liquidglass.LiquidGlassSearchBar
import com.aria.music.ui.liquidglass.LiquidGlassSection
import com.aria.music.ui.liquidglass.LiquidGlassSegmentedControl
import com.aria.music.ui.liquidglass.LiquidGlassSlider
import com.aria.music.ui.liquidglass.LiquidGlassSwitch
import com.aria.music.ui.liquidglass.LiquidGlassTextField
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.liquidglass.interactiveHighlight
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import com.aria.music.ui.liquidglass.liquidGlassSurface
import com.aria.music.ui.liquidglass.rememberInteractiveHighlightState
import com.aria.music.ui.liquidglass.rememberLayerBackdrop
import com.glassdesign.components.GlassCollapsibleSearchBar
import com.glassdesign.components.GlassDivider
import com.glassdesign.components.GlassEffectsSetting
import com.glassdesign.components.GlassNavEntry
import com.glassdesign.components.GlassNavigationStack
import com.glassdesign.components.GlassSettingsGroup
import com.glassdesign.components.rememberGlassCollapsibleCapsuleState
import com.glassdesign.glass.glassShape
import com.glassdesign.theme.GlassEffectsTier
import com.glassdesign.theme.GlassTheme
import com.glassdesign.tokens.GlassGeneratedTokens
import com.aria.music.ui.theme.LocalAriaDarkTheme
import com.aria.music.ui.theme.LocalAriaGlassPreferences
import com.aria.music.ui.theme.accentColorLabel
import com.aria.music.ui.theme.normalizeAccentKey
import com.aria.music.ui.theme.resolveAccentColor
import kotlinx.coroutines.launch
import uniffi.aria_uniffi.FfiAppSettings
import uniffi.aria_uniffi.FfiBackupInspectResult
import uniffi.aria_uniffi.FfiBackupScopeSelection
import uniffi.aria_uniffi.FfiWebDavConfig

private enum class SettingsCategory(val label: String, val icon: ImageVector, val badgeTint: Color) {
    AUDIO("常规与音频", Icons.Rounded.Tune, Color(0xFF5E5CE6)),
    STORAGE("缓存与存储", Icons.Rounded.Storage, Color(0xFF32ADE6)),
    APPEARANCE("外观与歌词", Icons.Rounded.Palette, Color(0xFFFF2D55)),
    BACKUP("备份与云同步", Icons.Rounded.CloudSync, Color(0xFF30D158)),
    ABOUT("快捷键与关于", Icons.Rounded.Keyboard, Color(0xFFFF9F0A))
}

private data class SettingsSearchEntry(
    val category: SettingsCategory,
    val title: String,
    val subtitle: String,
    val keywords: String
)

private val SETTINGS_SEARCH_ENTRIES = listOf(
    SettingsSearchEntry(SettingsCategory.AUDIO, "默认音质", "播放音质与下载音质偏好", "128k 320k flac 无损 Hi-Res 母带 音质"),
    SettingsSearchEntry(SettingsCategory.AUDIO, "自定义音源管理", "导入、排序与测试 LX v2 自定义音源", "音源 LX 脚本 js 自定义 插件"),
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
    SettingsSearchEntry(SettingsCategory.BACKUP, "本地备份与 sync 范围", "导出或导入 JSON 快照、快捷歌单同步范围", "导出 导入 JSON 备份 恢复 快捷歌单 歌单 收藏 音源"),
    SettingsSearchEntry(SettingsCategory.BACKUP, "WebDAV 云同步", "坚果云兼容上传、预览与拉取恢复", "WebDAV 坚果云 同步 快捷歌单 服务器 密码 合并 覆盖 预览"),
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
    val contentInsets = LocalLiquidContentPadding.current
    val startPad = contentInsets.calculateLeftPadding(LayoutDirection.Ltr)
    val bottomPad = contentInsets.calculateBottomPadding()
    val wideScreen = LocalConfiguration.current.screenWidthDp >= 1000
    var selectedCategory by rememberSaveable { mutableStateOf(SettingsCategory.AUDIO.ordinal) }
    var settingsQuery by rememberSaveable { mutableStateOf("") }
    var showSourcesScreen by rememberSaveable { mutableStateOf(false) }
    val tabRowState = rememberLazyListState()
    val scope = rememberCoroutineScope()

    var webdavUrl by remember(settings?.webdavUrl) { mutableStateOf(settings?.webdavUrl.orEmpty()) }
    var webdavUser by remember(settings?.webdavUsername) { mutableStateOf(settings?.webdavUsername.orEmpty()) }
    var webdavPass by remember(settings?.webdavPassword) { mutableStateOf(settings?.webdavPassword.orEmpty()) }
    var webdavPath by remember(settings?.webdavRemotePath) { mutableStateOf(settings?.webdavRemotePath.orEmpty()) }
    var scopeSources by rememberSaveable { mutableStateOf(true) }
    var scopeSettings by rememberSaveable { mutableStateOf(true) }
    var scopePlaylists by rememberSaveable { mutableStateOf(true) }
    var scopeQuickPlaylists by rememberSaveable { mutableStateOf(true) }
    var scopeFavorites by rememberSaveable { mutableStateOf(true) }
    var mergeRestore by rememberSaveable { mutableStateOf(true) }
    var webdavMsg by remember { mutableStateOf("") }
    var inspectedBackup by remember { mutableStateOf<FfiBackupInspectResult?>(null) }
    var pendingConfirmation by remember { mutableStateOf<Pair<String, () -> Unit>?>(null) }

    val currentScopes = FfiBackupScopeSelection(
        sources = scopeSources,
        settings = scopeSettings,
        playlists = scopePlaylists,
        quickPlaylists = scopeQuickPlaylists,
        favorites = scopeFavorites
    )
    val hasAnyScope = scopeSources || scopeSettings || scopePlaylists || scopeQuickPlaylists || scopeFavorites

    LaunchedEffect(Unit) { vm.refreshCacheStats() }

    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri: Uri? ->
        if (uri != null) {
            vm.exportBackupJson(currentScopes) { json ->
                context.contentResolver.openOutputStream(uri)?.use { it.write(json.toByteArray()) }
                vm.showToast("已导出备份 JSON")
            }
        }
    }
    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) {
            val json = context.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }
            if (!json.isNullOrBlank()) {
                if (mergeRestore) vm.importBackupJson(json, currentScopes, true)
                else pendingConfirmation = "覆盖替换恢复？" to { vm.importBackupJson(json, currentScopes, false) }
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

    val density = LocalDensity.current
    val colors = GlassTheme.colors
    val statusBarTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val settingsBackdrop = rememberLayerBackdrop()
    val searchCapsuleState = rememberGlassCollapsibleCapsuleState(initialExpanded = false)
    val pagerState = rememberPagerState(initialPage = selectedCategory.coerceIn(0, 4)) { SettingsCategory.entries.size }
    var topChromeHeightPx by remember { mutableIntStateOf(0) }
    val topClearance = if (topChromeHeightPx > 0) {
        with(density) { topChromeHeightPx.toDp() }
    } else {
        statusBarTop + (if (wideScreen) 64.dp else 112.dp)
    }

    val navPath = if (showSourcesScreen) listOf(GlassNavEntry("sources", "自定义音源管理")) else emptyList()
    GlassNavigationStack(
        path = navPath,
        onPop = { showSourcesScreen = false },
        rootTitle = "设置",
        modifier = Modifier.fillMaxSize(),
    ) { currentEntry ->
        if (currentEntry?.id == "sources") {
            SourcesScreen(state = state, vm = vm, onBack = { showSourcesScreen = false })
        } else {
    Box(modifier = Modifier.fillMaxSize().imePadding()) {
        if (settings == null) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    CircularProgressIndicator()
                    Text("正在加载设置…", color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text("若长时间未加载，请返回后重试", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        } else {
            pendingConfirmation?.let { (title, action) ->
                LiquidGlassDialog(
                    onDismissRequest = { pendingConfirmation = null },
                    title = title,
                    message = "此操作可能移除本地数据，且无法撤销。请确认后继续。",
                    confirmLabel = "确认",
                    dismissLabel = "取消",
                    destructive = true,
                    onConfirm = action
                )
            }

            val content: @Composable (SettingsCategory, androidx.compose.ui.unit.Dp) -> Unit = { category, listTopPad ->
                SettingsCategoryList(
                    category = category,
                    state = state,
                    settings = settings,
                    vm = vm,
                    topPad = listTopPad,
                    bottomPad = bottomPad,
                    webdavUrl = webdavUrl,
                    webdavUser = webdavUser,
                    webdavPass = webdavPass,
                    webdavPath = webdavPath,
                    scopes = currentScopes,
                    hasAnyScope = hasAnyScope,
                    mergeRestore = mergeRestore,
                    webdavMsg = webdavMsg,
                    inspectedBackup = inspectedBackup,
                    onWebdavUrl = { webdavUrl = it },
                    onWebdavUser = { webdavUser = it },
                    onWebdavPass = { webdavPass = it },
                    onWebdavPath = { webdavPath = it },
                    onToggleScope = { key, value ->
                        when (key) {
                            "sources" -> scopeSources = value
                            "settings" -> scopeSettings = value
                            "playlists" -> scopePlaylists = value
                            "quickPlaylists" -> scopeQuickPlaylists = value
                            "favorites" -> scopeFavorites = value
                        }
                    },
                    onSelectAllScopes = {
                        scopeSources = true
                        scopeSettings = true
                        scopePlaylists = true
                        scopeQuickPlaylists = true
                        scopeFavorites = true
                    },
                    onSelectPlaylistAndFavScopes = {
                        scopeSources = false
                        scopeSettings = false
                        scopePlaylists = true
                        scopeQuickPlaylists = true
                        scopeFavorites = true
                    },
                    onMergeRestore = { mergeRestore = it },
                    onWebdavMessage = { webdavMsg = it },
                    onInspectedBackup = { inspectedBackup = it },
                    onPickCacheDir = { cacheDirPickerLauncher.launch(null) },
                    onPickDownloadDir = { downloadDirPickerLauncher.launch(settings.downloadDir.takeIf { it.isNotBlank() }?.let(Uri::parse)) },
                onOpenSources = { showSourcesScreen = true },
                    onExport = {
                        if (hasAnyScope) exportLauncher.launch("aria-backup.json")
                        else vm.showToast("请至少选择一项需要导出的内容")
                    },
                    onImport = {
                        if (hasAnyScope) importLauncher.launch(arrayOf("application/json", "*/*"))
                        else vm.showToast("请至少选择一项需要恢复的内容")
                    },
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

            LiquidGlassPageStage(
                backdrop = settingsBackdrop,
                modifier = Modifier.nestedScroll(searchCapsuleState.nestedScrollConnection)
            ) {
                Box(modifier = Modifier.fillMaxSize().padding(start = startPad)) {
                if (queryLower.isNotEmpty()) {
                    val searchRowShape = glassShape(GlassGeneratedTokens.Radii.md)
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = topClearance + 4.dp, bottom = bottomPad + 72.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        item {
                            Text(
                                text = if (matchedEntries.isEmpty()) "未找到匹配的设置项" else "找到 ${matchedEntries.size} 项设置",
                                fontSize = GlassGeneratedTokens.Typography.fs12,
                                color = colors.textSecondary,
                                modifier = Modifier.padding(horizontal = 4.dp, vertical = 2.dp)
                            )
                        }
                        items(matchedEntries) { entry ->
                            val rowHighlight = rememberInteractiveHighlightState()
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(searchRowShape)
                                    .background(colors.surfaceCard, searchRowShape)
                                    .border(0.5.dp, colors.lineSoft, searchRowShape)
                                    .interactiveHighlight(state = rowHighlight, shape = searchRowShape, enableJelly = false)
                                    .clickable(
                                        interactionSource = remember { MutableInteractionSource() },
                                        indication = null,
                                        onClick = {
                                            selectedCategory = entry.category.ordinal
                                            settingsQuery = ""
                                        }
                                    )
                                    .padding(horizontal = 14.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp)
                            ) {
                                LiquidGlassBadgeIcon(
                                    icon = entry.category.icon,
                                    tint = entry.category.badgeTint,
                                    size = 32.dp
                                )
                                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                    Text(
                                        text = entry.title,
                                        fontSize = GlassGeneratedTokens.Typography.fs15,
                                        fontWeight = FontWeight.SemiBold,
                                        color = colors.textPrimary
                                    )
                                    Text(
                                        text = "${entry.category.label} · ${entry.subtitle}",
                                        fontSize = GlassGeneratedTokens.Typography.fs12,
                                        color = colors.textSecondary
                                    )
                                }
                                Icon(
                                    imageVector = Icons.AutoMirrored.Rounded.KeyboardArrowRight,
                                    contentDescription = null,
                                    tint = colors.textTertiary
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
                            modifier = Modifier
                                .width(228.dp)
                                .fillMaxSize()
                                .background(colors.surfaceSunken)
                                .verticalScroll(rememberScrollState())
                                .padding(start = 12.dp, end = 12.dp, top = topClearance + 4.dp, bottom = bottomPad + 20.dp)
                        )
                        GlassDivider(vertical = true)
                        Box(Modifier.weight(1f).fillMaxSize(), contentAlignment = Alignment.TopCenter) {
                            Box(Modifier.widthIn(max = 760.dp).fillMaxSize()) { content(selected, topClearance + 4.dp) }
                        }
                    }
                } else {
                    val selected = SettingsCategory.entries.getOrElse(selectedCategory) { SettingsCategory.AUDIO }
                    LaunchedEffect(pagerState.currentPage) {
                        selectedCategory = pagerState.currentPage
                        tabRowState.animateScrollToItem(pagerState.currentPage)
                    }
                    HorizontalPager(
                        state = pagerState,
                        modifier = Modifier.fillMaxSize()
                    ) { page ->
                        content(SettingsCategory.entries[page], topClearance + 4.dp)
                    }
                }
            }
            }
        }

        // Streamlined top veil header (title + category pills on compact; search floats as collapsible glass orb)
        LiquidGlassFloatingTopBar(
            title = "设置",
            backdrop = settingsBackdrop,
            modifier = Modifier
                .align(Alignment.TopCenter)
                .onGloballyPositioned { topChromeHeightPx = it.size.height },
            bottomContent = if (settings != null && settingsQuery.trim().isEmpty() && !wideScreen) {
                {
                    val selected = SettingsCategory.entries.getOrElse(selectedCategory) { SettingsCategory.AUDIO }
                    LazyRow(
                        state = tabRowState,
                        contentPadding = PaddingValues(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        itemsIndexed(SettingsCategory.entries) { idx, category ->
                            LiquidGlassChip(
                                selected = category == selected,
                                onClick = {
                                    selectedCategory = idx
                                    scope.launch { pagerState.animateScrollToPage(idx) }
                                },
                                leadingIcon = category.icon,
                                label = category.label
                            )
                        }
                    }
                }
            } else {
                null
            }
        )

        if (settings != null) {
            GlassCollapsibleSearchBar(
                query = settingsQuery,
                onQueryChange = { settingsQuery = it },
                state = searchCapsuleState,
                placeholder = "搜索设置项…",
                collapsedAlignment = Alignment.CenterEnd,
                backdrop = settingsBackdrop,
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(horizontal = 16.dp)
                    .padding(bottom = bottomPad + 10.dp)
            )
        }
    }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SettingsCategoryRail(selected: SettingsCategory, onSelect: (SettingsCategory) -> Unit, modifier: Modifier = Modifier) {
    val isDark = LocalAriaDarkTheme.current
    val itemShape = remember { BottomBarSquircleShape(CornerSize(16.dp), smoothing = 0.6f) }
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SettingsCategory.entries.forEach { category ->
            val active = category == selected
            val highlightState = rememberInteractiveHighlightState()
            val activeTint = MaterialTheme.colorScheme.primary.copy(alpha = if (isDark) 0.22f else 0.14f)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(itemShape)
                    .then(
                        if (active) {
                            Modifier.liquidGlassSurface(
                                shape = itemShape,
                                tint = activeTint,
                                highlightAlpha = 1.2f
                            )
                        } else {
                            Modifier
                        }
                    )
                    .interactiveHighlight(state = highlightState, shape = itemShape, enableJelly = false)
                    .clickable(role = androidx.compose.ui.semantics.Role.Tab) { onSelect(category) }
                    .padding(horizontal = 12.dp, vertical = 11.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                LiquidGlassBadgeIcon(
                    icon = category.icon,
                    tint = if (active) MaterialTheme.colorScheme.primary else category.badgeTint,
                    size = 30.dp
                )
                Text(
                    text = category.label,
                    color = if (active) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium
                )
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
    topPad: androidx.compose.ui.unit.Dp,
    bottomPad: androidx.compose.ui.unit.Dp,
    webdavUrl: String,
    webdavUser: String,
    webdavPass: String,
    webdavPath: String,
    scopes: FfiBackupScopeSelection,
    hasAnyScope: Boolean,
    mergeRestore: Boolean,
    webdavMsg: String,
    inspectedBackup: FfiBackupInspectResult?,
    onWebdavUrl: (String) -> Unit,
    onWebdavUser: (String) -> Unit,
    onWebdavPass: (String) -> Unit,
    onWebdavPath: (String) -> Unit,
    onToggleScope: (String, Boolean) -> Unit,
    onSelectAllScopes: () -> Unit,
    onSelectPlaylistAndFavScopes: () -> Unit,
    onMergeRestore: (Boolean) -> Unit,
    onWebdavMessage: (String) -> Unit,
    onInspectedBackup: (FfiBackupInspectResult?) -> Unit,
    onPickCacheDir: () -> Unit,
    onPickDownloadDir: () -> Unit,
    onOpenSources: () -> Unit,
    onExport: () -> Unit,
    onImport: () -> Unit,
    onConfirm: (String, () -> Unit) -> Unit
) {
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = topPad, bottom = bottomPad + 20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        when (category) {
            SettingsCategory.AUDIO -> audioSettings(state, settings, vm, onPickDownloadDir, onOpenSources)
            SettingsCategory.STORAGE -> storageSettings(state, settings, vm, onPickCacheDir, onConfirm)
            SettingsCategory.APPEARANCE -> appearanceSettings(settings, vm)
            SettingsCategory.BACKUP -> backupSettings(
                state = state,
                settings = settings,
                vm = vm,
                webdavUrl = webdavUrl,
                webdavUser = webdavUser,
                webdavPass = webdavPass,
                webdavPath = webdavPath,
                scopes = scopes,
                hasAnyScope = hasAnyScope,
                mergeRestore = mergeRestore,
                webdavMsg = webdavMsg,
                inspectedBackup = inspectedBackup,
                onWebdavUrl = onWebdavUrl,
                onWebdavUser = onWebdavUser,
                onWebdavPass = onWebdavPass,
                onWebdavPath = onWebdavPath,
                onToggleScope = onToggleScope,
                onSelectAllScopes = onSelectAllScopes,
                onSelectPlaylistAndFavScopes = onSelectPlaylistAndFavScopes,
                onMergeRestore = onMergeRestore,
                onWebdavMessage = onWebdavMessage,
                onInspectedBackup = onInspectedBackup,
                onExport = onExport,
                onImport = onImport,
                onConfirm = onConfirm
            )
            SettingsCategory.ABOUT -> aboutSettings(state, vm)
        }
    }
}

private fun androidx.compose.foundation.lazy.LazyListScope.audioSettings(
    state: AriaUiState,
    settings: FfiAppSettings,
    vm: AriaViewModel,
    onPickDownloadDir: () -> Unit,
    onOpenSources: () -> Unit,
) {
    item {
        GlassSettingsGroup(title = "音质与默认音源", description = "播放音质与搜索默认来源") {
            SettingsChips(QUALITIES, settings.quality, label = "默认音质") { vm.saveSettings(settings.copy(quality = it)) }
            LiquidGlassDivider()
            SettingsChips(SOURCES, settings.defaultSource, label = "默认搜索音源") { vm.saveSettings(settings.copy(defaultSource = it)) }
            LiquidGlassDivider()
            Text("默认搜索音源：${sourceLabel(settings.defaultSource)}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            LiquidGlassButton(onClick = { vm.setShowEqSheet(true) }) { Text("打开均衡器 (${settings.eqPreset.uppercase()})") }
        }
    }
    item {
        val activeIds = settings.activeLxSourceIds?.takeIf { it.isNotEmpty() } ?: settings.activeLxSourceId?.let { listOf(it) } ?: emptyList()
        GlassSettingsGroup(
            title = "自定义音源 (LX Music v2)",
            description = "已导入 ${state.lxSources.size} 个音源 · 当前启用 ${activeIds.size} 个",
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(
                    text = if (activeIds.isEmpty()) "点击进入导入、排序与测试自定义音源" else "按优先级顺延调度，失败自动切换备用源",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.weight(1f).padding(end = 12.dp),
                )
                LiquidGlassButton(onClick = onOpenSources) { Text("管理音源") }
            }
        }
    }
    item {
        GlassSettingsGroup(title = "列表与下载") {
            SettingsChips(PAGE_SIZES.map { it.toString() to "${it} 条" }, settings.pageSize.toString(), label = "列表每页数量", hint = "用于搜索结果及支持分页的列表") {
                vm.saveSettings(settings.copy(pageSize = it.toUInt()))
            }
            LiquidGlassDivider()
            Text("下载目录", style = MaterialTheme.typography.bodyMedium)
            Text(settings.downloadDir.ifBlank { "未设置，使用应用默认目录" }, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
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
        GlassSettingsGroup(title = "普通缓存", description = "在线试听音频与歌词缓存") {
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
        GlassSettingsGroup(title = "存储占用与清理") {
            Text("在线试听缓存：${cs?.audioCount ?: 0} 首 (${formatBytes((cs?.audioBytes ?: 0UL).toLong())})", style = MaterialTheme.typography.bodySmall)
            Text("歌词缓存：${cs?.lyricCount ?: 0} 首 (${formatBytes((cs?.lyricBytes ?: 0UL).toLong())})", style = MaterialTheme.typography.bodySmall)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassButton(onClick = { onConfirm("清空普通缓存？") { vm.clearCache("all") } }) { Text("清空普通缓存") }
                if ((cs?.libraryDownloadCount ?: 0UL) > 0UL) {
                    LiquidGlassButton(onClick = { onConfirm("清理旧版曲库缓存？") { vm.clearCache("library_downloads") } }) { Text("清理旧版曲库缓存") }
                }
            }
        }
    }
    item {
        val fc = state.favoriteCache
        GlassSettingsGroup(title = "收藏歌曲提前缓存") {
            SettingsSwitch("自动提前缓存已收藏/喜欢歌曲", "以真实音乐文件保存；切换音源、取消收藏或不足45秒将自动清除", fc.enabled) { vm.setAutoCacheFavorites(it) }
            LiquidGlassDivider()
            Text("缓存路径：${fc.displayPath}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassButton(onClick = onPickCacheDir) { Text("选择路径") }
                if (fc.customTreeUri != null) LiquidGlassButton(onClick = { vm.setFavoriteCacheTreeUri(null) }) { Text("恢复默认路径") }
            }
            LiquidGlassDivider()
            Text("已缓存：${fc.cachedCount} / ${state.favorites.count { it.source != "local" }} 首 (${formatBytes(fc.totalBytes)})", style = MaterialTheme.typography.bodySmall)
            if (fc.isSyncing && fc.syncingTotal > 0) {
                val frac = (fc.syncingDone.toFloat() / fc.syncingTotal.toFloat()).coerceIn(0f, 1f)
                LiquidGlassProgressBar(progress = frac)
                Text("正在缓存 (${fc.syncingDone}/${fc.syncingTotal})：${fc.syncingTrackName.orEmpty()}", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.primary)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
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
        val glassPrefs = LocalAriaGlassPreferences.current
        GlassSettingsGroup(title = "外观主题与玻璃", description = "切换明暗风格、强调色与全局通透度曲线") {
            SettingsChips(THEME_MODES, settings.themeMode) { vm.saveSettings(settings.copy(themeMode = it)) }
            LiquidGlassDivider()
            if (glassPrefs != null) {
                GlassEffectsSetting(
                    effectsTier = glassPrefs.effectsTier,
                    onEffectsTierChange = { glassPrefs.effectsTier = it },
                    transparency = glassPrefs.transparency,
                    onTransparencyChange = { glassPrefs.transparency = it },
                )
            } else {
                GlassEffectsSetting(
                    effectsTier = GlassTheme.effectsTier,
                    onEffectsTierChange = {},
                )
            }
            LiquidGlassDivider()
            val activeAccentKey = normalizeAccentKey(settings.accentColor)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Box(Modifier.size(10.dp).clip(CircleShape).background(resolveAccentColor(activeAccentKey)))
                Text("强调色 · ${accentColorLabel(activeAccentKey)}", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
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
        GlassSettingsGroup(title = "歌词排版", description = "设置会实时预览，停止拖动后保存") {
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
    state: AriaUiState,
    settings: FfiAppSettings,
    vm: AriaViewModel,
    webdavUrl: String,
    webdavUser: String,
    webdavPass: String,
    webdavPath: String,
    scopes: FfiBackupScopeSelection,
    hasAnyScope: Boolean,
    mergeRestore: Boolean,
    webdavMsg: String,
    inspectedBackup: FfiBackupInspectResult?,
    onWebdavUrl: (String) -> Unit,
    onWebdavUser: (String) -> Unit,
    onWebdavPass: (String) -> Unit,
    onWebdavPath: (String) -> Unit,
    onToggleScope: (String, Boolean) -> Unit,
    onSelectAllScopes: () -> Unit,
    onSelectPlaylistAndFavScopes: () -> Unit,
    onMergeRestore: (Boolean) -> Unit,
    onWebdavMessage: (String) -> Unit,
    onInspectedBackup: (FfiBackupInspectResult?) -> Unit,
    onExport: () -> Unit,
    onImport: () -> Unit,
    onConfirm: (String, () -> Unit) -> Unit
) {
    item {
        val quickCount = state.playlists.count { it.pinned }
        GlassSettingsGroup(title = "云同步与备份对象", description = "选择导出、上传或恢复的数据模块") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                LiquidGlassButton(
                    onClick = onSelectAllScopes,
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                ) { Text("全选", style = MaterialTheme.typography.labelMedium) }
                LiquidGlassButton(
                    onClick = onSelectPlaylistAndFavScopes,
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                ) { Text("仅歌单与收藏", style = MaterialTheme.typography.labelMedium) }
            }
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                LiquidGlassChip(selected = scopes.sources, onClick = { onToggleScope("sources", !scopes.sources) }, label = "自定义音源 (${state.lxSources.size})")
                LiquidGlassChip(selected = scopes.settings, onClick = { onToggleScope("settings", !scopes.settings) }, label = "应用设置")
                LiquidGlassChip(selected = scopes.playlists, onClick = { onToggleScope("playlists", !scopes.playlists) }, label = "自建歌单 (${state.playlists.size})")
                LiquidGlassChip(selected = scopes.quickPlaylists, onClick = { onToggleScope("quickPlaylists", !scopes.quickPlaylists) }, label = "快捷歌单 ($quickCount)")
                LiquidGlassChip(selected = scopes.favorites, onClick = { onToggleScope("favorites", !scopes.favorites) }, label = "我喜欢的 (${state.favorites.size})")
            }
            LiquidGlassDivider()
            Text("恢复模式", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            LiquidGlassSegmentedControl(
                items = listOf(true to "合并去重", false to "覆盖替换"),
                selected = mergeRestore,
                onSelect = onMergeRestore,
                backdrop = null,
                height = 38.dp
            )
            LiquidGlassDivider()
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                LiquidGlassButton(onClick = onExport, enabled = hasAnyScope) { Text("导出 JSON") }
                LiquidGlassButton(onClick = onImport, enabled = hasAnyScope) { Text("导入 JSON") }
            }
        }
    }
    item {
        GlassSettingsGroup(title = "WebDAV 云同步", description = "坚果云兼容 · 支持上传、预览与拉取恢复") {
            LiquidGlassTextField(value = webdavUrl, onValueChange = onWebdavUrl, label = "服务器地址", placeholder = "https://dav.jianguoyun.com/dav/", singleLine = true, modifier = Modifier.fillMaxWidth())
            LiquidGlassTextField(value = webdavUser, onValueChange = onWebdavUser, label = "用户名（邮箱）", singleLine = true, modifier = Modifier.fillMaxWidth())
            LiquidGlassTextField(value = webdavPass, onValueChange = onWebdavPass, label = "应用专用密码", visualTransformation = PasswordVisualTransformation(), singleLine = true, modifier = Modifier.fillMaxWidth())
            LiquidGlassTextField(value = webdavPath, onValueChange = onWebdavPath, label = "远程路径", singleLine = true, modifier = Modifier.fillMaxWidth())
            val cfg = FfiWebDavConfig(webdavUrl, webdavUser, webdavPass, webdavPath)
            LiquidGlassDivider()
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                LiquidGlassButton(onClick = { vm.testWebDav(cfg) { onWebdavMessage(it) } }) { Text("测试") }
                LiquidGlassButton(onClick = {
                    vm.inspectWebDav(cfg) { res ->
                        res.onSuccess { info ->
                            onInspectedBackup(info)
                            onWebdavMessage("云端预览：音源 ${info.sourcesCount} 个 · 歌单 ${info.playlistsCount} 个 · 快捷歌单 ${info.quickPlaylistsCount} 个 · 收藏 ${info.favoritesCount} 首")
                        }.onFailure { err ->
                            onWebdavMessage("预览失败：${err.message}")
                        }
                    }
                }) { Text("预览云端") }
                LiquidGlassButton(onClick = {
                    if (hasAnyScope) vm.uploadWebDav(cfg, scopes) { onWebdavMessage(it) }
                    else vm.showToast("请至少选择一项需要上传同步的内容")
                }, enabled = hasAnyScope, accent = true) { Text("上传") }
                LiquidGlassButton(onClick = {
                    if (!hasAnyScope) {
                        vm.showToast("请至少选择一项需要恢复的内容")
                    } else if (mergeRestore) {
                        vm.downloadWebDav(cfg, scopes, true) { onWebdavMessage(it) }
                    } else {
                        onConfirm("覆盖替换恢复？") { vm.downloadWebDav(cfg, scopes, false) { onWebdavMessage(it) } }
                    }
                }, enabled = hasAnyScope) { Text("拉取恢复") }
            }
            inspectedBackup?.let { info ->
                val previewShape = remember { BottomBarSquircleShape(CornerSize(14.dp), smoothing = 0.6f) }
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(previewShape)
                        .liquidGlassSurface(shape = previewShape)
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Text(
                        text = "云端备份概览 · v${info.appVersion.ifBlank { "未知" }}",
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.SemiBold,
                        color = MaterialTheme.colorScheme.primary
                    )
                    Text(
                        text = "音源 ${info.sourcesCount} 个 · 自建歌单 ${info.playlistsCount} 个（${info.playlistTracksCount} 首）· 快捷歌单 ${info.quickPlaylistsCount} 个 · 收藏 ${info.favoritesCount} 首",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
            if (webdavMsg.isNotEmpty()) Text(webdavMsg, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary)
            settings.webdavLastSyncAt?.let { Text("上次同步时间戳：$it", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
private fun androidx.compose.foundation.lazy.LazyListScope.aboutSettings(state: AriaUiState, vm: AriaViewModel) {
    item {
        GlassSettingsGroup(title = "快捷键与操作") {
            Text("返回键：收起播放页或关闭当前弹层", style = MaterialTheme.typography.bodyMedium)
            Text("播放页 Aa：打开歌词排版设置", style = MaterialTheme.typography.bodyMedium)
            Text("均衡器：在「常规与音频」中打开", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
    item {
        val curVer = state.appVersion.ifBlank { "1.6.7" }
        GlassSettingsGroup(title = "软件更新与关于") {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                AriaBrandBadge(size = 44.dp)
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("Aria", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    Text("当前版本：v$curVer", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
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
                        LiquidGlassProgressBar(progress = prog.coerceIn(0f, 1f))
                        Text("正在下载更新包 ${(prog * 100).toInt()}%…", style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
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
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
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
        modifier = Modifier.size(size).clip(RoundedCornerShape(size * 0.25f)),
        contentAlignment = Alignment.Center
    ) {
        Image(
            painter = painterResource(R.drawable.ic_launcher_background),
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize()
        )
        Image(
            painter = painterResource(R.drawable.ic_launcher_foreground),
            contentDescription = "Aria",
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize()
        )
    }
}
