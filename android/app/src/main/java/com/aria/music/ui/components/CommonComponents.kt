package com.aria.music.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PlaylistAdd
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import coil.compose.AsyncImage
import coil.request.ImageRequest
import com.aria.music.data.formatDurationMs
import com.aria.music.data.sourceLabel
import com.aria.music.data.trackKey
import com.aria.music.ui.PlaybackProgress
import kotlinx.coroutines.flow.StateFlow
import uniffi.aria_uniffi.FfiTrack
import uniffi.aria_uniffi.FfiUserPlaylist

private fun optimizeThumbnailUrl(url: String, targetPx: Int): String {
    if (targetPx > 450 || !url.startsWith("http")) return url
    val bucket = if (targetPx <= 200) 180 else 320
    if (url.contains("music.126.net") && !url.contains("param=")) {
        val sep = if (url.contains('?')) '&' else '?'
        return "$url${sep}param=${bucket}y${bucket}"
    }
    if (url.contains("y.gtimg.cn/music/photo_new/T002R")) {
        val qqSize = if (targetPx <= 200) "150x150" else "300x300"
        return url.replace(Regex("T002R\\d+x\\d+M000"), "T002R${qqSize}M000")
    }
    return url
}

@Composable
fun CoverArtwork(
    url: String?,
    size: Dp,
    cornerRadius: Dp = 10.dp,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val sizePx = with(LocalDensity.current) { size.roundToPx().coerceAtLeast(48) }
    val shape = remember(cornerRadius) { RoundedCornerShape(cornerRadius) }
    if (url.isNullOrBlank()) {
        Box(
            modifier = modifier
                .size(size)
                .clip(shape)
                .background(MaterialTheme.colorScheme.surfaceVariant),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = Icons.Rounded.MusicNote,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.55f),
                modifier = Modifier.size(size * 0.42f)
            )
        }
    } else {
        val request = remember(url, sizePx) {
            val optimized = optimizeThumbnailUrl(url, sizePx)
            ImageRequest.Builder(context)
                .data(optimized)
                .size(sizePx)
                .allowRgb565(true)
                .crossfade(false)
                .build()
        }
        AsyncImage(
            model = request,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = modifier
                .size(size)
                .clip(shape)
                .background(MaterialTheme.colorScheme.surfaceVariant)
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TrackListItem(
    track: FfiTrack,
    index: Int? = null,
    isCurrent: Boolean = false,
    isFavorite: Boolean = false,
    onPlay: () -> Unit,
    onToggleFavorite: () -> Unit,
    onEnqueueNext: () -> Unit,
    onAddToPlaylist: () -> Unit,
    onFindFallback: (() -> Unit)? = null,
    onDownload: (() -> Unit)? = null,
    onRemoveFromPlaylist: (() -> Unit)? = null
) {
    var showActions by remember { mutableStateOf(false) }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onPlay)
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (index != null) {
            Text(
                text = "${index + 1}",
                style = MaterialTheme.typography.labelMedium,
                color = if (isCurrent) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.width(28.dp)
            )
        }
        CoverArtwork(url = track.coverUrl, size = 48.dp, cornerRadius = 8.dp)
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = track.name,
                    style = MaterialTheme.typography.bodyLarge.copy(
                        fontWeight = if (isCurrent) FontWeight.SemiBold else FontWeight.Medium
                    ),
                    color = if (isCurrent) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false)
                )
                Spacer(Modifier.width(6.dp))
                Text(
                    text = sourceLabel(track.source),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier
                        .background(
                            color = MaterialTheme.colorScheme.surfaceVariant,
                            shape = RoundedCornerShape(4.dp)
                        )
                        .padding(horizontal = 5.dp, vertical = 1.dp)
                )
            }
            Spacer(Modifier.height(2.dp))
            val subtitle = remember(track.artist, track.album, track.durationMs) {
                buildString {
                    append(track.artist)
                    if (track.album.isNotBlank()) append(" · ${track.album}")
                    if (track.durationMs > 0UL) append(" · ${formatDurationMs(track.durationMs.toLong())}")
                }
            }
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
        IconButton(onClick = onToggleFavorite) {
            Icon(
                imageVector = if (isFavorite) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                contentDescription = "收藏",
                tint = if (isFavorite) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
        IconButton(onClick = { showActions = true }) {
            Icon(
                imageVector = Icons.Rounded.MoreVert,
                contentDescription = "更多",
                tint = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }

    if (showActions) {
        ModalBottomSheet(onDismissRequest = { showActions = false }) {
            Column(modifier = Modifier.padding(bottom = 24.dp)) {
                ListItem(
                    headlineContent = { Text(track.name, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    supportingContent = { Text(track.artist, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    leadingContent = { CoverArtwork(url = track.coverUrl, size = 44.dp) }
                )
                HorizontalDivider()
                ListItem(
                    headlineContent = { Text("下一首播放") },
                    leadingContent = { Icon(Icons.AutoMirrored.Rounded.QueueMusic, null) },
                    modifier = Modifier.clickable { showActions = false; onEnqueueNext() }
                )
                ListItem(
                    headlineContent = { Text("添加到歌单") },
                    leadingContent = { Icon(Icons.Rounded.PlaylistAdd, null) },
                    modifier = Modifier.clickable { showActions = false; onAddToPlaylist() }
                )
                if (onFindFallback != null && track.source != "local") {
                    ListItem(
                        headlineContent = { Text("跨源换源匹配") },
                        leadingContent = { Icon(Icons.Rounded.SwapHoriz, null) },
                        modifier = Modifier.clickable { showActions = false; onFindFallback() }
                    )
                }
                if (onDownload != null && track.source != "local") {
                    ListItem(
                        headlineContent = { Text("下载到本地") },
                        leadingContent = { Icon(Icons.Rounded.Download, null) },
                        modifier = Modifier.clickable { showActions = false; onDownload() }
                    )
                }
                if (onRemoveFromPlaylist != null) {
                    ListItem(
                        headlineContent = { Text("从当前歌单移除", color = MaterialTheme.colorScheme.error) },
                        modifier = Modifier.clickable { showActions = false; onRemoveFromPlaylist() }
                    )
                }
            }
        }
    }
}

@Composable
fun MiniPlayerBar(
    track: FfiTrack,
    isPlaying: Boolean,
    isLoading: Boolean,
    progressFlow: StateFlow<PlaybackProgress>,
    onClick: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    onOpenQueue: () -> Unit
) {
    Surface(
        tonalElevation = 6.dp,
        shadowElevation = 8.dp,
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surfaceVariant,
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 6.dp)
            .clickable(onClick = onClick)
    ) {
        Column {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                CoverArtwork(url = track.coverUrl, size = 44.dp, cornerRadius = 8.dp)
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = track.name,
                        style = MaterialTheme.typography.titleSmall,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        text = track.artist,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                IconButton(onClick = onTogglePlay) {
                    if (isLoading) {
                        CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.dp)
                    } else {
                        Icon(
                            imageVector = if (isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                            contentDescription = "播放/暂停"
                        )
                    }
                }
                IconButton(onClick = onNext) {
                    Icon(Icons.Rounded.SkipNext, contentDescription = "下一首")
                }
                IconButton(onClick = onOpenQueue) {
                    Icon(Icons.AutoMirrored.Rounded.QueueMusic, contentDescription = "播放队列")
                }
            }
            MiniPlaybackProgressBar(progressFlow = progressFlow)
        }
    }
}

@Composable
private fun MiniPlaybackProgressBar(progressFlow: StateFlow<PlaybackProgress>) {
    val prog by progressFlow.collectAsState()
    val fraction = if (prog.durationMs > 0L) {
        (prog.currentMs.toFloat() / prog.durationMs.toFloat()).coerceIn(0f, 1f)
    } else 0f
    LinearProgressIndicator(
        progress = { fraction },
        modifier = Modifier
            .fillMaxWidth()
            .height(2.dp)
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PlaylistPickerSheet(
    track: FfiTrack,
    playlists: List<FfiUserPlaylist>,
    onDismiss: () -> Unit,
    onCreateAndAdd: (String) -> Unit,
    onSelectPlaylist: (String) -> Unit
) {
    var newName by remember { mutableStateOf("") }
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
            Text("添加到歌单", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(
                    value = newName,
                    onValueChange = { newName = it },
                    placeholder = { Text("新建歌单名称…") },
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
                Spacer(Modifier.width(8.dp))
                OutlinedButton(
                    onClick = {
                        if (newName.isNotBlank()) {
                            onCreateAndAdd(newName.trim())
                            onDismiss()
                        }
                    },
                    enabled = newName.isNotBlank()
                ) {
                    Icon(Icons.Rounded.Add, null)
                }
            }
            Spacer(Modifier.height(12.dp))
            LazyColumn(modifier = Modifier.height(260.dp)) {
                itemsIndexed(playlists) { _, pl ->
                    ListItem(
                        headlineContent = { Text(pl.name) },
                        supportingContent = { Text("${pl.tracks.size} 首歌曲") },
                        modifier = Modifier.clickable { onSelectPlaylist(pl.id) }
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FallbackPickerSheet(
    track: FfiTrack,
    candidates: List<FfiTrack>,
    isLoading: Boolean,
    onDismiss: () -> Unit,
    onPick: (FfiTrack) -> Unit
) {
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(modifier = Modifier.padding(16.dp)) {
            Text("跨源换源匹配", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            Text(
                text = "原曲：${track.name} - ${track.artist} [${sourceLabel(track.source)}]",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Spacer(Modifier.height(12.dp))
            when {
                isLoading -> Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(180.dp),
                    contentAlignment = Alignment.Center
                ) { CircularProgressIndicator() }

                candidates.isEmpty() -> Text(
                    "未找到高匹配度的替代音源",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(vertical = 24.dp)
                )

                else -> LazyColumn(modifier = Modifier.height(280.dp)) {
                    itemsIndexed(candidates) { _, cand ->
                        ListItem(
                            headlineContent = { Text(cand.name) },
                            supportingContent = { Text("${cand.artist} · ${sourceLabel(cand.source)}") },
                            trailingContent = {
                                TextButton(onClick = { onPick(cand) }) { Text("替换播放") }
                            }
                        )
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun QueueSheet(
    queue: List<FfiTrack>,
    currentIndex: Int?,
    onDismiss: () -> Unit,
    onSelectIndex: (Int) -> Unit
) {
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
            Text("播放队列 (${queue.size})", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            Spacer(Modifier.height(8.dp))
            LazyColumn(modifier = Modifier.height(360.dp)) {
                itemsIndexed(queue, key = { idx, t -> "${t.trackKey()}_$idx" }) { idx, track ->
                    val active = idx == currentIndex
                    ListItem(
                        headlineContent = {
                            Text(
                                track.name,
                                color = if (active) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Normal,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        },
                        supportingContent = { Text(track.artist, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                        trailingContent = {
                            Text(sourceLabel(track.source), style = MaterialTheme.typography.labelSmall)
                        },
                        modifier = Modifier.clickable {
                            onSelectIndex(idx)
                            onDismiss()
                        }
                    )
                }
            }
        }
    }
}

private val EQ_FREQS = listOf("32", "64", "125", "250", "500", "1K", "2K", "4K", "8K", "16K")
private val EQ_PRESETS = listOf(
    "flat" to listOf(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    "pop" to listOf(-1.0, 2.0, 4.0, 4.0, 2.0, 0.0, -1.0, -1.0, 1.0, 2.0),
    "rock" to listOf(4.0, 3.0, 2.0, 0.0, -1.0, -1.0, 1.0, 3.0, 4.0, 4.0),
    "bass" to listOf(6.0, 5.0, 4.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    "vocal" to listOf(-2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 3.0, 1.0, 0.0, -1.0)
)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun EqualizerSheet(
    currentPreset: String,
    currentBands: List<Double>,
    onDismiss: () -> Unit,
    onPreview: (List<Double>) -> Unit,
    onApply: (String, List<Double>) -> Unit
) {
    var bands by remember(currentBands) {
        mutableStateOf(if (currentBands.size == 10) currentBands else List(10) { 0.0 })
    }
    var preset by remember(currentPreset) { mutableStateOf(currentPreset) }

    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(modifier = Modifier.padding(16.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("10 段均衡器", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                TextButton(onClick = {
                    val flat = List(10) { 0.0 }
                    preset = "flat"
                    bands = flat
                    onApply("flat", flat)
                }) {
                    Text("重置")
                }
            }
            Spacer(Modifier.height(8.dp))
            androidx.compose.foundation.lazy.LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                items(EQ_PRESETS.size) { idx ->
                    val (name, values) = EQ_PRESETS[idx]
                    androidx.compose.material3.FilterChip(
                        selected = preset == name,
                        onClick = {
                            preset = name
                            bands = values
                            onApply(name, values)
                        },
                        label = { Text(name.uppercase()) }
                    )
                }
            }
            Spacer(Modifier.height(12.dp))
            LazyColumn(modifier = Modifier.height(300.dp)) {
                itemsIndexed(EQ_FREQS) { idx, freq ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(freq, modifier = Modifier.width(42.dp), style = MaterialTheme.typography.labelMedium)
                        Slider(
                            value = bands[idx].toFloat(),
                            onValueChange = { v ->
                                val next = bands.toMutableList()
                                next[idx] = v.toDouble()
                                bands = next
                                preset = "custom"
                                onPreview(next)
                            },
                            onValueChangeFinished = {
                                onApply(preset, bands)
                            },
                            valueRange = -12f..12f,
                            modifier = Modifier.weight(1f)
                        )
                        Text(
                            "%+.1f".format(bands[idx]),
                            modifier = Modifier.width(44.dp),
                            style = MaterialTheme.typography.labelSmall
                        )
                    }
                }
            }
        }
    }
}
