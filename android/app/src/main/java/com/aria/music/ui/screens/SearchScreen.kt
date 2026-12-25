package com.aria.music.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.AriaGlassTopBar
import com.aria.music.ui.components.AriaPlatformSwitchCapsule
import com.aria.music.ui.components.PlatformIcon
import com.aria.music.ui.components.TrackListItem
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.glassdesign.components.ButtonVariant
import com.glassdesign.components.GlassButton
import com.glassdesign.components.GlassLoadable
import com.glassdesign.components.GlassLoadableState
import com.glassdesign.components.GlassSearchField
import com.glassdesign.glass.GlassWallpaperBackground
import com.glassdesign.glass.crystalBackdropSource
import com.glassdesign.glass.glassCapsuleShape
import com.glassdesign.glass.interactiveHighlight
import com.glassdesign.glass.rememberCrystalLayerBackdrop
import com.glassdesign.glass.rememberLiquidPressState
import com.glassdesign.theme.GlassTheme
import com.glassdesign.tokens.GlassGeneratedTokens
import uniffi.aria_uniffi.FfiTrack

private val SEARCH_SOURCES = listOf(
    "all" to "全平台",
    "wy" to "网易云",
    "tx" to "QQ音乐",
    "kg" to "酷狗",
    "kw" to "酷我",
)

@Composable
fun SearchScreen(state: AriaUiState, vm: AriaViewModel) {
    val keyboard = LocalSoftwareKeyboardController.current
    val contentInsets = LocalLiquidContentPadding.current
    val startPad = contentInsets.calculateLeftPadding(LayoutDirection.Ltr)
    val bottomPad = contentInsets.calculateBottomPadding()
    val density = LocalDensity.current
    val statusBarTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val backdrop = rememberCrystalLayerBackdrop()
    val colors = GlassTheme.colors

    var topBarHeight by remember { mutableStateOf(statusBarTop + 60.dp) }
    val topClearance = topBarHeight

    Box(modifier = Modifier.fillMaxSize()) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .crystalBackdropSource(backdrop),
        ) {
            GlassWallpaperBackground(
                colors = colors,
                showAmbientOrbs = true,
                modifier = Modifier.fillMaxSize(),
            )

            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(start = startPad),
            ) {
                val searchLoadState: GlassLoadableState<List<FfiTrack>> = when {
                    state.isSearching -> GlassLoadableState.Loading
                    state.searchResults.isEmpty() -> GlassLoadableState.Empty
                    else -> GlassLoadableState.Ready(state.searchResults)
                }

                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(top = topClearance + 4.dp, bottom = bottomPad + 16.dp),
                ) {
                    item(key = "search_header", contentType = "search_header") {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp, vertical = 6.dp),
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                GlassSearchField(
                                    value = state.searchQuery,
                                    onValueChange = { vm.updateSearchQuery(it) },
                                    placeholder = "搜索歌曲、歌手或专辑",
                                    onSubmit = {
                                        keyboard?.hide()
                                        vm.search()
                                    },
                                    modifier = Modifier.weight(1f),
                                )
                                if (state.searchQuery.isNotBlank()) {
                                    GlassButton(
                                        label = "检索",
                                        variant = ButtonVariant.Primary,
                                        onClick = {
                                            keyboard?.hide()
                                            vm.search()
                                        },
                                    )
                                }
                            }

                            LazyRow(
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                items(SEARCH_SOURCES, key = { it.first }) { (code, label) ->
                                    val selected = state.searchSource == code
                                    val shape = glassCapsuleShape()
                                    val pressState = rememberLiquidPressState()
                                    Row(
                                        modifier = Modifier
                                            .height(34.dp)
                                            .interactiveHighlight(
                                                state = pressState,
                                                shape = shape,
                                                highlightColor = if (selected) colors.accent else Color.Unspecified,
                                                enableJelly = false,
                                            )
                                            .clip(shape)
                                            .background(
                                                if (selected) colors.accentSoft else colors.surfaceCard,
                                                shape,
                                            )
                                            .border(
                                                if (selected) 0.9.dp else 0.6.dp,
                                                if (selected) colors.accent.copy(alpha = 0.62f) else colors.lineSoft,
                                                shape,
                                            )
                                            .clickable(
                                                interactionSource = remember { MutableInteractionSource() },
                                                indication = null,
                                                role = Role.Button,
                                                onClick = { vm.updateSearchSource(code) },
                                            )
                                            .padding(horizontal = 12.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        PlatformIcon(
                                            source = code,
                                            size = 14.dp,
                                            tint = if (selected) colors.textPrimary else colors.textSecondary,
                                            branded = selected && code != "all",
                                        )
                                        Text(
                                            text = label,
                                            color = if (selected) colors.textPrimary else colors.textPrimary.copy(alpha = 0.86f),
                                            fontSize = GlassGeneratedTokens.Typography.fs12,
                                            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
                                            maxLines = 1,
                                        )
                                    }
                                }
                            }
                        }
                    }

                    if (state.isSearching || state.searchResults.isEmpty()) {
                        item(key = "search_state", contentType = "state") {
                            Box(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 24.dp, vertical = 48.dp),
                                contentAlignment = Alignment.Center,
                            ) {
                                GlassLoadable(
                                    state = searchLoadState,
                                    modifier = Modifier.fillMaxWidth(),
                                    emptyTitle = "输入关键词后点击搜索",
                                    emptyDescription = "支持跨平台搜索歌曲、歌手与专辑",
                                ) { }
                            }
                        }
                    } else {
                        val currentKey = state.currentTrack?.trackKey()
                        itemsIndexed(
                            items = state.searchResults,
                            key = { idx, t -> "${t.trackKey()}_$idx" },
                            contentType = { _, _ -> "track" },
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
                                onDownload = remember(track) { { vm.downloadTrack(track) } },
                            )
                        }
                    }
                }
            }
        }

        AriaGlassTopBar(
            title = "搜索",
            canGoBack = state.canGoBack,
            canGoForward = state.canGoForward,
            onBack = { vm.goBack() },
            onForward = { vm.goForward() },
            backdrop = backdrop,
            onBarHeightMeasured = { topBarHeight = it },
            modifier = Modifier.align(Alignment.TopCenter),
            trailing = {
                AriaPlatformSwitchCapsule(
                    selectedSource = state.searchSource,
                    onSelect = { vm.updateSearchSource(it) },
                    includeAll = true,
                    showLabel = false,
                )
            },
        )
    }
}
