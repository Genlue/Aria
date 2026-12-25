package com.aria.music.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.AriaGlassTopBar
import com.aria.music.ui.components.AriaTopBarIconCapsule
import com.aria.music.ui.components.PlatformBadge
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.glassdesign.components.BadgeVariant
import com.glassdesign.components.ButtonVariant
import com.glassdesign.components.GlassBadge
import com.glassdesign.components.GlassButton
import com.glassdesign.components.GlassCard
import com.glassdesign.components.GlassDivider
import com.glassdesign.components.GlassField
import com.glassdesign.components.GlassIconButton
import com.glassdesign.components.GlassSettingsGroup
import com.glassdesign.components.GlassSwitch
import com.glassdesign.components.GlassTextArea
import com.glassdesign.components.IconButtonVariant
import com.glassdesign.glass.GlassWallpaperBackground
import com.glassdesign.glass.crystalBackdropSource
import com.glassdesign.glass.rememberCrystalLayerBackdrop
import com.glassdesign.theme.GlassTheme
import com.glassdesign.tokens.GlassGeneratedTokens

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SourcesScreen(state: AriaUiState, vm: AriaViewModel) {
    val context = LocalContext.current
    val colors = GlassTheme.colors
    val contentInsets = LocalLiquidContentPadding.current
    val startPad = contentInsets.calculateLeftPadding(LayoutDirection.Ltr)
    val bottomPad = contentInsets.calculateBottomPadding()
    val density = LocalDensity.current
    val statusBarTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val backdrop = rememberCrystalLayerBackdrop()

    var urlInput by remember { mutableStateOf("") }
    var textInput by remember { mutableStateOf("") }
    var topBarHeight by remember { mutableStateOf(statusBarTop + 60.dp) }
    val topClearance = topBarHeight

    val activeIds = state.settings?.activeLxSourceIds
        ?: state.settings?.activeLxSourceId?.let { listOf(it) }
        ?: emptyList()

    val filePicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) {
            val content = context.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }
            if (!content.isNullOrBlank()) {
                vm.importLxText(content, uri.lastPathSegment)
            }
        }
    }

    Box(modifier = Modifier.fillMaxSize()) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .crystalBackdropSource(backdrop),
        ) {
            GlassWallpaperBackground(
                colors = colors,
                showAmbientOrbs = true,
                modifier = Modifier.fillMaxSize(),
            )
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(
                    start = startPad + 16.dp,
                    end = 16.dp,
                    top = topClearance + 28.dp,
                    bottom = bottomPad + 16.dp,
                ),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (activeIds.isNotEmpty()) {
                    item(key = "active_sources_banner") {
                        GlassCard(contentPadding = PaddingValues(horizontal = 16.dp, vertical = 13.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(9.dp)
                                        .clip(CircleShape)
                                        .background(colors.accent),
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = if (activeIds.size == 1) "已启用 1 个主音源"
                                        else "已启用 ${activeIds.size} 个音源（按 #1 → #${activeIds.size} 优先级顺延）",
                                        color = colors.textPrimary,
                                        fontSize = GlassGeneratedTokens.Typography.fs13,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                    Text(
                                        text = "主音源 #1 优先，解析失败自动切换备用源与内置引擎",
                                        color = colors.textSecondary,
                                        fontSize = GlassGeneratedTokens.Typography.fs11,
                                    )
                                }
                                GlassButton(
                                    label = "全部停用",
                                    onClick = { vm.deactivateAllLxSources() },
                                )
                            }
                        }
                    }
                }

                item(key = "import_lx_source") {
                    GlassSettingsGroup(
                        title = "导入 .js 音源",
                        description = "支持远程 URL、本地脚本文件或直接粘贴源码",
                    ) {
                        GlassField(
                            value = urlInput,
                            onValueChange = { urlInput = it },
                            placeholder = "https://example.com/lx-source.js",
                            singleLine = true,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            GlassButton(
                                label = "URL 导入",
                                variant = if (urlInput.isNotBlank()) ButtonVariant.Primary else ButtonVariant.Default,
                                disabled = urlInput.isBlank(),
                                onClick = {
                                    vm.importLxUrl(urlInput.trim())
                                    urlInput = ""
                                },
                            )
                            GlassButton(
                                label = "本地 .js 文件",
                                onClick = { filePicker.launch(arrayOf("*/*")) },
                            )
                        }

                        GlassDivider(modifier = Modifier.padding(vertical = 2.dp))

                        GlassTextArea(
                            value = textInput,
                            onValueChange = { textInput = it },
                            placeholder = "粘贴 LX Music v2 脚本内容…",
                            minLines = 2,
                        )
                        GlassButton(
                            label = "从源码导入",
                            variant = if (textInput.isNotBlank()) ButtonVariant.Primary else ButtonVariant.Default,
                            disabled = textInput.isBlank(),
                            onClick = {
                                vm.importLxText(textInput)
                                textInput = ""
                            },
                        )
                    }
                }

                item(key = "sources_list_header") {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 4.dp, vertical = 2.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            text = "已导入音源 (${state.lxSources.size})",
                            color = colors.textPrimary,
                            fontSize = GlassGeneratedTokens.Typography.fs17,
                            fontWeight = FontWeight.Bold,
                        )
                        if (activeIds.isNotEmpty()) {
                            GlassBadge(
                                label = "${activeIds.size} 个激活",
                                variant = BadgeVariant.Accent,
                            )
                        }
                    }
                }

                if (state.lxSources.isEmpty()) {
                    item(key = "sources_empty") {
                        GlassCard(contentPadding = PaddingValues(horizontal = 16.dp, vertical = 14.dp)) {
                            Text(
                                text = "尚未导入自定义音源\n支持通过 URL、本地文件或源码导入",
                                color = colors.textSecondary,
                                fontSize = GlassGeneratedTokens.Typography.fs13,
                            )
                        }
                    }
                }

                itemsIndexed(state.lxSources, key = { _, s -> s.id }) { idx, src ->
                    val priorityIndex = activeIds.indexOf(src.id)
                    val isEnabled = priorityIndex >= 0
                    val isPrimary = priorityIndex == 0
                    val initRes = state.lxInitResults[src.id]
                    val testRes = state.lxTestResults[src.id]
                    val isTesting = state.testingLxSourceId == src.id
                    val canMoveUp = idx > 0
                    val canMoveDown = idx < state.lxSources.lastIndex

                    GlassCard {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Column(
                                modifier = Modifier.weight(1f),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Text(
                                        text = "${src.name} (v${src.version})",
                                        color = colors.textPrimary,
                                        fontSize = GlassGeneratedTokens.Typography.fs15,
                                        fontWeight = FontWeight.SemiBold,
                                        modifier = Modifier.weight(1f, fill = false),
                                    )
                                    if (isEnabled) {
                                        GlassBadge(
                                            label = if (isPrimary) "主音源 #1" else "备用 #${priorityIndex + 1}",
                                            variant = if (isPrimary) BadgeVariant.Accent else BadgeVariant.Default,
                                        )
                                    }
                                }
                                if (src.author.isNotBlank() || src.description.isNotBlank()) {
                                    Text(
                                        text = listOf(src.author, src.description).filter { it.isNotBlank() }.joinToString(" · "),
                                        color = colors.textSecondary,
                                        fontSize = GlassGeneratedTokens.Typography.fs12,
                                        maxLines = 2,
                                    )
                                }
                            }
                            GlassSwitch(
                                checked = isEnabled,
                                onCheckedChange = { vm.toggleLxSource(src.id) },
                            )
                        }

                        if (initRes != null) {
                            if (initRes.ok) {
                                FlowRow(
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    verticalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    initRes.platforms.forEach { p ->
                                        PlatformBadge(source = p, showLabel = true, branded = true)
                                    }
                                }
                            } else {
                                GlassBadge(
                                    label = initRes.error ?: "初始化失败",
                                    variant = BadgeVariant.Danger,
                                )
                            }
                        }

                        if (testRes != null) {
                            GlassBadge(
                                label = testRes.second,
                                variant = if (testRes.first) BadgeVariant.Accent else BadgeVariant.Danger,
                            )
                        }

                        GlassDivider()

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            if (!isPrimary) {
                                GlassButton(
                                    label = "设为主音源",
                                    icon = GlassGeneratedTokens.IconKey.STAR,
                                    onClick = { vm.setPrimaryLxSource(src.id) },
                                )
                            }

                            if (isTesting) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(18.dp),
                                    strokeWidth = 2.dp,
                                    color = colors.accent,
                                )
                            } else {
                                GlassButton(
                                    label = "探测",
                                    icon = GlassGeneratedTokens.IconKey.PLAY,
                                    disabled = !isEnabled,
                                    onClick = { vm.testLxSource(src.id) },
                                )
                            }

                            Spacer(Modifier.weight(1f))

                            GlassIconButton(
                                icon = GlassGeneratedTokens.IconKey.CHEVRON_UP,
                                label = "上移",
                                variant = IconButtonVariant.Plain,
                                disabled = !canMoveUp,
                                onClick = { vm.moveLxSource(src.id, -1) },
                            )
                            GlassIconButton(
                                icon = GlassGeneratedTokens.IconKey.CHEVRON_DOWN,
                                label = "下移",
                                variant = IconButtonVariant.Plain,
                                disabled = !canMoveDown,
                                onClick = { vm.moveLxSource(src.id, 1) },
                            )
                            GlassIconButton(
                                icon = GlassGeneratedTokens.IconKey.TRASH,
                                label = "删除",
                                variant = IconButtonVariant.Plain,
                                onClick = { vm.removeLxSource(src.id) },
                            )
                        }
                    }
                }
            }
        }

        AriaGlassTopBar(
            title = "音源管理",
            canGoBack = state.canGoBack,
            canGoForward = state.canGoForward,
            onBack = { vm.goBack() },
            onForward = { vm.goForward() },
            backdrop = backdrop,
            onBarHeightMeasured = { topBarHeight = it },
            modifier = Modifier.align(Alignment.TopCenter),
            trailing = {
                AriaTopBarIconCapsule(
                    iconKey = GlassGeneratedTokens.IconKey.PLUS,
                    contentDescription = "导入本地音源",
                    onClick = { filePicker.launch(arrayOf("*/*")) },
                )
            },
        )
    }
}
