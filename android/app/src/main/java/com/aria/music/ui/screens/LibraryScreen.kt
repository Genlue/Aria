package com.aria.music.ui.screens

import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PrimaryTabRow
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.CoverArtwork
import com.aria.music.ui.components.TrackListItem
import uniffi.aria_uniffi.FfiUserPlaylist

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LibraryScreen(state: AriaUiState, vm: AriaViewModel) {
    var selectedSubTab by remember { mutableIntStateOf(0) }
    var openedPlaylist by remember { mutableStateOf<FfiUserPlaylist?>(null) }
    var showNewPlaylistDialog by remember { mutableStateOf(false) }
    var newPlaylistName by remember { mutableStateOf("") }

    // Keep opened playlist synced with latest state
    val currentOpened = openedPlaylist?.let { cur -> state.playlists.firstOrNull { it.id == cur.id } }

    if (currentOpened != null) {
        Column(modifier = Modifier.fillMaxSize()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                IconButton(onClick = { openedPlaylist = null }) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "返回")
                }
                Text(
                    currentOpened.name,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.weight(1f)
                )
                Button(
                    onClick = { vm.playTracks(currentOpened.tracks, 0) },
                    enabled = currentOpened.tracks.isNotEmpty(),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp)
                ) {
                    Icon(Icons.Rounded.PlayArrow, null)
                    Text("播放全部")
                }
            }
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                itemsIndexed(
                    items = currentOpened.tracks,
                    key = { idx, t -> "${t.trackKey()}_$idx" },
                    contentType = { _, _ -> "track" }
                ) { idx, track ->
                    TrackListItem(
                        track = track,
                        index = idx,
                        isCurrent = state.currentTrack?.trackKey() == track.trackKey(),
                        isFavorite = track.trackKey() in state.favoriteKeys,
                        onPlay = { vm.playTracks(currentOpened.tracks, idx) },
                        onToggleFavorite = { vm.toggleFavorite(track) },
                        onEnqueueNext = { vm.enqueueNext(track) },
                        onAddToPlaylist = { vm.openPlaylistPicker(track) },
                        onFindFallback = { vm.openFallbackPicker(track) },
                        onDownload = { vm.downloadTrack(track) },
                        onRemoveFromPlaylist = { vm.removeTrackFromPlaylist(track.trackKey(), currentOpened.id) }
                    )
                }
                item { Spacer(Modifier.height(80.dp)) }
            }
        }
        return
    }

    val tabs = listOf("我喜欢 (${state.favorites.size})", "歌单 (${state.playlists.size})", "统计/历史", "本地/下载")

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("音乐库", style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold)
            if (selectedSubTab == 1) {
                IconButton(onClick = { showNewPlaylistDialog = true }) {
                    Icon(Icons.Rounded.Add, contentDescription = "新建歌单")
                }
            } else if (selectedSubTab == 3) {
                IconButton(onClick = { vm.scanLocalAudio() }) {
                    Icon(Icons.Rounded.Refresh, contentDescription = "刷新本地音乐")
                }
            }
        }

        PrimaryTabRow(selectedTabIndex = selectedSubTab) {
            tabs.forEachIndexed { idx, title ->
                Tab(
                    selected = selectedSubTab == idx,
                    onClick = { selectedSubTab = idx },
                    text = { Text(title, maxLines = 1) }
                )
            }
        }

        when (selectedSubTab) {
            0 -> {
                if (state.favorites.isEmpty()) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text("暂无收藏曲目", color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                } else {
                    LazyColumn(modifier = Modifier.fillMaxSize()) {
                        item {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 8.dp),
                                horizontalArrangement = Arrangement.End
                            ) {
                                Button(onClick = { vm.playTracks(state.favorites, 0) }) {
                                    Icon(Icons.Rounded.PlayArrow, null)
                                    Spacer(Modifier.width(4.dp))
                                    Text("播放全部")
                                }
                            }
                        }
                        itemsIndexed(
                            items = state.favorites,
                            key = { idx, t -> "${t.trackKey()}_$idx" },
                            contentType = { _, _ -> "track" }
                        ) { idx, track ->
                            TrackListItem(
                                track = track,
                                index = idx,
                                isCurrent = state.currentTrack?.trackKey() == track.trackKey(),
                                isFavorite = true,
                                onPlay = { vm.playTracks(state.favorites, idx) },
                                onToggleFavorite = { vm.toggleFavorite(track) },
                                onEnqueueNext = { vm.enqueueNext(track) },
                                onAddToPlaylist = { vm.openPlaylistPicker(track) },
                                onFindFallback = { vm.openFallbackPicker(track) },
                                onDownload = { vm.downloadTrack(track) }
                            )
                        }
                        item { Spacer(Modifier.height(80.dp)) }
                    }
                }
            }

            1 -> {
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    items(state.playlists, key = { it.id }) { pl ->
                        ListItem(
                            headlineContent = { Text(pl.name, fontWeight = FontWeight.Medium) },
                            supportingContent = { Text("${pl.tracks.size} 首歌曲") },
                            leadingContent = {
                                CoverArtwork(
                                    url = pl.coverUrl ?: pl.tracks.firstOrNull { !it.coverUrl.isNullOrBlank() }?.coverUrl,
                                    size = 52.dp
                                )
                            },
                            trailingContent = {
                                IconButton(onClick = { vm.deletePlaylist(pl.id) }) {
                                    Icon(Icons.Rounded.Delete, contentDescription = "删除歌单")
                                }
                            },
                            modifier = Modifier.clickable { openedPlaylist = pl }
                        )
                    }
                    item { Spacer(Modifier.height(80.dp)) }
                }
            }

            2 -> {
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    if (state.playStats.isNotEmpty()) {
                        item {
                            Text(
                                "听歌排行 TOP",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)
                            )
                        }
                        itemsIndexed(
                            items = state.playStats.take(20),
                            key = { idx, s -> "stat_${s.track.trackKey()}_$idx" },
                            contentType = { _, _ -> "track" }
                        ) { idx, stat ->
                            TrackListItem(
                                track = stat.track,
                                index = idx,
                                isCurrent = state.currentTrack?.trackKey() == stat.track.trackKey(),
                                isFavorite = stat.track.trackKey() in state.favoriteKeys,
                                onPlay = { vm.playSingle(stat.track) },
                                onToggleFavorite = { vm.toggleFavorite(stat.track) },
                                onEnqueueNext = { vm.enqueueNext(stat.track) },
                                onAddToPlaylist = { vm.openPlaylistPicker(stat.track) },
                                onFindFallback = { vm.openFallbackPicker(stat.track) },
                                onDownload = { vm.downloadTrack(stat.track) }
                            )
                        }
                    }
                    item {
                        Text(
                            "最近播放 (${state.history.size})",
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)
                        )
                    }
                    itemsIndexed(
                        items = state.history,
                        key = { idx, t -> "hist_${t.trackKey()}_$idx" },
                        contentType = { _, _ -> "track" }
                    ) { idx, track ->
                        TrackListItem(
                            track = track,
                            index = idx,
                            isCurrent = state.currentTrack?.trackKey() == track.trackKey(),
                            isFavorite = track.trackKey() in state.favoriteKeys,
                            onPlay = { vm.playTracks(state.history, idx) },
                            onToggleFavorite = { vm.toggleFavorite(track) },
                            onEnqueueNext = { vm.enqueueNext(track) },
                            onAddToPlaylist = { vm.openPlaylistPicker(track) },
                            onFindFallback = { vm.openFallbackPicker(track) },
                            onDownload = { vm.downloadTrack(track) }
                        )
                    }
                    item { Spacer(Modifier.height(80.dp)) }
                }
            }

            3 -> {
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    if (state.downloads.isNotEmpty()) {
                        item {
                            Text(
                                "已下载歌曲 (${state.downloads.size})",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)
                            )
                        }
                        itemsIndexed(
                            items = state.downloads,
                            key = { idx, d -> "dl_${d.id}_$idx" },
                            contentType = { _, _ -> "track" }
                        ) { idx, rec ->
                            TrackListItem(
                                track = rec.track,
                                index = idx,
                                isCurrent = state.currentTrack?.trackKey() == rec.track.trackKey(),
                                isFavorite = rec.track.trackKey() in state.favoriteKeys,
                                onPlay = { vm.playSingle(rec.track) },
                                onToggleFavorite = { vm.toggleFavorite(rec.track) },
                                onEnqueueNext = { vm.enqueueNext(rec.track) },
                                onAddToPlaylist = { vm.openPlaylistPicker(rec.track) }
                            )
                        }
                    }
                    item {
                        Text(
                            "设备本地音乐 (${state.localTracks.size})",
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)
                        )
                    }
                    itemsIndexed(
                        items = state.localTracks,
                        key = { idx, t -> "loc_${t.id}_$idx" },
                        contentType = { _, _ -> "track" }
                    ) { idx, track ->
                        TrackListItem(
                            track = track,
                            index = idx,
                            isCurrent = state.currentTrack?.trackKey() == track.trackKey(),
                            isFavorite = track.trackKey() in state.favoriteKeys,
                            onPlay = { vm.playTracks(state.localTracks, idx) },
                            onToggleFavorite = { vm.toggleFavorite(track) },
                            onEnqueueNext = { vm.enqueueNext(track) },
                            onAddToPlaylist = { vm.openPlaylistPicker(track) }
                        )
                    }
                    item { Spacer(Modifier.height(80.dp)) }
                }
            }
        }
    }

    if (showNewPlaylistDialog) {
        AlertDialog(
            onDismissRequest = { showNewPlaylistDialog = false },
            title = { Text("新建歌单") },
            text = {
                OutlinedTextField(
                    value = newPlaylistName,
                    onValueChange = { newPlaylistName = it },
                    placeholder = { Text("输入歌单名称") },
                    singleLine = true
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    if (newPlaylistName.isNotBlank()) {
                        vm.createPlaylist(newPlaylistName.trim())
                        newPlaylistName = ""
                        showNewPlaylistDialog = false
                    }
                }) { Text("创建") }
            },
            dismissButton = {
                TextButton(onClick = { showNewPlaylistDialog = false }) { Text("取消") }
            }
        )
    }
}
