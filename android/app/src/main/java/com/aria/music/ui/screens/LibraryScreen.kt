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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Clear
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.ListItem
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import com.aria.music.data.formatBytes
import com.aria.music.data.sourceLabel
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.CoverArtwork
import com.aria.music.ui.components.TrackListItem
import uniffi.aria_uniffi.FfiTrack
import uniffi.aria_uniffi.FfiUserPlaylist

private fun trackMatchesLibraryQuery(track: FfiTrack, queryLower: String): Boolean {
    if (queryLower.isEmpty()) return true
    return track.name.lowercase().contains(queryLower) ||
        track.artist.lowercase().contains(queryLower) ||
        track.album.lowercase().contains(queryLower) ||
        sourceLabel(track.source).lowercase().contains(queryLower)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LibraryScreen(state: AriaUiState, vm: AriaViewModel) {
    var selectedSubTab by remember { mutableIntStateOf(0) }
    var libraryQuery by remember { mutableStateOf("") }
    var playlistQuery by remember { mutableStateOf("") }
    var openedPlaylist by remember { mutableStateOf<FfiUserPlaylist?>(null) }
    var showNewPlaylistDialog by remember { mutableStateOf(false) }
    var newPlaylistName by remember { mutableStateOf("") }

    // Keep opened playlist synced with latest state
    val currentOpened = openedPlaylist?.let { cur -> state.playlists.firstOrNull { it.id == cur.id } }

    if (currentOpened != null) {
        val plQueryLower = playlistQuery.trim().lowercase()
        val filteredPlaylistTracks = remember(currentOpened.tracks, plQueryLower) {
            if (plQueryLower.isEmpty()) currentOpened.tracks
            else currentOpened.tracks.filter { trackMatchesLibraryQuery(it, plQueryLower) }
        }
        Column(modifier = Modifier.fillMaxSize()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                IconButton(onClick = {
                    openedPlaylist = null
                    playlistQuery = ""
                }) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "返回")
                }
                Text(
                    currentOpened.name,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.weight(1f)
                )
                Button(
                    onClick = { vm.playTracks(filteredPlaylistTracks, 0) },
                    enabled = filteredPlaylistTracks.isNotEmpty(),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp)
                ) {
                    Icon(Icons.Rounded.PlayArrow, null)
                    Text("播放全部")
                }
            }
            OutlinedTextField(
                value = playlistQuery,
                onValueChange = { playlistQuery = it },
                placeholder = { Text("搜索歌单内歌曲、歌手或专辑") },
                leadingIcon = { Icon(Icons.Rounded.Search, null) },
                trailingIcon = {
                    if (playlistQuery.isNotEmpty()) {
                        IconButton(onClick = { playlistQuery = "" }) {
                            Icon(Icons.Rounded.Clear, contentDescription = "清空")
                        }
                    }
                },
                singleLine = true,
                shape = RoundedCornerShape(14.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 4.dp)
            )
            if (filteredPlaylistTracks.isEmpty()) {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text(
                        if (plQueryLower.isEmpty()) "歌单内暂无歌曲" else "未找到匹配的歌曲",
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            } else {
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    itemsIndexed(
                        items = filteredPlaylistTracks,
                        key = { idx, t -> "${t.trackKey()}_$idx" },
                        contentType = { _, _ -> "track" }
                    ) { idx, track ->
                        TrackListItem(
                            track = track,
                            index = idx,
                            isCurrent = state.currentTrack?.trackKey() == track.trackKey(),
                            isFavorite = track.trackKey() in state.favoriteKeys,
                            isCached = track.trackKey() in state.favoriteCache.cachedKeys,
                            isUnrecognized = track.trackKey() in state.favoriteCache.unrecognizedKeys,
                            onPlay = { vm.playTracks(filteredPlaylistTracks, idx) },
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
        }
        return
    }

    val queryLower = libraryQuery.trim().lowercase()
    val filteredFavorites = remember(state.favorites, queryLower) {
        if (queryLower.isEmpty()) state.favorites
        else state.favorites.filter { trackMatchesLibraryQuery(it, queryLower) }
    }
    val filteredPlaylists = remember(state.playlists, queryLower) {
        if (queryLower.isEmpty()) state.playlists
        else state.playlists.filter { pl ->
            pl.name.lowercase().contains(queryLower) ||
                pl.description.lowercase().contains(queryLower) ||
                pl.tracks.any { trackMatchesLibraryQuery(it, queryLower) }
        }
    }
    val filteredPlayStats = remember(state.playStats, queryLower) {
        if (queryLower.isEmpty()) state.playStats
        else state.playStats.filter { trackMatchesLibraryQuery(it.track, queryLower) }
    }
    val filteredHistory = remember(state.history, queryLower) {
        if (queryLower.isEmpty()) state.history
        else state.history.filter { trackMatchesLibraryQuery(it, queryLower) }
    }
    val filteredDownloads = remember(state.downloads, queryLower) {
        if (queryLower.isEmpty()) state.downloads
        else state.downloads.filter { trackMatchesLibraryQuery(it.track, queryLower) }
    }
    val filteredLocalTracks = remember(state.localTracks, queryLower) {
        if (queryLower.isEmpty()) state.localTracks
        else state.localTracks.filter { trackMatchesLibraryQuery(it, queryLower) }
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

        OutlinedTextField(
            value = libraryQuery,
            onValueChange = { libraryQuery = it },
            placeholder = { Text("在音乐库中搜索歌名、歌手、专辑或歌单") },
            leadingIcon = { Icon(Icons.Rounded.Search, null) },
            trailingIcon = {
                if (libraryQuery.isNotEmpty()) {
                    IconButton(onClick = { libraryQuery = "" }) {
                        Icon(Icons.Rounded.Clear, contentDescription = "清空")
                    }
                }
            },
            singleLine = true,
            shape = RoundedCornerShape(14.dp),
            modifier = Modifier
                .fillMaxWidth()
                .padding(start = 16.dp, end = 16.dp, bottom = 8.dp)
        )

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
                if (filteredFavorites.isEmpty()) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text(
                            if (queryLower.isEmpty()) "暂无收藏曲目" else "未找到匹配的收藏曲目",
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                } else {
                    LazyColumn(modifier = Modifier.fillMaxSize()) {
                        item {
                            val fc = state.favoriteCache
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 8.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp)
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = "已缓存 ${fc.cachedCount}/${state.favorites.count { it.source != "local" }} 首 (${formatBytes(fc.totalBytes)})",
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant
                                        )
                                        if (fc.isSyncing && fc.syncingTotal > 0) {
                                            Text(
                                                text = "正在缓存 (${fc.syncingDone}/${fc.syncingTotal})：${fc.syncingTrackName.orEmpty()}",
                                                style = MaterialTheme.typography.labelSmall,
                                                color = MaterialTheme.colorScheme.primary
                                            )
                                        }
                                    }
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        OutlinedButton(
                                            onClick = { vm.syncFavoritesCacheNow() },
                                            enabled = !fc.isSyncing,
                                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
                                        ) {
                                            Text(if (fc.isSyncing) "缓存中" else "同步缓存")
                                        }
                                        Button(onClick = { vm.playTracks(filteredFavorites, 0) }) {
                                            Icon(Icons.Rounded.PlayArrow, null)
                                            Spacer(Modifier.width(4.dp))
                                            Text("播放全部")
                                        }
                                    }
                                }
                                if (fc.isSyncing && fc.syncingTotal > 0) {
                                    val frac = (fc.syncingDone.toFloat() / fc.syncingTotal.toFloat()).coerceIn(0f, 1f)
                                    LinearProgressIndicator(progress = { frac }, modifier = Modifier.fillMaxWidth())
                                }
                            }
                        }
                        itemsIndexed(
                            items = filteredFavorites,
                            key = { idx, t -> "${t.trackKey()}_$idx" },
                            contentType = { _, _ -> "track" }
                        ) { idx, track ->
                            val k = track.trackKey()
                            TrackListItem(
                                track = track,
                                index = idx,
                                isCurrent = state.currentTrack?.trackKey() == k,
                                isFavorite = true,
                                isCached = k in state.favoriteCache.cachedKeys,
                                isUnrecognized = k in state.favoriteCache.unrecognizedKeys,
                                onPlay = { vm.playTracks(filteredFavorites, idx) },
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
                if (filteredPlaylists.isEmpty()) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text(
                            if (queryLower.isEmpty()) "暂无自建歌单" else "未找到匹配的歌单",
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                } else {
                    LazyColumn(modifier = Modifier.fillMaxSize()) {
                        items(filteredPlaylists, key = { it.id }) { pl ->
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
                                modifier = Modifier.clickable {
                                    playlistQuery = libraryQuery
                                    openedPlaylist = pl
                                }
                            )
                        }
                        item { Spacer(Modifier.height(80.dp)) }
                    }
                }
            }

            2 -> {
                if (filteredPlayStats.isEmpty() && filteredHistory.isEmpty()) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text(
                            if (queryLower.isEmpty()) "暂无播放历史" else "未找到匹配的统计或历史记录",
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                } else {
                    LazyColumn(modifier = Modifier.fillMaxSize()) {
                        if (filteredPlayStats.isNotEmpty()) {
                            item {
                                Text(
                                    "听歌排行 TOP",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)
                                )
                            }
                            itemsIndexed(
                                items = filteredPlayStats.take(20),
                                key = { idx, s -> "stat_${s.track.trackKey()}_$idx" },
                                contentType = { _, _ -> "track" }
                            ) { idx, stat ->
                                TrackListItem(
                                    track = stat.track,
                                    index = idx,
                                    isCurrent = state.currentTrack?.trackKey() == stat.track.trackKey(),
                                    isFavorite = stat.track.trackKey() in state.favoriteKeys,
                                    isCached = stat.track.trackKey() in state.favoriteCache.cachedKeys,
                                    isUnrecognized = stat.track.trackKey() in state.favoriteCache.unrecognizedKeys,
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
                                "最近播放 (${filteredHistory.size})",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)
                            )
                        }
                        itemsIndexed(
                            items = filteredHistory,
                            key = { idx, t -> "hist_${t.trackKey()}_$idx" },
                            contentType = { _, _ -> "track" }
                        ) { idx, track ->
                            TrackListItem(
                                track = track,
                                index = idx,
                                isCurrent = state.currentTrack?.trackKey() == track.trackKey(),
                                isFavorite = track.trackKey() in state.favoriteKeys,
                                isCached = track.trackKey() in state.favoriteCache.cachedKeys,
                                isUnrecognized = track.trackKey() in state.favoriteCache.unrecognizedKeys,
                                onPlay = { vm.playTracks(filteredHistory, idx) },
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

            3 -> {
                if (filteredDownloads.isEmpty() && filteredLocalTracks.isEmpty()) {
                    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                        Text(
                            if (queryLower.isEmpty()) "暂无下载或本地音乐" else "未找到匹配的本地或下载曲目",
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                } else {
                    LazyColumn(modifier = Modifier.fillMaxSize()) {
                        if (filteredDownloads.isNotEmpty()) {
                            item {
                                Text(
                                    "已下载歌曲 (${filteredDownloads.size})",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)
                                )
                            }
                            itemsIndexed(
                                items = filteredDownloads,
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
                                "设备本地音乐 (${filteredLocalTracks.size})",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp)
                            )
                        }
                        itemsIndexed(
                            items = filteredLocalTracks,
                            key = { idx, t -> "loc_${t.id}_$idx" },
                            contentType = { _, _ -> "track" }
                        ) { idx, track ->
                            TrackListItem(
                                track = track,
                                index = idx,
                                isCurrent = state.currentTrack?.trackKey() == track.trackKey(),
                                isFavorite = track.trackKey() in state.favoriteKeys,
                                onPlay = { vm.playTracks(filteredLocalTracks, idx) },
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
