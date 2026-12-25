@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

package com.aria.music.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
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
import androidx.compose.foundation.lazy.LazyListScope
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
import androidx.compose.material3.CircularProgressIndicator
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
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.aria.music.R
import com.aria.music.data.formatBytes
import com.aria.music.data.sourceLabel
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.AriaGlassTopBar
import com.aria.music.ui.components.AriaSwitchMenuCapsule
import com.aria.music.ui.components.AriaTopBarMenuItem
import com.aria.music.ui.components.PlatformIcon
import com.aria.music.ui.components.platformBrandColor
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.theme.LocalAriaGlassPreferences
import com.aria.music.ui.theme.accentColorLabel
import com.aria.music.ui.theme.normalizeAccentKey
import com.aria.music.ui.theme.resolveAccentColor
import com.glassdesign.components.ButtonVariant
import com.glassdesign.components.GlassButton
import com.glassdesign.components.GlassCollapsibleSearchBar
import com.glassdesign.components.GlassDialog
import com.glassdesign.components.GlassDivider
import com.glassdesign.components.GlassEffectsSetting
import com.glassdesign.components.GlassField
import com.glassdesign.components.GlassProgress
import com.glassdesign.components.GlassSegmented
import com.glassdesign.components.GlassSegmentedOption
import com.glassdesign.components.GlassSettingsGroup
import com.glassdesign.components.GlassSlider
import com.glassdesign.components.GlassSwitch
import com.glassdesign.components.rememberGlassCollapsibleCapsuleState
import com.glassdesign.glass.GlassWallpaperBackground
import com.glassdesign.glass.crystalBackdropSource
import com.glassdesign.glass.glassCapsuleShape
import com.glassdesign.glass.glassShape
import com.glassdesign.glass.interactiveHighlight
import com.glassdesign.glass.rememberCrystalLayerBackdrop
import com.glassdesign.glass.rememberLiquidPressState
import com.glassdesign.icons.GlassIcon
import com.glassdesign.theme.GlassTheme
import com.glassdesign.tokens.GlassGeneratedTokens
import kotlinx.coroutines.launch
import uniffi.aria_uniffi.FfiAppSettings
import uniffi.aria_uniffi.FfiBackupInspectResult
import uniffi.aria_uniffi.FfiBackupScopeSelection
import uniffi.aria_uniffi.FfiWebDavConfig

private enum class SettingsCategory(
    val label: String,
    val shortLabel: String,
    val iconKey: String,
    val badgeTint: Color,
) {
    AUDIO("常规与音频", "音频", GlassGeneratedTokens.IconKey.SLIDERS, Color(0xFF5E5CE6)),
    STORAGE("缓存与存储", "存储", GlassGeneratedTokens.IconKey.HARD_DRIVE, Color(0xFF32ADE6)),
    APPEARANCE("外观与歌词", "外观", GlassGeneratedTokens.IconKey.PALETTE, Color(0xFFFF2D55)),
    BACKUP("备份与云同步", "同步", GlassGeneratedTokens.IconKey.CLOUD, Color(0xFF30D158)),
    ABOUT("快捷键与关于", "关于", GlassGeneratedTokens.IconKey.KEYBOARD, Color(0xFFFF9F0A)),
}

