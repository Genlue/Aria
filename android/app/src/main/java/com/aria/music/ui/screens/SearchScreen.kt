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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Clear
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.TrackListItem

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

    Column(modifier = Modifier.fillMaxSize()) {
        Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp)) {
            Text("搜索", style = MaterialTheme.typography.headlineMedium, fontWeight = FontWeight.Bold)
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = state.searchQuery,
                onValueChange = { vm.updateSearchQuery(it) },
                placeholder = { Text("搜索歌曲、歌手或专辑") },
                leadingIcon = { Icon(Icons.Rounded.Search, null) },
                trailingIcon = {
                    if (state.searchQuery.isNotEmpty()) {
                        IconButton(onClick = { vm.updateSearchQuery("") }) {
                            Icon(Icons.Rounded.Clear, contentDescription = "清空")
                        }
                    }
                },
                singleLine = true,
                shape = RoundedCornerShape(14.dp),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = {
                    keyboard?.hide()
                    vm.search()
                }),
                modifier = Modifier.fillMaxWidth()
            )
        }

        LazyRow(
            contentPadding = PaddingValues(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            items(SEARCH_SOURCES) { (code, label) ->
                FilterChip(
                    selected = state.searchSource == code,
                    onClick = { vm.updateSearchSource(code) },
                    label = { Text(label) }
                )
            }
        }

        Spacer(Modifier.height(6.dp))

        when {
            state.isSearching -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator()
            }
            state.searchResults.isEmpty() -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("输入关键词后点击搜索", color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            else -> LazyColumn(modifier = Modifier.fillMaxSize()) {
                val currentKey = state.currentTrack?.trackKey()
                itemsIndexed(
                    items = state.searchResults,
                    key = { idx, t -> "${t.trackKey()}_$idx" },
                    contentType = { _, _ -> "track" }
                ) { idx, track ->
                    val key = androidx.compose.runtime.remember(track.id, track.source) { track.trackKey() }
                    TrackListItem(
                        track = track,
                        index = idx,
                        isCurrent = currentKey == key,
                        isFavorite = key in state.favoriteKeys,
                        isCached = key in state.favoriteCache.cachedKeys,
                        isUnrecognized = key in state.favoriteCache.unrecognizedKeys,
                        onPlay = androidx.compose.runtime.remember(state.searchResults, idx) { { vm.playTracks(state.searchResults, idx) } },
                        onToggleFavorite = androidx.compose.runtime.remember(track) { { vm.toggleFavorite(track) } },
                        onEnqueueNext = androidx.compose.runtime.remember(track) { { vm.enqueueNext(track) } },
                        onAddToPlaylist = androidx.compose.runtime.remember(track) { { vm.openPlaylistPicker(track) } },
                        onFindFallback = androidx.compose.runtime.remember(track) { { vm.openFallbackPicker(track) } },
                        onDownload = androidx.compose.runtime.remember(track) { { vm.downloadTrack(track) } }
                    )
                }
                item(contentType = "spacer") { Spacer(Modifier.height(80.dp)) }
            }
        }
    }
}
