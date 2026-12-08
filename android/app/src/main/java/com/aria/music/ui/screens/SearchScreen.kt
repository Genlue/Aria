package com.aria.music.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.TrackListItem
import com.aria.music.ui.liquidglass.BottomBarSquircleShape
import com.aria.music.ui.liquidglass.LiquidGlassBadgeIcon
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassChip
import com.aria.music.ui.liquidglass.LiquidGlassFloatingTopBar
import com.aria.music.ui.liquidglass.LiquidGlassProgressBar
import com.aria.music.ui.liquidglass.LiquidGlassSearchBar
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.liquidglass.layerBackdropSource
import com.aria.music.ui.liquidglass.liquidGlassSurface
import com.aria.music.ui.liquidglass.rememberLayerBackdrop
import com.aria.music.ui.theme.LocalAriaDarkTheme

private val SEARCH_SOURCES = listOf(
    "all" to "全平台",
    "wy" to "网易云",
    "tx" to "QQ音乐",
    "kg" to "酷狗",
    "kw" to "酷我"
)

@Composable
fun SearchScreen(state: AriaUiState, vm: AriaViewModel) {
    val keyboard = LocalSoftwareKeyboardController.current
    val bottomPad = LocalLiquidContentPadding.current.calculateBottomPadding()
    val density = LocalDensity.current
    val statusBarTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val backdrop = rememberLayerBackdrop()
    val isDark = LocalAriaDarkTheme.current

    var topChromeHeightPx by remember { mutableIntStateOf(0) }
    val topClearance = if (topChromeHeightPx > 0) {
        with(density) { topChromeHeightPx.toDp() }
    } else {
        statusBarTop + 172.dp
    }
    val emptyCardShape = remember { BottomBarSquircleShape(CornerSize(24.dp), smoothing = 0.6f) }

    Box(modifier = Modifier.fillMaxSize()) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .layerBackdropSource(backdrop)
        ) {
            when {
                state.isSearching -> Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(top = topClearance, bottom = bottomPad, start = 32.dp, end = 32.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Column(
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        LiquidGlassProgressBar(modifier = Modifier.widthIn(max = 220.dp))
                        Text(
                            text = "正在检索曲库...",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }

                state.searchResults.isEmpty() -> Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(top = topClearance, bottom = bottomPad, start = 24.dp, end = 24.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .shadow(
                                elevation = 10.dp,
                                shape = emptyCardShape,
                                clip = false,
                                ambientColor = Color.Black.copy(alpha = if (isDark) 0.24f else 0.10f),
                                spotColor = Color.Black.copy(alpha = if (isDark) 0.30f else 0.14f)
                            )
                            .clip(emptyCardShape)
                            .liquidGlassSurface(shape = emptyCardShape)
                            .padding(horizontal = 24.dp, vertical = 26.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        LiquidGlassBadgeIcon(
                            icon = Icons.Rounded.Search,
                            tint = MaterialTheme.colorScheme.primary,
                            size = 44.dp
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = "输入关键词后点击搜索",
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold
                        )
                        Text(
                            text = "支持跨平台搜索歌曲、歌手与专辑",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }

                else -> Box(modifier = Modifier.fillMaxSize()) {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(top = topClearance + 4.dp, bottom = bottomPad + 16.dp)
                ) {
                val currentKey = state.currentTrack?.trackKey()
                itemsIndexed(
                    items = state.searchResults,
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
                        onPlay = remember(state.searchResults, idx) { { vm.playTracks(state.searchResults, idx) } },
                        onToggleFavorite = remember(track) { { vm.toggleFavorite(track) } },
                        onEnqueueNext = remember(track) { { vm.enqueueNext(track) } },
                        onAddToPlaylist = remember(track) { { vm.openPlaylistPicker(track) } },
                        onFindFallback = remember(track) { { vm.openFallbackPicker(track) } },
                        onDownload = remember(track) { { vm.downloadTrack(track) } }
                    )
                }
            }
            }
            }
        }

        LiquidGlassFloatingTopBar(
            title = "搜索",
            backdrop = backdrop,
            modifier = Modifier
                .align(Alignment.TopCenter)
                .onGloballyPositioned { topChromeHeightPx = it.size.height },
            bottomContent = {
                LiquidGlassSearchBar(
                    query = state.searchQuery,
                    onQueryChange = { vm.updateSearchQuery(it) },
                    placeholder = "搜索歌曲、歌手或专辑",
                    backdrop = backdrop,
                    onSearch = {
                        keyboard?.hide()
                        vm.search()
                    },
                    trailing = {
                        if (state.searchQuery.isNotBlank()) {
                            LiquidGlassButton(
                                onClick = {
                                    keyboard?.hide()
                                    vm.search()
                                },
                                accent = true,
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 4.dp),
                                modifier = Modifier.height(34.dp)
                            ) {
                                Text("检索")
                            }
                        }
                    },
                    modifier = Modifier.padding(horizontal = 16.dp)
                )
                LazyRow(
                    contentPadding = PaddingValues(horizontal = 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    items(SEARCH_SOURCES, key = { it.first }) { (code, label) ->
                        LiquidGlassChip(
                            selected = state.searchSource == code,
                            onClick = { vm.updateSearchSource(code) },
                            label = label,
                            backdrop = backdrop
                        )
                    }
                }
            }
        )
    }
}