private data class SettingsSearchEntry(
    val category: SettingsCategory,
    val title: String,
    val subtitle: String,
    val keywords: String,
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
private val QUALITIES = listOf("128k" to "128k", "320k" to "320k", "flac" to "FLAC", "flac24bit" to "Hi-Res")
private val CACHE_LIMITS = listOf("256" to "256 MB", "512" to "512 MB", "1024" to "1 GB", "2048" to "2 GB", "4096" to "4 GB", "0" to "无限制")
private val PAGE_SIZES = listOf(20U, 50U, 100U, 200U)
private val BACKGROUND_EFFECTS = listOf("fluid" to "流体", "aurora" to "极光", "vortex" to "漩涡", "pulse" to "脉冲", "prism" to "棱镜")

@Composable
fun SettingsScreen(state: AriaUiState, vm: AriaViewModel) {
    if (state.showSourcesScreen) {
        SourcesScreen(state = state, vm = vm)
        return
    }

    val context = LocalContext.current
    val settings = state.settings
    val colors = GlassTheme.colors
    val contentInsets = LocalLiquidContentPadding.current
    val startPad = contentInsets.calculateLeftPadding(LayoutDirection.Ltr)
    val bottomPad = contentInsets.calculateBottomPadding()
    val wideScreen = LocalConfiguration.current.screenWidthDp >= 1000
    var selectedCategory by rememberSaveable { mutableStateOf(SettingsCategory.AUDIO.ordinal) }
    var settingsQuery by rememberSaveable { mutableStateOf("") }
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
        favorites = scopeFavorites,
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
            runCatching {
                context.contentResolver.takePersistableUriPermission(
                    uri,
                    android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                )
            }
            vm.setFavoriteCacheTreeUri(uri)
        }
    }
    val downloadDirPickerLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri: Uri? ->
        if (uri != null && settings != null) {
            runCatching {
                context.contentResolver.takePersistableUriPermission(
                    uri,
                    android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                )
            }
            vm.saveSettings(settings.copy(downloadDir = uri.toString()))
        }
    }

    val density = LocalDensity.current
    val statusBarTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val settingsBackdrop = rememberCrystalLayerBackdrop()
    val searchCapsuleState = rememberGlassCollapsibleCapsuleState(initialExpanded = false)
    val pagerState = rememberPagerState(initialPage = selectedCategory.coerceIn(0, 4)) { SettingsCategory.entries.size }
    var topBarHeight by remember { mutableStateOf(statusBarTop + 60.dp) }
    val topClearance = topBarHeight

    val categoryMenuItems = remember {
        SettingsCategory.entries.map { cat ->
            AriaTopBarMenuItem(
                value = cat.ordinal,
                label = cat.shortLabel,
                iconKey = cat.iconKey,
                subtitle = cat.label,
            )
        }
    }

    Box(modifier = Modifier.fillMaxSize().imePadding()) {
        if (settings == null) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    CircularProgressIndicator(color = colors.accent)
                    Text("正在加载设置…", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs13)
                    Text("若长时间未加载，请返回后重试", color = colors.textTertiary, fontSize = GlassGeneratedTokens.Typography.fs12)
                }
            }
        } else {
            pendingConfirmation?.let { (title, action) ->
                GlassDialog(
                    open = true,
                    title = title,
                    description = "此操作可能移除本地数据，且无法撤销。请确认后继续。",
                    onDismiss = { pendingConfirmation = null },
                    actions = {
                        GlassButton(label = "取消", onClick = { pendingConfirmation = null })
                        GlassButton(
                            label = "确认",
                            variant = ButtonVariant.Danger,
                            onClick = {
                                action()
                                pendingConfirmation = null
                            },
                        )
                    },
                )
            }

            val content: @Composable (SettingsCategory, Dp, Boolean) -> Unit = { category, listTopPad, showInContentStrip ->
                SettingsCategoryList(
                    category = category,
                    state = state,
                    settings = settings,
                    vm = vm,
                    topPad = listTopPad,
                    bottomPad = bottomPad,
                    showCategoryStrip = showInContentStrip,
                    selectedCategory = selectedCategory,
                    tabRowState = tabRowState,
                    onSelectCategory = { idx ->
                        selectedCategory = idx
                        scope.launch { pagerState.animateScrollToPage(idx) }
                    },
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
                    onPickDownloadDir = {
                        downloadDirPickerLauncher.launch(settings.downloadDir.takeIf { it.isNotBlank() }?.let(Uri::parse))
                    },
                    onOpenSources = { vm.setShowSourcesScreen(true) },
                    onExport = {
                        if (hasAnyScope) exportLauncher.launch("aria-backup.json")
                        else vm.showToast("请至少选择一项需要导出的内容")
                    },
                    onImport = {
                        if (hasAnyScope) importLauncher.launch(arrayOf("application/json", "*/*"))
                        else vm.showToast("请至少选择一项需要恢复的内容")
                    },
                    onConfirm = { title, action -> pendingConfirmation = title to action },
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

            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .crystalBackdropSource(settingsBackdrop)
                    .nestedScroll(searchCapsuleState.nestedScrollConnection),
            ) {
                GlassWallpaperBackground(
                    colors = colors,
                    showAmbientOrbs = true,
                    modifier = Modifier.fillMaxSize(),
                )
                Box(modifier = Modifier.fillMaxSize().padding(start = startPad)) {
                    if (queryLower.isNotEmpty()) {
                        val searchRowShape = glassShape(GlassGeneratedTokens.Radii.md)
                        LazyColumn(
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = topClearance + 4.dp, bottom = bottomPad + 76.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            item {
                                Text(
                                    text = if (matchedEntries.isEmpty()) "未找到匹配的设置项" else "找到 ${matchedEntries.size} 项设置",
                                    fontSize = GlassGeneratedTokens.Typography.fs12,
                                    color = colors.textSecondary,
                                    modifier = Modifier.padding(horizontal = 4.dp, vertical = 2.dp),
                                )
                            }
                            items(matchedEntries) { entry ->
                                val rowHighlight = rememberLiquidPressState()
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
                                                scope.launch { pagerState.animateScrollToPage(entry.category.ordinal) }
                                            },
                                        )
                                        .padding(horizontal = 14.dp, vertical = 12.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    CategoryIconBadge(iconKey = entry.category.iconKey, tint = entry.category.badgeTint, size = 32.dp)
                                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                        Text(
                                            text = entry.title,
                                            fontSize = GlassGeneratedTokens.Typography.fs15,
                                            fontWeight = FontWeight.SemiBold,
                                            color = colors.textPrimary,
                                        )
                                        Text(
                                            text = "${entry.category.label} · ${entry.subtitle}",
                                            fontSize = GlassGeneratedTokens.Typography.fs12,
                                            color = colors.textSecondary,
                                        )
                                    }
                                    GlassIcon(
                                        key = GlassGeneratedTokens.IconKey.CHEVRON_RIGHT,
                                        size = 16.dp,
                                        tint = colors.textTertiary,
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
                                    .padding(start = 12.dp, end = 12.dp, top = topClearance + 4.dp, bottom = bottomPad + 20.dp),
                            )
                            GlassDivider(vertical = true)
                            Box(Modifier.weight(1f).fillMaxSize(), contentAlignment = Alignment.TopCenter) {
                                Box(Modifier.widthIn(max = 760.dp).fillMaxSize()) {
                                    content(selected, topClearance + 4.dp, false)
                                }
                            }
                        }
                    } else {
                        LaunchedEffect(pagerState.currentPage) {
                            selectedCategory = pagerState.currentPage
                            tabRowState.animateScrollToItem(pagerState.currentPage)
                        }
                        HorizontalPager(
                            state = pagerState,
                            modifier = Modifier.fillMaxSize(),
                        ) { page ->
                            content(SettingsCategory.entries[page], topClearance + 30.dp, false)
                        }
                    }
                }
            }
        }

        AriaGlassTopBar(
            title = "设置",
            canGoBack = state.canGoBack,
            canGoForward = state.canGoForward,
            onBack = { vm.goBack() },
            onForward = { vm.goForward() },
            backdrop = settingsBackdrop,
            onBarHeightMeasured = { topBarHeight = it },
            modifier = Modifier.align(Alignment.TopCenter),
            trailing = if (settings != null && !wideScreen) {
                {
                    AriaSwitchMenuCapsule(
                        items = categoryMenuItems,
                        selected = selectedCategory,
                        onSelect = { idx ->
                            selectedCategory = idx
                            settingsQuery = ""
                            scope.launch { pagerState.animateScrollToPage(idx) }
                        },
                        showLabel = false,
                    )
                }
            } else {
                null
            },
        )
    }
}

