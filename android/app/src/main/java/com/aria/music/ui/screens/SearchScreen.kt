package com.aria.music.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.TrackListItem
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassChip
import com.aria.music.ui.liquidglass.LiquidGlassSearchBar
import com.aria.music.ui.liquidglass.LiquidGlassSection
import com.aria.music.ui.liquidglass.LiquidGlassTopHeader
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding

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

    Column(modifier = Modifier.fillMaxSize()) {
        LiquidGlassTopHeader(title = "搜索")

        LiquidGlassSearchBar(
            query = state.searchQuery,
            onQueryChange = { vm.updateSearchQuery(it) },
            placeholder = "搜索歌曲、歌手或专辑",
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

        Spacer(Modifier.height(10.dp))

        LazyRow(
            contentPadding = PaddingValues(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            items(SEARCH_SOURCES, key = { it.first }) { (code, label) ->
                LiquidGlassChip(
                    selected = state.searchSource == code,
                    onClick = { vm.updateSearchSource(code) },
                    label = label
                )
            }
        }

        Spacer(Modifier.height(8.dp))

        when {
            state.isSearching -> Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(bottom = bottomPad),
                contentAlignment = Alignment.Center
            ) {
                CircularProgressIndicator()
            }

            state.searchResults.isEmpty() -> Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 24.dp)
                    .padding(bottom = bottomPad),
                contentAlignment = Alignment.Center
            ) {
                LiquidGlassSection(
                    contentPadding = PaddingValues(horizontal = 24.dp, vertical = 22.dp),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Rounded.Search,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(28.dp)
                        )
                        Text(
                            text = "输入关键词后点击搜索",
                            style = MaterialTheme.typography.bodyMedium,
                            fontWeight = FontWeight.Medium
                        )
                        Text(
                            text = "支持跨平台搜索歌曲、歌手与专辑",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }

            else -> LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(top = 4.dp, bottom = bottomPad + 16.dp)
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
