package com.aria.music.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.aria.music.data.sourceLabel
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.liquidglass.BottomBarSquircleShape
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassDivider
import com.aria.music.ui.liquidglass.LiquidGlassFloatingTopBar
import com.aria.music.ui.liquidglass.LiquidGlassIconButton
import com.aria.music.ui.liquidglass.LiquidGlassSwitch
import com.aria.music.ui.liquidglass.LiquidGlassTextField
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.liquidglass.layerBackdropSource
import com.aria.music.ui.liquidglass.liquidGlassSurface
import com.aria.music.ui.liquidglass.rememberLayerBackdrop
import com.aria.music.ui.theme.LocalAriaDarkTheme

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SourcesScreen(state: AriaUiState, vm: AriaViewModel) {
    val context = LocalContext.current
    val isDark = LocalAriaDarkTheme.current
    val bottomPad = LocalLiquidContentPadding.current.calculateBottomPadding()
    val density = LocalDensity.current
    val statusBarTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val backdrop = rememberLayerBackdrop()

    var urlInput by remember { mutableStateOf("") }
    var textInput by remember { mutableStateOf("") }
    var topBarHeightPx by remember { mutableIntStateOf(0) }
    val topClearance = if (topBarHeightPx > 0) {
        with(density) { topBarHeightPx.toDp() }
    } else {
        statusBarTop + 84.dp
    }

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
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .layerBackdropSource(backdrop),
            contentPadding = PaddingValues(
                start = 16.dp,
                end = 16.dp,
                top = topClearance + 4.dp,
                bottom = bottomPad + 16.dp
            ),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            if (activeIds.isNotEmpty()) {
                item(key = "active_sources_banner") {
                    SquircleGlassSection(
                        isDark = isDark,
                        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 13.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(9.dp)
                                    .clip(CircleShape)
                                    .background(MaterialTheme.colorScheme.primary)
                            )
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = if (activeIds.size == 1) "已启用 1 个主音源"
                                    else "已启用 ${activeIds.size} 个音源（按 #1 → #${activeIds.size} 优先级顺延）",
                                    style = MaterialTheme.typography.bodySmall,
                                    fontWeight = FontWeight.SemiBold
                                )
                                Text(
                                    text = "主音源 #1 优先，解析失败自动切换备用源与内置引擎",
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                            LiquidGlassButton(
                                onClick = { vm.deactivateAllLxSources() },
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                            ) {
                                Text("全部停用", style = MaterialTheme.typography.labelMedium)
                            }
                        }
                    }
                }
            }

            item(key = "import_lx_source") {
                SquircleGlassSection(
                    isDark = isDark,
                    title = "导入 .js 音源",
                    subtitle = "支持远程 URL、本地脚本文件或直接粘贴源码"
                ) {
                    LiquidGlassTextField(
                        value = urlInput,
                        onValueChange = { urlInput = it },
                        label = "音源脚本 URL",
                        placeholder = "https://example.com/lx-source.js",
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        LiquidGlassButton(
                            onClick = {
                                vm.importLxUrl(urlInput.trim())
                                urlInput = ""
                            },
                            enabled = urlInput.isNotBlank(),
                            accent = true
                        ) {
                            Text("URL 导入")
                        }

                        LiquidGlassButton(
                            onClick = { filePicker.launch(arrayOf("*/*")) }
                        ) {
                            Text("本地 .js 文件")
                        }
                    }

                    LiquidGlassDivider(modifier = Modifier.padding(vertical = 2.dp))

                    LiquidGlassTextField(
                        value = textInput,
                        onValueChange = { textInput = it },
                        label = "或直接粘贴脚本源码",
                        placeholder = "粘贴 LX Music v2 脚本内容...",
                        singleLine = false,
                        modifier = Modifier.fillMaxWidth()
                    )
                    LiquidGlassButton(
                        onClick = {
                            vm.importLxText(textInput)
                            textInput = ""
                        },
                        enabled = textInput.isNotBlank(),
                        accent = true
                    ) {
                        Text("从源码导入")
                    }
                }
            }

            item(key = "sources_list_header") {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 4.dp, vertical = 2.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(
                        text = "已导入音源 (${state.lxSources.size})",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold
                    )
                    if (activeIds.isNotEmpty()) {
                        GlassStatusPill(
                            text = "${activeIds.size} 个激活",
                            accentColor = MaterialTheme.colorScheme.primary,
                            isDark = isDark,
                            highlighted = true
                        )
                    }
                }
            }

            if (state.lxSources.isEmpty()) {
                item(key = "sources_empty") {
                    SquircleGlassSection(
                        isDark = isDark,
                        contentPadding = PaddingValues(horizontal = 18.dp, vertical = 18.dp)
                    ) {
                        Text(
                            text = "尚未导入任何自定义音源，可在上方通过 URL、本地 .js 文件或源码导入。",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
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

                SquircleGlassSection(isDark = isDark) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                Text(
                                    text = "${src.name} (v${src.version})",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier.weight(1f, fill = false)
                                )
                                if (isEnabled) {
                                    GlassStatusPill(
                                        text = if (isPrimary) "主音源 #1" else "备用 #${priorityIndex + 1}",
                                        accentColor = MaterialTheme.colorScheme.primary,
                                        isDark = isDark,
                                        highlighted = isPrimary
                                    )
                                }
                            }
                            if (src.author.isNotBlank() || src.description.isNotBlank()) {
                                Text(
                                    text = listOf(src.author, src.description).filter { it.isNotBlank() }.joinToString(" · "),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 2
                                )
                            }
                        }
                        LiquidGlassSwitch(
                            checked = isEnabled,
                            onCheckedChange = { vm.toggleLxSource(src.id) }
                        )
                    }

                    if (initRes != null) {
                        if (initRes.ok) {
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                initRes.platforms.forEach { p ->
                                    PlatformCapabilityPill(
                                        text = "${sourceLabel(p)} ($p)",
                                        isDark = isDark
                                    )
                                }
                            }
                        } else {
                            GlassStatusPill(
                                text = initRes.error ?: "初始化失败",
                                accentColor = MaterialTheme.colorScheme.error,
                                isDark = isDark,
                                highlighted = true
                            )
                        }
                    }

                    if (testRes != null) {
                        GlassStatusPill(
                            text = testRes.second,
                            accentColor = if (testRes.first) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error,
                            isDark = isDark,
                            highlighted = true
                        )
                    }

                    LiquidGlassDivider()

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        if (!isPrimary) {
                            LiquidGlassButton(
                                onClick = { vm.setPrimaryLxSource(src.id) },
                                contentPadding = PaddingValues(horizontal = 11.dp, vertical = 6.dp)
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.Star,
                                    contentDescription = null,
                                    modifier = Modifier.size(15.dp)
                                )
                                Spacer(Modifier.width(4.dp))
                                Text("设为主音源", style = MaterialTheme.typography.labelMedium)
                            }
                        }

                        LiquidGlassButton(
                            onClick = { vm.testLxSource(src.id) },
                            enabled = !isTesting && isEnabled,
                            contentPadding = PaddingValues(horizontal = 11.dp, vertical = 6.dp)
                        ) {
                            if (isTesting) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(14.dp),
                                    strokeWidth = 2.dp
                                )
                            } else {
                                Icon(
                                    imageVector = Icons.Rounded.PlayArrow,
                                    contentDescription = null,
                                    modifier = Modifier.size(15.dp)
                                )
                            }
                            Spacer(Modifier.width(4.dp))
                            Text("探测", style = MaterialTheme.typography.labelMedium)
                        }

                        Spacer(Modifier.weight(1f))

                        LiquidGlassIconButton(
                            onClick = { if (canMoveUp) vm.moveLxSource(src.id, -1) },
                            icon = Icons.Rounded.ArrowUpward,
                            contentDescription = "上移",
                            size = 34.dp,
                            iconSize = 18.dp,
                            tint = MaterialTheme.colorScheme.onSurface.copy(alpha = if (canMoveUp) 1f else 0.30f),
                            modifier = Modifier.graphicsLayer { alpha = if (canMoveUp) 1f else 0.6f }
                        )
                        LiquidGlassIconButton(
                            onClick = { if (canMoveDown) vm.moveLxSource(src.id, 1) },
                            icon = Icons.Rounded.ArrowDownward,
                            contentDescription = "下移",
                            size = 34.dp,
                            iconSize = 18.dp,
                            tint = MaterialTheme.colorScheme.onSurface.copy(alpha = if (canMoveDown) 1f else 0.30f),
                            modifier = Modifier.graphicsLayer { alpha = if (canMoveDown) 1f else 0.6f }
                        )
                        LiquidGlassIconButton(
                            onClick = { vm.removeLxSource(src.id) },
                            icon = Icons.Rounded.Delete,
                            contentDescription = "删除",
                            size = 34.dp,
                            iconSize = 18.dp,
                            tint = MaterialTheme.colorScheme.error.copy(alpha = 0.88f)
                        )
                    }
                }
            }
        }

        LiquidGlassFloatingTopBar(
            title = "自定义音源",
            subtitle = "LX v2 多音源顺延调度",
            backdrop = backdrop,
            modifier = Modifier
                .align(Alignment.TopCenter)
                .onGloballyPositioned { topBarHeightPx = it.size.height }
        )
    }
}