@Composable
private fun CategoryIconBadge(
    iconKey: String,
    tint: Color,
    size: Dp = 30.dp,
) {
    val shape = glassShape(GlassGeneratedTokens.Radii.xs)
    Box(
        modifier = Modifier
            .size(size)
            .clip(shape)
            .background(tint.copy(alpha = 0.14f), shape),
        contentAlignment = Alignment.Center,
    ) {
        GlassIcon(key = iconKey, size = size * 0.56f, tint = tint)
    }
}

@Composable
private fun SettingsCategoryRail(
    selected: SettingsCategory,
    onSelect: (SettingsCategory) -> Unit,
    modifier: Modifier = Modifier,
) {
    val colors = GlassTheme.colors
    val itemShape = glassShape(GlassGeneratedTokens.Radii.md)
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        SettingsCategory.entries.forEach { category ->
            val active = category == selected
            val highlightState = rememberLiquidPressState()
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(itemShape)
                    .background(if (active) colors.accentSoft else Color.Transparent, itemShape)
                    .interactiveHighlight(state = highlightState, shape = itemShape, enableJelly = false)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        role = Role.Tab,
                    ) { onSelect(category) }
                    .padding(horizontal = 12.dp, vertical = 11.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                CategoryIconBadge(
                    iconKey = category.iconKey,
                    tint = if (active) colors.accent else category.badgeTint,
                    size = 30.dp,
                )
                Text(
                    text = category.label,
                    color = if (active) colors.accent else colors.textPrimary,
                    fontSize = GlassGeneratedTokens.Typography.fs13,
                    fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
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
    topPad: Dp,
    bottomPad: Dp,
    showCategoryStrip: Boolean,
    selectedCategory: Int,
    tabRowState: androidx.compose.foundation.lazy.LazyListState,
    onSelectCategory: (Int) -> Unit,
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
    onConfirm: (String, () -> Unit) -> Unit,
) {
    val colors = GlassTheme.colors
    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = topPad, bottom = bottomPad + 76.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        if (showCategoryStrip) {
            item(key = "cat_strip") {
                LazyRow(
                    state = tabRowState,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    itemsIndexed(SettingsCategory.entries) { idx, cat ->
                        val active = idx == selectedCategory
                        val shape = glassCapsuleShape()
                        val pressState = rememberLiquidPressState()
                        Row(
                            modifier = Modifier
                                .height(34.dp)
                                .interactiveHighlight(
                                    state = pressState,
                                    shape = shape,
                                    highlightColor = if (active) colors.accent else Color.Unspecified,
                                    enableJelly = false,
                                )
                                .clip(shape)
                                .background(if (active) colors.accentSoft else colors.surfaceCard, shape)
                                .border(
                                    if (active) 0.9.dp else 0.6.dp,
                                    if (active) colors.accent.copy(alpha = 0.62f) else colors.lineSoft,
                                    shape,
                                )
                                .clickable(
                                    interactionSource = remember { MutableInteractionSource() },
                                    indication = null,
                                    role = Role.Tab,
                                    onClick = { onSelectCategory(idx) },
                                )
                                .padding(horizontal = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            GlassIcon(
                                key = cat.iconKey,
                                size = 14.dp,
                                tint = if (active) colors.accent else colors.textSecondary,
                            )
                            Text(
                                text = cat.shortLabel,
                                color = if (active) colors.textPrimary else colors.textPrimary.copy(alpha = 0.86f),
                                fontSize = GlassGeneratedTokens.Typography.fs12,
                                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                                maxLines = 1,
                            )
                        }
                    }
                }
            }
        }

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
                onConfirm = onConfirm,
            )
            SettingsCategory.ABOUT -> aboutSettings(state, vm)
        }
    }
}

