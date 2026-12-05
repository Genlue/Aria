package com.aria.music.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.CoverArtwork
import com.aria.music.ui.components.TrackListItem

private val DISCOVER_PLATFORMS = listOf(
    "wy" to "网易云",
    "tx" to "QQ音乐",
    "kg" to "酷狗",
    "kw" to "酷我"
)

@Composable
fun DiscoverScreen(state: AriaUiState, vm: AriaViewModel) {
    val currentKey = state.currentTrack?.trackKey()
    val opened = state.openedPlaylist
    if (opened != null) {
        val detailListState = rememberLazyListState()
        Column(modifier = Modifier.fillMaxSize()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                IconButton(onClick = { vm.closeDiscoverPlaylist() }) {
                    Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "返回")
                }
                Text(
                    text = opened.summary.name,
                    style = MaterialTheme.typography.titleMedium,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                CoverArtwork(url = opened.summary.coverUrl, size = 88.dp, cornerRadius = 12.dp)
                Spacer(Modifier.width(14.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(opened.summary.name, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                    Text(
                        "${opened.summary.creator} · ${opened.tracks.size} 首",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    Spacer(Modifier.height(8.dp))
                    Button(onClick = { vm.playTracks(opened.tracks, 0) }) {
                        Icon(Icons.Rounded.PlayArrow, null)
                        Spacer(Modifier.width(4.dp))
                        Text("播放全部")
                    }
                }
            }
            LazyColumn(
                state = detailListState,
                modifier = Modifier.weight(1f)
            ) {
                itemsIndexed(
                    items = opened.tracks,
                    key = { idx, t -> "${t.trackKey()}_$idx" },
                    contentType = { _, _ -> "track" }
                ) { idx, track ->
                    val key = remember(track.id, track.source) { track.trackKey() }
                    TrackListItem(
                        track = track,
                        index = idx,
                        isCurrent = currentKey == key,
                        isFavorite = key in state.favoriteKeys,
                        isCached = key in state.favoriteCache.cachedKeys,
                        isUnrecognized = key in state.favoriteCache.unrecognizedKeys,
                        onPlay = remember(opened.tracks, idx) { { vm.playTracks(opened.tracks, idx) } },
                        onToggleFavorite = remember(track) { { vm.toggleFavorite(track) } },
                        onEnqueueNext = remember(track) { { vm.enqueueNext(track) } },
                        onAddToPlaylist = remember(track) { { vm.openPlaylistPicker(track) } },
                        onFindFallback = remember(track) { { vm.openFallbackPicker(track) } },
                        onDownload = remember(track) { { vm.downloadTrack(track) } }
                    )
                }
            }
        }
        return
    }

    val mainListState = rememberLazyListState()
    val playlistRowState = rememberLazyListState()
    val chartChipRowState = rememberLazyListState()

    LazyColumn(
        state = mainListState,
        modifier = Modifier.fillMaxSize()
    ) {
        item(key = "discover_header", contentType = "header") {
            Column(modifier = Modifier.padding(top = 12.dp)) {
                Text(
                    text = "发现音乐",
                    style = MaterialTheme.typography.headlineMedium,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 16.dp)
                )
                Spacer(Modifier.height(10.dp))
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    items(
                        items = DISCOVER_PLATFORMS,
                        key = { it.first },
                        contentType = { "platform_chip" }
                    ) { (code, label) ->
                        FilterChip(
                            selected = state.discoverSource == code,
                            onClick = { vm.loadDiscoverData(code) },
                            label = { Text(label) }
                        )
                    }
                }
                if (state.isLoadingDiscover) {
                    Spacer(Modifier.height(8.dp))
                    LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                }
            }
        }

        if (state.hotPlaylists.isNotEmpty()) {
            item(key = "hot_playlists_section", contentType = "playlists_section") {
                Column(modifier = Modifier.padding(top = 16.dp)) {
                    Text(
                        text = "精选歌单",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 16.dp)
                    )
                    Spacer(Modifier.height(10.dp))
                    LazyRow(
                        state = playlistRowState,
                        contentPadding = PaddingValues(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                        modifier = Modifier.height(184.dp)
                    ) {
                        items(
                            items = state.hotPlaylists,
                            key = { "${it.source}:${it.id}" },
                            contentType = { "playlist_card" }
                        ) { pl ->
                            Column(
                                modifier = Modifier
                                    .width(132.dp)
                                    .clickable { vm.openDiscoverPlaylist(pl) }
                            ) {
                                CoverArtwork(url = pl.coverUrl, size = 132.dp, cornerRadius = 12.dp)
                                Spacer(Modifier.height(6.dp))
                                Text(
                                    text = pl.name,
                                    style = MaterialTheme.typography.bodyMedium,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                    }
                }
            }
        }

        if (state.charts.isNotEmpty()) {
            item(key = "charts_section", contentType = "charts_section") {
                Column(modifier = Modifier.padding(top = 20.dp)) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "热门榜单",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Bold
                        )
                        if (state.chartTracks.isNotEmpty()) {
                            Button(
                                onClick = { vm.playTracks(state.chartTracks, 0) },
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp)
                            ) {
                                Text("播放全部")
                            }
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    LazyRow(
                        state = chartChipRowState,
                        contentPadding = PaddingValues(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        items(
                            items = state.charts,
                            key = { "${it.source}:${it.id}" },
                            contentType = { "chart_chip" }
                        ) { chart ->
                            FilterChip(
                                selected = state.selectedChartId == chart.id,
                                onClick = { vm.selectChart(chart.id) },
                                label = { Text(chart.name) }
                            )
                        }
                    }
                    Spacer(Modifier.height(6.dp))
                }
            }
        }

        itemsIndexed(
            items = state.chartTracks,
            key = { idx, t -> "${t.trackKey()}_$idx" },
            contentType = { _, _ -> "track" }
        ) { idx, track ->
            val key = remember(track.id, track.source) { track.trackKey() }
            TrackListItem(
                track = track,
                index = idx,
                isCurrent = currentKey == key,
                isFavorite = key in state.favoriteKeys,
                isCached = key in state.favoriteCache.cachedKeys,
                isUnrecognized = key in state.favoriteCache.unrecognizedKeys,
                onPlay = remember(state.chartTracks, idx) { { vm.playTracks(state.chartTracks, idx) } },
                onToggleFavorite = remember(track) { { vm.toggleFavorite(track) } },
                onEnqueueNext = remember(track) { { vm.enqueueNext(track) } },
                onAddToPlaylist = remember(track) { { vm.openPlaylistPicker(track) } },
                onFindFallback = remember(track) { { vm.openFallbackPicker(track) } },
                onDownload = remember(track) { { vm.downloadTrack(track) } }
            )
        }

        item(key = "discover_bottom_spacer", contentType = "spacer") {
            Spacer(Modifier.height(80.dp))
        }
    }
}
