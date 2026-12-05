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
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.aria.music.data.sourceLabel
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassDivider
import com.aria.music.ui.liquidglass.LiquidGlassIconButton
import com.aria.music.ui.liquidglass.LiquidGlassSection
import com.aria.music.ui.liquidglass.LiquidGlassSwitch
import com.aria.music.ui.liquidglass.LiquidGlassTextField
import com.aria.music.ui.liquidglass.LiquidGlassTopHeader
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.liquidglass.liquidGlassSurface
import com.aria.music.ui.theme.LocalAriaDarkTheme

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SourcesScreen(state: AriaUiState, vm: AriaViewModel) {
    val context = LocalContext.current
    val isDark = LocalAriaDarkTheme.current
    val bottomPad = LocalLiquidContentPadding.current.calculateBottomPadding()
    var urlInput by remember { mutableStateOf("") }
    var textInput by remember { mutableStateOf("") }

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

    Column(modifier = Modifier.fillMaxSize()) {
        LiquidGlassTopHeader(
            title = "自定义音源 (LX v2)",
            subtitle = "多音源顺延调度 · 主音源 #1 优先，失败自动切换备用源"
        )

        LazyColumn(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = bottomPad + 16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            if (activeIds.isNotEmpty()) {
                item {
                    LiquidGlassSection(
                        cornerRadius = 20.dp,
                        contentPadding = PaddingValues(horizontal = 16.dp, vertical = 12.dp)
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
                                    text = "支持多音源同时启用，解析失败自动顺延备用音源与内置引擎",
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

            item {
                LiquidGlassSection(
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

            item {
                Text(
                    text = "已导入音源 (${state.lxSources.size})",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 4.dp, vertical = 2.dp)
                )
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

                LiquidGlassSection {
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
                                    fontWeight = FontWeight.SemiBold
                                )
                                if (isEnabled) {
                                    val badgeTint = if (isPrimary) {
                                        MaterialTheme.colorScheme.primary.copy(alpha = if (isDark) 0.30f else 0.18f)
                                    } else {
                                        if (isDark) Color.White.copy(alpha = 0.12f) else Color(0xFF0F172A).copy(alpha = 0.08f)
                                    }
                                    val badgeTextColor = if (isPrimary) {
                                        MaterialTheme.colorScheme.primary
                                    } else {
                                        MaterialTheme.colorScheme.onSurfaceVariant
                                    }
                                    Box(
                                        modifier = Modifier
                                            .clip(CircleShape)
                                            .liquidGlassSurface(shape = CircleShape, tint = badgeTint)
                                            .padding(horizontal = 8.dp, vertical = 3.dp)
                                    ) {
                                        Text(
                                            text = if (isPrimary) "主音源 #1" else "备用 #${priorityIndex + 1}",
                                            style = MaterialTheme.typography.labelSmall,
                                            fontWeight = FontWeight.SemiBold,
                                            color = badgeTextColor
                                        )
                                    }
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
                                    val chipTint = if (isDark) {
                                        Color.White.copy(alpha = 0.08f)
                                    } else {
                                        Color(0xFF0F172A).copy(alpha = 0.06f)
                                    }
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(8.dp))
                                            .liquidGlassSurface(shape = RoundedCornerShape(8.dp), tint = chipTint)
                                            .padding(horizontal = 8.dp, vertical = 3.dp)
                                    ) {
                                        Text(
                                            text = "${sourceLabel(p)} ($p)",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant
                                        )
                                    }
                                }
                            }
                        } else {
                            Text(
                                text = initRes.error ?: "初始化失败",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.error
                            )
                        }
                    }

                    if (testRes != null) {
                        Text(
                            text = testRes.second,
                            style = MaterialTheme.typography.bodySmall,
                            color = if (testRes.first) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error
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
                            tint = MaterialTheme.colorScheme.onSurface.copy(alpha = if (canMoveUp) 1f else 0.30f)
                        )
                        LiquidGlassIconButton(
                            onClick = { if (canMoveDown) vm.moveLxSource(src.id, 1) },
                            icon = Icons.Rounded.ArrowDownward,
                            contentDescription = "下移",
                            size = 34.dp,
                            iconSize = 18.dp,
                            tint = MaterialTheme.colorScheme.onSurface.copy(alpha = if (canMoveDown) 1f else 0.30f)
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
    }
}