private fun LazyListScope.audioSettings(
    state: AriaUiState,
    settings: FfiAppSettings,
    vm: AriaViewModel,
    onPickDownloadDir: () -> Unit,
    onOpenSources: () -> Unit,
) {
    item {
        val colors = GlassTheme.colors
        GlassSettingsGroup(title = "音质与默认音源", description = "播放音质与搜索默认来源") {
            SettingsPillGroup(QUALITIES, settings.quality, label = "默认音质") { vm.saveSettings(settings.copy(quality = it)) }
            GlassDivider()
            Text("默认搜索音源", color = colors.textPrimary, fontSize = GlassGeneratedTokens.Typography.fs13, fontWeight = FontWeight.Medium)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsOptionPill(
                    label = "全平台聚合搜索",
                    selected = settings.defaultSource == "all",
                    platformSource = "all",
                    modifier = Modifier.fillMaxWidth(),
                    centerContent = true,
                    onClick = { vm.saveSettings(settings.copy(defaultSource = "all")) },
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf("wy" to "网易云", "tx" to "QQ", "kg" to "酷狗", "kw" to "酷我").forEach { (id, text) ->
                        SettingsOptionPill(
                            label = text,
                            selected = settings.defaultSource == id,
                            platformSource = id,
                            modifier = Modifier.weight(1f),
                            centerContent = true,
                            horizontalPadding = 6.dp,
                            onClick = { vm.saveSettings(settings.copy(defaultSource = id)) },
                        )
                    }
                }
            }
            Text("当前默认：${sourceLabel(settings.defaultSource)}", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
            GlassDivider()
            GlassButton(
                label = "打开均衡器 (${settings.eqPreset.uppercase()})",
                icon = GlassGeneratedTokens.IconKey.SLIDERS,
                onClick = { vm.setShowEqSheet(true) },
            )
        }
    }
    item {
        val colors = GlassTheme.colors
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
                    text = if (activeIds.isEmpty()) "导入、排序与测试自定义音源" else "按优先级顺延，失败自动切换",
                    color = colors.textSecondary,
                    fontSize = GlassGeneratedTokens.Typography.fs12,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f).padding(end = 12.dp),
                )
                GlassButton(label = "管理音源", variant = ButtonVariant.Default, onClick = onOpenSources)
            }
        }
    }
    item {
        val colors = GlassTheme.colors
        GlassSettingsGroup(title = "列表与下载") {
            SettingsPillGroup(
                PAGE_SIZES.map { it.toString() to "${it} 条" },
                settings.pageSize.toString(),
                label = "列表每页数量",
                hint = "用于搜索结果及支持分页的列表",
            ) {
                vm.saveSettings(settings.copy(pageSize = it.toUInt()))
            }
            GlassDivider()
            Text("下载目录", color = colors.textPrimary, fontSize = GlassGeneratedTokens.Typography.fs13, fontWeight = FontWeight.Medium)
            Text(settings.downloadDir.ifBlank { "未设置，使用应用默认目录" }, color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                GlassButton(label = "选择下载目录", onClick = onPickDownloadDir)
                if (settings.downloadDir.isNotBlank()) {
                    GlassButton(label = "恢复默认目录", onClick = { vm.saveSettings(settings.copy(downloadDir = "")) })
                }
            }
        }
    }
}