@Composable
private fun SquircleGlassSection(
    isDark: Boolean,
    modifier: Modifier = Modifier,
    title: String? = null,
    subtitle: String? = null,
    cornerRadius: Dp = 22.dp,
    contentPadding: PaddingValues = PaddingValues(16.dp),
    content: @Composable ColumnScope.() -> Unit
) {
    val shape = remember(cornerRadius) { BottomBarSquircleShape(CornerSize(cornerRadius), smoothing = 0.6f) }
    Column(
        modifier = modifier
            .fillMaxWidth()
            .shadow(
                elevation = 8.dp,
                shape = shape,
                clip = false,
                ambientColor = Color.Black.copy(alpha = if (isDark) 0.22f else 0.08f),
                spotColor = Color.Black.copy(alpha = if (isDark) 0.28f else 0.12f)
            )
            .clip(shape)
            .liquidGlassSurface(shape = shape)
            .padding(contentPadding),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        if (!title.isNullOrBlank()) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.onSurface
                )
                if (!subtitle.isNullOrBlank()) {
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        }
        content()
    }
}

@Composable
private fun GlassStatusPill(
    text: String,
    accentColor: Color,
    isDark: Boolean,
    highlighted: Boolean
) {
    val badgeTint = if (highlighted) {
        accentColor.copy(alpha = if (isDark) 0.26f else 0.14f)
    } else {
        if (isDark) Color.White.copy(alpha = 0.10f) else Color(0xFF0F172A).copy(alpha = 0.07f)
    }
    val textColor = if (highlighted) accentColor else MaterialTheme.colorScheme.onSurfaceVariant

    Row(
        modifier = Modifier
            .clip(CircleShape)
            .liquidGlassSurface(
                shape = CircleShape,
                tint = badgeTint,
                highlightAlpha = if (highlighted) 1.15f else 0.85f
            )
            .padding(horizontal = 9.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp)
    ) {
        if (highlighted) {
            Box(
                modifier = Modifier
                    .size(5.dp)
                    .clip(CircleShape)
                    .background(accentColor)
            )
        }
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.SemiBold,
            color = textColor
        )
    }
}

@Composable
private fun PlatformCapabilityPill(
    text: String,
    isDark: Boolean
) {
    val chipShape = remember { BottomBarSquircleShape(CornerSize(9.dp), smoothing = 0.6f) }
    val chipTint = if (isDark) {
        Color.White.copy(alpha = 0.08f)
    } else {
        Color(0xFF0F172A).copy(alpha = 0.06f)
    }
    Box(
        modifier = Modifier
            .clip(chipShape)
            .liquidGlassSurface(shape = chipShape, tint = chipTint, highlightAlpha = 0.85f)
            .padding(horizontal = 8.dp, vertical = 3.dp)
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )
    }
}
