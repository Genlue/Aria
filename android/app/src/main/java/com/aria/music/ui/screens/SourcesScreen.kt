package com.aria.music.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowDownward
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.aria.music.data.sourceLabel
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SourcesScreen(state: AriaUiState, vm: AriaViewModel) {
    val context = LocalContext.current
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

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        item {
            Spacer(Modifier.height(12.dp))
            Text("自定义音源 (LX v2)", style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold)
            Text(
                "支持多音源同时启用，优先使用「主音源 #1」，解析失败自动顺延备用音源与内置引擎",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }

        if (activeIds.isNotEmpty()) {
            item {
                Card(
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.45f)),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 14.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(
                            text = if (activeIds.size == 1) "已启用 1 个主音源"
                            else "已启用 ${activeIds.size} 个音源（按 #1 → #${activeIds.size} 优先级顺延）",
                            style = MaterialTheme.typography.bodySmall,
                            fontWeight = FontWeight.Medium,
                            modifier = Modifier.weight(1f)
                        )
                        TextButton(onClick = { vm.deactivateAllLxSources() }) {
                            Text("全部停用")
                        }
                    }
                }
            }
        }

        item {
            Card(modifier = Modifier.fillMaxWidth()) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("导入 .js 音源", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold)
                    OutlinedTextField(
                        value = urlInput,
                        onValueChange = { urlInput = it },
                        label = { Text("音源脚本 URL") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth()
                    )
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button(
                            onClick = {
                                vm.importLxUrl(urlInput.trim())
                                urlInput = ""
                            },
                            enabled = urlInput.isNotBlank()
                        ) { Text("URL 导入") }

                        OutlinedButton(onClick = { filePicker.launch(arrayOf("*/*")) }) {
                            Text("本地 .js 文件")
                        }
                    }

                    OutlinedTextField(
                        value = textInput,
                        onValueChange = { textInput = it },
                        label = { Text("或直接粘贴脚本源码") },
                        minLines = 3,
                        maxLines = 5,
                        modifier = Modifier.fillMaxWidth()
                    )
                    Button(
                        onClick = {
                            vm.importLxText(textInput)
                            textInput = ""
                        },
                        enabled = textInput.isNotBlank()
                    ) { Text("从源码导入") }
                }
            }
        }

        item {
            Text("已导入音源 (${state.lxSources.size})", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
        }

        itemsIndexed(state.lxSources, key = { _, s -> s.id }) { idx, src ->
            val priorityIndex = activeIds.indexOf(src.id)
            val isEnabled = priorityIndex >= 0
            val isPrimary = priorityIndex == 0
            val initRes = state.lxInitResults[src.id]
            val testRes = state.lxTestResults[src.id]
            val isTesting = state.testingLxSourceId == src.id

            Card(modifier = Modifier.fillMaxWidth()) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                Text(
                                    "${src.name} (v${src.version})",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold
                                )
                                if (isEnabled) {
                                    Surface(
                                        shape = RoundedCornerShape(6.dp),
                                        color = if (isPrimary) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.secondaryContainer
                                    ) {
                                        Text(
                                            text = if (isPrimary) "主音源 #1" else "备用 #${priorityIndex + 1}",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = if (isPrimary) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSecondaryContainer,
                                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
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
                        Switch(checked = isEnabled, onCheckedChange = { vm.toggleLxSource(src.id) })
                    }

                    if (initRes != null) {
                        if (initRes.ok) {
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalArrangement = Arrangement.spacedBy(4.dp)
                            ) {
                                initRes.platforms.forEach { p ->
                                    Surface(
                                        shape = RoundedCornerShape(4.dp),
                                        color = MaterialTheme.colorScheme.surfaceVariant
                                    ) {
                                        Text(
                                            text = "${sourceLabel(p)} ($p)",
                                            style = MaterialTheme.typography.labelSmall,
                                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp)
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

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        if (!isPrimary) {
                            OutlinedButton(
                                onClick = { vm.setPrimaryLxSource(src.id) },
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                            ) {
                                Icon(Icons.Rounded.Star, contentDescription = null, modifier = Modifier.size(16.dp))
                                Text(" 设为主音源", style = MaterialTheme.typography.labelMedium)
                            }
                        }
                        OutlinedButton(
                            onClick = { vm.testLxSource(src.id) },
                            enabled = !isTesting && isEnabled,
                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                        ) {
                            if (isTesting) {
                                CircularProgressIndicator(modifier = Modifier.size(14.dp), strokeWidth = 2.dp)
                            } else {
                                Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(16.dp))
                            }
                            Text(" 探测", style = MaterialTheme.typography.labelMedium)
                        }

                        Spacer(Modifier.weight(1f))

                        IconButton(
                            onClick = { vm.moveLxSource(src.id, -1) },
                            enabled = idx > 0
                        ) {
                            Icon(Icons.Rounded.ArrowUpward, contentDescription = "上移")
                        }
                        IconButton(
                            onClick = { vm.moveLxSource(src.id, 1) },
                            enabled = idx < state.lxSources.lastIndex
                        ) {
                            Icon(Icons.Rounded.ArrowDownward, contentDescription = "下移")
                        }
                        IconButton(onClick = { vm.removeLxSource(src.id) }) {
                            Icon(Icons.Rounded.Delete, contentDescription = "删除")
                        }
                    }
                }
            }
        }

        item { Spacer(Modifier.height(80.dp)) }
    }
}