private fun LazyListScope.storageSettings(
    state: AriaUiState,
    settings: FfiAppSettings,
    vm: AriaViewModel,
    onPickCacheDir: () -> Unit,
    onConfirm: (String, () -> Unit) -> Unit,
) {
    item {
        GlassSettingsGroup(title = "普通缓存", description = "在线试听音频与歌词缓存") {
            SettingsSwitch("启用普通缓存", "关闭后不再写入新的试听缓存", settings.cacheEnabled) { vm.saveSettings(settings.copy(cacheEnabled = it)) }
            GlassDivider()
            SettingsSwitch("预缓存下一首", "播放当前歌曲时提前缓存下一首", settings.prefetchNext, settings.cacheEnabled) { vm.saveSettings(settings.copy(prefetchNext = it)) }
            GlassDivider()
            SettingsSwitch("收藏/歌单缓存保护", "清理普通缓存时保留收藏与歌单缓存", settings.protectFavoriteCache) { vm.saveSettings(settings.copy(protectFavoriteCache = it)) }
            GlassDivider()
            SettingsPillGroup(CACHE_LIMITS, settings.cacheMaxMb.toString(), label = "普通缓存容量上限") {
                vm.saveSettings(settings.copy(cacheMaxMb = it.toULong()))
            }
            GlassDivider()
            SettingsSwitch("曲库歌曲自动离线缓存", "将曲库歌曲保存为可离线播放的缓存", settings.libraryDownloadCacheEnabled) {
                vm.saveSettings(settings.copy(libraryDownloadCacheEnabled = it))
            }
        }
    }
    item {
        val colors = GlassTheme.colors
        val cs = state.cacheStats
        GlassSettingsGroup(title = "存储占用与清理") {
            Text("在线试听缓存：${cs?.audioCount ?: 0} 首 (${formatBytes((cs?.audioBytes ?: 0UL).toLong())})", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
            Text("歌词缓存：${cs?.lyricCount ?: 0} 首 (${formatBytes((cs?.lyricBytes ?: 0UL).toLong())})", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                GlassButton(label = "清空普通缓存", onClick = { onConfirm("清空普通缓存？") { vm.clearCache("all") } })
                if ((cs?.libraryDownloadCount ?: 0UL) > 0UL) {
                    GlassButton(label = "清理旧版曲库缓存", onClick = { onConfirm("清理旧版曲库缓存？") { vm.clearCache("library_downloads") } })
                }
            }
        }
    }
    item {
        val colors = GlassTheme.colors
        val fc = state.favoriteCache
        GlassSettingsGroup(title = "收藏歌曲提前缓存") {
            SettingsSwitch("自动提前缓存已收藏/喜欢歌曲", "以真实音乐文件保存；切换音源、取消收藏或不足45秒将自动清除", fc.enabled) { vm.setAutoCacheFavorites(it) }
            GlassDivider()
            Text("缓存路径：${fc.displayPath}", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                GlassButton(label = "选择路径", onClick = onPickCacheDir)
                if (fc.customTreeUri != null) GlassButton(label = "恢复默认路径", onClick = { vm.setFavoriteCacheTreeUri(null) })
            }
            GlassDivider()
            Text("已缓存：${fc.cachedCount} / ${state.favorites.count { it.source != "local" }} 首 (${formatBytes(fc.totalBytes)})", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
            if (fc.isSyncing && fc.syncingTotal > 0) {
                val frac = (fc.syncingDone.toFloat() / fc.syncingTotal.toFloat()).coerceIn(0f, 1f) * 100f
                GlassProgress(value = frac)
                Text("正在缓存 (${fc.syncingDone}/${fc.syncingTotal})：${fc.syncingTrackName.orEmpty()}", color = colors.accent, fontSize = GlassGeneratedTokens.Typography.fs11)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                GlassButton(
                    label = if (fc.isSyncing) "缓存中…" else "立即同步缓存",
                    variant = ButtonVariant.Primary,
                    disabled = fc.isSyncing,
                    onClick = { vm.syncFavoritesCacheNow() },
                )
                GlassButton(
                    label = "识别已有缓存",
                    disabled = fc.isSyncing,
                    onClick = { vm.scanExistingFavoriteCache() },
                )
                GlassButton(
                    label = "清空喜欢缓存",
                    onClick = { onConfirm("清空喜欢缓存？") { vm.clearFavoriteCache() } },
                )
            }
            if (fc.unrecognizedKeys.isNotEmpty()) {
                GlassDivider()
                Text("已过滤无法识别(<45s)曲目：${fc.unrecognizedKeys.size} 首", color = colors.danger, fontSize = GlassGeneratedTokens.Typography.fs12)
                GlassButton(label = "清除标记", onClick = { vm.clearUnrecognizedMarks() })
            }
        }
    }
}

private fun LazyListScope.appearanceSettings(settings: FfiAppSettings, vm: AriaViewModel) {
    item {
        val colors = GlassTheme.colors
        val glassPrefs = LocalAriaGlassPreferences.current
        GlassSettingsGroup(title = "外观主题与玻璃", description = "切换明暗风格、强调色与全局通透度曲线") {
            SettingsPillGroup(THEME_MODES, settings.themeMode) { vm.saveSettings(settings.copy(themeMode = it)) }
            GlassDivider()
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
            GlassDivider()
            val activeAccentKey = normalizeAccentKey(settings.accentColor)
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Box(Modifier.size(10.dp).clip(CircleShape).background(resolveAccentColor(activeAccentKey)))
                Text("强调色 · ${accentColorLabel(activeAccentKey)}", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12, fontWeight = FontWeight.Medium)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ACCENTS.forEach { (id, label) ->
                    SettingsOptionPill(
                        label = label,
                        selected = activeAccentKey == id,
                        tintOverride = resolveAccentColor(id),
                        onClick = { vm.saveSettings(settings.copy(accentColor = id)) },
                    )
                }
            }
            GlassDivider()
            SettingsPillGroup(listOf("square" to "方形封面", "vinyl" to "黑胶唱片"), settings.npCoverMode, label = "封面模式") { vm.saveSettings(settings.copy(npCoverMode = it)) }
            GlassDivider()
            SettingsSwitch("播放页背景流动", "封面背景缓慢流动", settings.npBgFlow) { vm.saveSettings(settings.copy(npBgFlow = it)) }
            SettingsPillGroup(BACKGROUND_EFFECTS, settings.npBgEffect, label = "背景动效") {
                vm.saveSettings(settings.copy(npBgEffect = it, npBgFlow = true))
            }
            SettingsSlider(
                "背景动效强度",
                settings.npBgIntensity.toFloat(),
                "%.2f".format(settings.npBgIntensity),
                0.2f..1.8f,
                step = 0.01f,
                onChange = { value -> vm.previewSettings { it.copy(npBgIntensity = value.toDouble()) } },
                onFinished = { vm.persistCurrentSettings() },
            )
            SettingsSlider(
                "背景流动速度",
                settings.npBgSpeed.toFloat(),
                "%.2f".format(settings.npBgSpeed),
                0.4f..2.5f,
                step = 0.01f,
                onChange = { value -> vm.previewSettings { it.copy(npBgSpeed = value.toDouble()) } },
                onFinished = { vm.persistCurrentSettings() },
            )
        }
    }
    item {
        GlassSettingsGroup(title = "歌词排版", description = "设置会实时预览，停止拖动后保存") {
            SettingsSwitch("显示双语翻译歌词", null, settings.showTranslation) { vm.saveSettings(settings.copy(showTranslation = it)) }
            GlassDivider()
            SettingsSlider("歌词字号", settings.lyricFontSize.toFloat(), "${settings.lyricFontSize.toInt()}sp", 16f..40f, onChange = { v -> vm.previewSettings { it.copy(lyricFontSize = v.toDouble()) } }, onFinished = { vm.persistCurrentSettings() })
            SettingsSlider("歌词行间距", settings.lyricLineGap.toFloat(), "${settings.lyricLineGap.toInt()}dp", 8f..44f, onChange = { v -> vm.previewSettings { it.copy(lyricLineGap = v.toDouble()) } }, onFinished = { vm.persistCurrentSettings() })
            SettingsSlider("高亮行放大", settings.lyricActiveScale.toFloat(), "${"%.2f".format(settings.lyricActiveScale)}x", 1.0f..1.36f, step = 0.01f, onChange = { v -> vm.previewSettings { it.copy(lyricActiveScale = v.toDouble()) } }, onFinished = { vm.persistCurrentSettings() })
            SettingsSlider("非当前行压暗", settings.lyricDimStrength.toFloat(), "${"%.2f".format(settings.lyricDimStrength)}", 0f..1.5f, step = 0.01f, onChange = { v -> vm.previewSettings { it.copy(lyricDimStrength = v.toDouble()) } }, onFinished = { vm.persistCurrentSettings() })
            SettingsSlider("远景柔焦", settings.lyricBlurStrength.toFloat(), "${"%.2f".format(settings.lyricBlurStrength)}", 0f..1.5f, step = 0.01f, onChange = { v -> vm.previewSettings { it.copy(lyricBlurStrength = v.toDouble()) } }, onFinished = { vm.persistCurrentSettings() })
            val anchor = settings.lyricAnchorOffset.toFloat().coerceIn(-0.20f, 0.30f)
            SettingsSlider(
                "高亮行高度位置",
                anchor,
                if (kotlin.math.abs(anchor) < 0.01f) "默认位置" else "${if (anchor < 0) "偏高 -" else "偏低 +"}${(kotlin.math.abs(anchor) * 100).toInt()}%",
                -0.20f..0.30f,
                0.02f,
                onChange = { value ->
                    vm.previewSettings { it.copy(lyricAnchorOffset = (kotlin.math.round(value * 50f) / 50f).toDouble()) }
                },
                onFinished = { vm.persistCurrentSettings() },
            )
            GlassDivider()
            SettingsPillGroup(listOf("left" to "左对齐", "center" to "居中"), settings.lyricAlign, label = "歌词对齐方式") { vm.saveSettings(settings.copy(lyricAlign = it)) }
            GlassButton(label = "恢复默认排版", onClick = { vm.resetLyricStyle() })
        }
    }
}

private fun LazyListScope.backupSettings(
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
    onConfirm: (String, () -> Unit) -> Unit,
) {
    item {
        val colors = GlassTheme.colors
        val quickCount = state.playlists.count { it.pinned }
        GlassSettingsGroup(title = "云同步与备份对象", description = "选择导出、上传或恢复的数据模块") {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                GlassButton(label = "全选", onClick = onSelectAllScopes)
                GlassButton(label = "仅歌单与收藏", onClick = onSelectPlaylistAndFavScopes)
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                SettingsOptionPill("自定义音源 (${state.lxSources.size})", scopes.sources) { onToggleScope("sources", !scopes.sources) }
                SettingsOptionPill("应用设置", scopes.settings) { onToggleScope("settings", !scopes.settings) }
                SettingsOptionPill("自建歌单 (${state.playlists.size})", scopes.playlists) { onToggleScope("playlists", !scopes.playlists) }
                SettingsOptionPill("快捷歌单 ($quickCount)", scopes.quickPlaylists) { onToggleScope("quickPlaylists", !scopes.quickPlaylists) }
                SettingsOptionPill("我喜欢的 (${state.favorites.size})", scopes.favorites) { onToggleScope("favorites", !scopes.favorites) }
            }
            GlassDivider()
            Text("恢复模式", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
            GlassSegmented(
                options = listOf(
                    GlassSegmentedOption("merge", "合并去重"),
                    GlassSegmentedOption("replace", "覆盖替换"),
                ),
                value = if (mergeRestore) "merge" else "replace",
                onValueChange = { onMergeRestore(it == "merge") },
                compact = true,
            )
            GlassDivider()
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                GlassButton(label = "导出 JSON", disabled = !hasAnyScope, onClick = onExport)
                GlassButton(label = "导入 JSON", disabled = !hasAnyScope, onClick = onImport)
            }
        }
    }
    item {
        val colors = GlassTheme.colors
        GlassSettingsGroup(title = "WebDAV 云同步", description = "坚果云兼容 · 支持上传、预览与拉取恢复") {
            SettingsFieldRow(label = "服务器地址", value = webdavUrl, onValueChange = onWebdavUrl, placeholder = "https://dav.jianguoyun.com/dav/")
            SettingsFieldRow(label = "用户名（邮箱）", value = webdavUser, onValueChange = onWebdavUser, placeholder = "")
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("应用专用密码", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12, fontWeight = FontWeight.Medium)
                val shape = glassShape(GlassGeneratedTokens.Radii.sm)
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(shape)
                        .background(colors.surfaceWell, shape)
                        .border(0.8.dp, colors.line, shape)
                        .padding(horizontal = GlassGeneratedTokens.Spacing.s6, vertical = GlassGeneratedTokens.Spacing.s4),
                ) {
                    androidx.compose.foundation.text.BasicTextField(
                        value = webdavPass,
                        onValueChange = onWebdavPass,
                        singleLine = true,
                        visualTransformation = PasswordVisualTransformation(),
                        textStyle = androidx.compose.ui.text.TextStyle(color = colors.textPrimary, fontSize = GlassGeneratedTokens.Typography.fs13),
                        cursorBrush = androidx.compose.ui.graphics.SolidColor(colors.accent),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
            SettingsFieldRow(label = "远程路径", value = webdavPath, onValueChange = onWebdavPath, placeholder = "")
            val cfg = FfiWebDavConfig(webdavUrl, webdavUser, webdavPass, webdavPath)
            GlassDivider()
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                GlassButton(label = "测试", onClick = { vm.testWebDav(cfg) { onWebdavMessage(it) } })
                GlassButton(
                    label = "预览云端",
                    onClick = {
                        vm.inspectWebDav(cfg) { res ->
                            res.onSuccess { info ->
                                onInspectedBackup(info)
                                onWebdavMessage("云端预览：音源 ${info.sourcesCount} 个 · 歌单 ${info.playlistsCount} 个 · 快捷歌单 ${info.quickPlaylistsCount} 个 · 收藏 ${info.favoritesCount} 首")
                            }.onFailure { err ->
                                onWebdavMessage("预览失败：${err.message}")
                            }
                        }
                    },
                )
                GlassButton(
                    label = "上传",
                    variant = ButtonVariant.Primary,
                    disabled = !hasAnyScope,
                    onClick = {
                        if (hasAnyScope) vm.uploadWebDav(cfg, scopes) { onWebdavMessage(it) }
                        else vm.showToast("请至少选择一项需要上传同步的内容")
                    },
                )
                GlassButton(
                    label = "拉取恢复",
                    disabled = !hasAnyScope,
                    onClick = {
                        if (!hasAnyScope) {
                            vm.showToast("请至少选择一项需要恢复的内容")
                        } else if (mergeRestore) {
                            vm.downloadWebDav(cfg, scopes, true) { onWebdavMessage(it) }
                        } else {
                            onConfirm("覆盖替换恢复？") { vm.downloadWebDav(cfg, scopes, false) { onWebdavMessage(it) } }
                        }
                    },
                )
            }
            inspectedBackup?.let { info ->
                val previewShape = glassShape(GlassGeneratedTokens.Radii.sm)
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(previewShape)
                        .background(colors.surfaceWell, previewShape)
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Text(
                        text = "云端备份概览 · v${info.appVersion.ifBlank { "未知" }}",
                        fontSize = GlassGeneratedTokens.Typography.fs12,
                        fontWeight = FontWeight.SemiBold,
                        color = colors.accent,
                    )
                    Text(
                        text = "音源 ${info.sourcesCount} 个 · 自建歌单 ${info.playlistsCount} 个（${info.playlistTracksCount} 首）· 快捷歌单 ${info.quickPlaylistsCount} 个 · 收藏 ${info.favoritesCount} 首",
                        fontSize = GlassGeneratedTokens.Typography.fs12,
                        color = colors.textSecondary,
                    )
                }
            }
            if (webdavMsg.isNotEmpty()) Text(webdavMsg, color = colors.accent, fontSize = GlassGeneratedTokens.Typography.fs12)
            settings.webdavLastSyncAt?.let { Text("上次同步时间戳：$it", color = colors.textTertiary, fontSize = GlassGeneratedTokens.Typography.fs11) }
        }
    }
}

