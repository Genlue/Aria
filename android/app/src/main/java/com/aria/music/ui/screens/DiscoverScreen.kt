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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.CoverArtwork
import com.aria.music.ui.components.TrackListItem
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassChip
import com.aria.music.ui.liquidglass.LiquidGlassIconButton
import com.aria.music.ui.liquidglass.LiquidGlassSection
import com.aria.music.ui.liquidglass.LiquidGlassTopHeader
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.liquidglass.liquidGlassSurface

private val DISCOVER_PLATFORMS = listOf(
    "wy" to "网易云",
    "tx" to "QQ音乐",
    "kg" to "酷狗",
    "kw" to "酷我"
)

@Composable
fun DiscoverScreen(state: AriaUiState, vm: AriaViewModel) {
    val currentKey = state.currentTrack?.trackKey()
    val bottomPad = LocalLiquidContentPadding.current.calculateBottomPadding()
    val opened = state.openedPlaylist
    if (opened != null) {
        val detailListState = rememberLazyListState()
        Column(modifier = Modifier.fillMaxSize()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .statusBarsPadding()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                LiquidGlassIconButton(
                    onClick = { vm.closeDiscoverPlaylist() },
                    icon = Icons.AutoMirrored.Rounded.ArrowBack,
                    contentDescription = "返回"
                )
                Text(
                    text = opened.summary.name,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f)
                )
            }
            LiquidGlassSection(
                modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                contentPadding = PaddingValues(14.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    CoverArtwork(url = opened.summary.coverUrl, size = 88.dp, cornerRadius = 14.dp)
                    Spacer(Modifier.width(14.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = opened.summary.name,
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Bold,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = "${opened.summary.creator} · ${opened.tracks.size} 首",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Spacer(Modifier.height(10.dp))
                        LiquidGlassButton(
                            onClick = { vm.playTracks(opened.tracks, 0) },
                            enabled = opened.tracks.isNotEmpty(),
                            accent = true,
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 7.dp)
                        ) {
                            Icon(Icons.Rounded.PlayArrow, null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(4.dp))
                            Text("播放全部")
                        }
                    }
                }
            }
            LazyColumn(
                state = detailListState,
                modifier = Modifier.weight(1f),
                contentPadding = PaddingValues(top = 6.dp, bottom = bottomPad + 16.dp)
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
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(bottom = bottomPad + 16.dp)
    ) {
        item(key = "discover_header", contentType = "header") {
            Column {
                LiquidGlassTopHeader(title = "发现音乐")
                Spacer(Modifier.height(4.dp))
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    items(
                        items = DISCOVER_PLATFORMS,
                        key = { it.first },
                        contentType = { "platform_chip" }
                    ) { (code, label) ->
                        LiquidGlassChip(
                            selected = state.discoverSource == code,
                            onClick = { vm.loadDiscoverData(code) },
                            label = label
                        )
                    }
                }
                if (state.isLoadingDiscover) {
                    Spacer(Modifier.height(10.dp))
                    LinearProgressIndicator(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp)
                            .height(3.dp)
                            .clip(CircleShape)
                    )
                }
            }
        }

        if (state.hotPlaylists.isNotEmpty()) {
            item(key = "hot_playlists_section", contentType = "playlists_section") {
                Column(modifier = Modifier.padding(top = 18.dp)) {
                    Text(
                        text = "精选歌单",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 20.dp)
                    )
                    Spacer(Modifier.height(10.dp))
                    LazyRow(
                        state = playlistRowState,
                        contentPadding = PaddingValues(horizontal = 16.dp),
                        horizontalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        items(
                            items = state.hotPlaylists,
                            key = { "${it.source}:${it.id}" },
                            contentType = { "playlist_card" }
                        ) { pl ->
                            Column(
                                modifier = Modifier
                                    .width(144.dp)
                                    .clip(RoundedCornerShape(18.dp))
                                    .liquidGlassSurface(shape = RoundedCornerShape(18.dp))
                                    .clickable { vm.openDiscoverPlaylist(pl) }
                                    .padding(8.dp)
                            ) {
                                CoverArtwork(url = pl.coverUrl, size = 128.dp, cornerRadius = 12.dp)
                                Spacer(Modifier.height(8.dp))
                                Text(
                                    text = pl.name,
                                    style = MaterialTheme.typography.bodySmall,
                                    fontWeight = FontWeight.Medium,
                                    minLines = 2,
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
                            .padding(horizontal = 20.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = "热门榜单",
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Bold
                        )
                        if (state.chartTracks.isNotEmpty()) {
                            LiquidGlassButton(
                                onClick = { vm.playTracks(state.chartTracks, 0) },
                                accent = true,
                                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp)
                            ) {
                                Icon(Icons.Rounded.PlayArrow, null, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(4.dp))
                                Text("播放全部")
                            }
                        }
                    }
                    Spacer(Modifier.height(10.dp))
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
                            LiquidGlassChip(
                                selected = state.selectedChartId == chart.id,
                                onClick = { vm.selectChart(chart.id) },
                                label = chart.name
                            )
                        }
                    }
                    Spacer(Modifier.height(8.dp))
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
    }
}