private fun LazyListScope.aboutSettings(state: AriaUiState, vm: AriaViewModel) {
    item {
        val colors = GlassTheme.colors
        GlassSettingsGroup(title = "快捷键与操作") {
            Text("返回键：收起播放页或沿历史栈后退", color = colors.textPrimary, fontSize = GlassGeneratedTokens.Typography.fs13)
            Text("顶栏 < | >：跨页面前进 / 后退历史导航", color = colors.textPrimary, fontSize = GlassGeneratedTokens.Typography.fs13)
            Text("播放页 Aa：打开歌词排版设置", color = colors.textPrimary, fontSize = GlassGeneratedTokens.Typography.fs13)
            Text("均衡器：在「常规与音频」中打开", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
        }
    }
    item {
        val colors = GlassTheme.colors
        val curVer = state.appVersion.ifBlank { "1.7.13" }
        GlassSettingsGroup(title = "软件更新与关于") {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                AriaBrandBadge(size = 44.dp)
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("Aria", color = colors.textPrimary, fontSize = GlassGeneratedTokens.Typography.fs17, fontWeight = FontWeight.SemiBold)
                    Text("当前版本：v$curVer", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
                }
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                GlassButton(
                    label = if (state.isCheckingUpdate) "检查中…" else "检查更新",
                    disabled = state.isCheckingUpdate || state.isDownloadingUpdate,
                    onClick = { vm.checkForUpdates(silent = false) },
                )
                GlassButton(label = "发布页", onClick = { vm.openReleasePage() })
            }
            val upd = state.updateInfo
            if (upd != null) {
                GlassDivider()
                if (upd.hasUpdate) {
                    val sizeLabel = if (upd.assetSize > 0L) " (${formatBytes(upd.assetSize)})" else ""
                    Text("发现新版本 v${upd.latestVersion}${upd.assetName?.let { " · $it$sizeLabel" } ?: ""}", color = colors.accent, fontSize = GlassGeneratedTokens.Typography.fs13, fontWeight = FontWeight.SemiBold)
                    if (upd.releaseNotes.isNotBlank()) Text(upd.releaseNotes, color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
                    val prog = state.updateDownloadProgress
                    if (state.isDownloadingUpdate && prog != null) {
                        GlassProgress(value = prog.coerceIn(0f, 1f) * 100f)
                        Text("正在下载更新包 ${(prog * 100).toInt()}%…", color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs11)
                    }
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        GlassButton(
                            label = when {
                                state.isDownloadingUpdate -> "下载中…"
                                !state.downloadedApkPath.isNullOrBlank() -> "立即安装 APK"
                                !upd.downloadUrl.isNullOrBlank() -> "下载并安装更新"
                                else -> "前往下载页"
                            },
                            variant = ButtonVariant.Primary,
                            disabled = state.isDownloadingUpdate,
                            onClick = { vm.downloadAndInstallUpdate() },
                        )
                        GlassButton(label = "浏览器下载", onClick = { vm.openReleasePage(upd.htmlUrl) })
                    }
                } else {
                    Text("当前已是最新版本 (v${upd.currentVersion})", color = colors.accent, fontSize = GlassGeneratedTokens.Typography.fs12)
                }
            }
            Text("Aria · 为聆听而生", color = colors.textTertiary, fontSize = GlassGeneratedTokens.Typography.fs12, textAlign = TextAlign.Center, modifier = Modifier.fillMaxWidth())
        }
    }
}

@Composable
private fun SettingsFieldRow(
    label: String,
    value: String,
    onValueChange: (String) -> Unit,
    placeholder: String,
) {
    val colors = GlassTheme.colors
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(label, color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12, fontWeight = FontWeight.Medium)
        GlassField(value = value, onValueChange = onValueChange, placeholder = placeholder, singleLine = true)
    }
}

@Composable
private fun SettingsOptionPill(
    label: String,
    selected: Boolean,
    modifier: Modifier = Modifier,
    platformSource: String? = null,
    tintOverride: Color = Color.Unspecified,
    centerContent: Boolean = false,
    horizontalPadding: Dp = 12.dp,
    onClick: () -> Unit,
) {
    val colors = GlassTheme.colors
    val shape = glassCapsuleShape()
    val pressState = rememberLiquidPressState()
    val accent = if (tintOverride != Color.Unspecified) tintOverride else colors.accent
    val bg = if (selected) accent.copy(alpha = if (colors.isDark) 0.28f else 0.14f) else colors.surfaceWell
    val borderColor = if (selected) accent.copy(alpha = 0.65f) else colors.lineSoft
    val fg = if (selected) colors.textPrimary else colors.textPrimary.copy(alpha = 0.84f)
    val iconFg = if (selected) {
        if (platformSource != null && platformSource != "all") {
            platformBrandColor(platformSource, colors.isDark) ?: colors.textPrimary
        } else {
            colors.textPrimary
        }
    } else {
        colors.textSecondary
    }

    Row(
        modifier = modifier
            .height(34.dp)
            .interactiveHighlight(state = pressState, shape = shape, highlightColor = if (selected) accent else Color.Unspecified, enableJelly = false)
            .clip(shape)
            .background(bg, shape)
            .border(0.6.dp, borderColor, shape)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = horizontalPadding),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = if (centerContent) {
            Arrangement.spacedBy(5.dp, Alignment.CenterHorizontally)
        } else {
            Arrangement.spacedBy(6.dp)
        },
    ) {
        if (platformSource != null) {
            PlatformIcon(
                source = platformSource,
                size = 13.dp,
                tint = iconFg,
                branded = selected && platformSource != "all",
            )
        }
        Text(
            text = label,
            color = fg,
            fontSize = GlassGeneratedTokens.Typography.fs12,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SettingsPillGroup(
    options: List<Pair<String, String>>,
    selected: String,
    label: String? = null,
    hint: String? = null,
    onSelect: (String) -> Unit,
) {
    val colors = GlassTheme.colors
    if (label != null) Text(label, color = colors.textPrimary, fontSize = GlassGeneratedTokens.Typography.fs13, fontWeight = FontWeight.Medium)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        options.forEach { (id, text) ->
            SettingsOptionPill(label = text, selected = selected == id, onClick = { onSelect(id) })
        }
    }
    if (hint != null) Text(hint, color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
}

@Composable
private fun SettingsSwitch(
    title: String,
    subtitle: String?,
    checked: Boolean,
    enabled: Boolean = true,
    onChange: (Boolean) -> Unit,
) {
    val colors = GlassTheme.colors
    Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, color = colors.textPrimary, fontSize = GlassGeneratedTokens.Typography.fs13, fontWeight = FontWeight.Medium)
            if (subtitle != null) Text(subtitle, color = colors.textSecondary, fontSize = GlassGeneratedTokens.Typography.fs12)
        }
        GlassSwitch(checked = checked, onCheckedChange = onChange, disabled = !enabled)
    }
}

@Composable
private fun SettingsSlider(
    label: String,
    value: Float,
    valueLabel: String,
    range: ClosedFloatingPointRange<Float>,
    step: Float = 1f,
    enabled: Boolean = true,
    onChange: (Float) -> Unit,
    onFinished: () -> Unit = {},
) {
    val colors = GlassTheme.colors
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(label, color = colors.textPrimary, fontSize = GlassGeneratedTokens.Typography.fs12)
            Text(valueLabel, color = colors.accent, fontSize = GlassGeneratedTokens.Typography.fs12, fontWeight = FontWeight.SemiBold)
        }
        GlassSlider(
            value = value.coerceIn(range).toDouble(),
            onValueChange = { v ->
                if (enabled) {
                    val next = (kotlin.math.round(v.toFloat() / step) * step).coerceIn(range)
                    onChange(next)
                    onFinished()
                }
            },
            min = range.start.toDouble(),
            max = range.endInclusive.toDouble(),
            step = step.toDouble().coerceAtLeast(0.001),
        )
    }
}

@Composable
private fun AriaBrandBadge(size: Dp = 44.dp) {
    Box(
        modifier = Modifier.size(size).clip(RoundedCornerShape(size * 0.25f)),
        contentAlignment = Alignment.Center,
    ) {
        Image(
            painter = painterResource(R.drawable.ic_launcher_background),
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize(),
        )
        Image(
            painter = painterResource(R.drawable.ic_launcher_foreground),
            contentDescription = "Aria",
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize(),
        )
    }
}
