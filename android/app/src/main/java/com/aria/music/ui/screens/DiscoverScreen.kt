package com.aria.music.ui.screens

import android.graphics.RenderEffect
import android.graphics.Shader
import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.Icon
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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asComposeRenderEffect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import coil.compose.AsyncImage
import coil.request.ImageRequest
import com.aria.music.data.sourceLabel
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.CoverArtwork
import com.aria.music.ui.components.TrackListItem
import com.aria.music.ui.liquidglass.BottomBarSquircleShape
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassChip
import com.aria.music.ui.liquidglass.LiquidGlassFloatingTopBar
import com.aria.music.ui.liquidglass.LiquidGlassIconButton
import androidx.compose.ui.unit.LayoutDirection
import com.aria.music.ui.liquidglass.LiquidGlassPageStage
import com.aria.music.ui.liquidglass.LiquidGlassProgressBar
import com.aria.music.ui.liquidglass.LiquidGlassSegmentedControl
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.liquidglass.interactiveHighlight
import com.aria.music.ui.liquidglass.liquidGlassSurface
import com.aria.music.ui.liquidglass.rememberInteractiveHighlightState
import com.aria.music.ui.liquidglass.rememberLayerBackdrop
import com.aria.music.ui.theme.LocalAriaDarkTheme
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import com.glassdesign.components.GlassCard
import com.glassdesign.glass.glassShape
import com.glassdesign.theme.GlassTheme
import com.glassdesign.tokens.GlassGeneratedTokens
import uniffi.aria_uniffi.FfiPlaylistDetail

private val DISCOVER_PLATFORMS = listOf(
    "wy" to "网易云",
    "tx" to "QQ音乐",
    "kg" to "酷狗",
    "kw" to "酷我"
)

@Composable
fun DiscoverScreen(state: AriaUiState, vm: AriaViewModel) {
    val currentKey = state.currentTrack?.trackKey()
    val contentInsets = LocalLiquidContentPadding.current
    val startPad = contentInsets.calculateLeftPadding(LayoutDirection.Ltr)
    val bottomPad = contentInsets.calculateBottomPadding()
    val density = LocalDensity.current
    val statusBarTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val backdrop = rememberLayerBackdrop()
    val isDark = LocalAriaDarkTheme.current

    val mainListState = rememberLazyListState()
    val playlistRowState = rememberLazyListState()
    val chartChipRowState = rememberLazyListState()

    val opened = state.openedPlaylist
    if (opened != null) {
        val detailListState = rememberLazyListState()
        var detailTopBarHeightPx by remember { mutableIntStateOf(0) }
        val detailTopClearance = if (detailTopBarHeightPx > 0) {
            with(density) { detailTopBarHeightPx.toDp() }
        } else {
            statusBarTop + 68.dp
        }

        Box(modifier = Modifier.fillMaxSize()) {
            LiquidGlassPageStage(backdrop = backdrop) {
                LazyColumn(
                    state = detailListState,
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(start = startPad, top = detailTopClearance + 4.dp, bottom = bottomPad + 16.dp)
                ) {
                item(key = "playlist_hero", contentType = "playlist_hero") {
                    DiscoverPlaylistHeroCard(
                        opened = opened,
                        isDark = isDark,
                        onPlayAll = { vm.playTracks(opened.tracks, 0) }
                    )
                    Spacer(Modifier.height(6.dp))
                }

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

            LiquidGlassFloatingTopBar(
                title = opened.summary.name,
                onBack = { vm.closeDiscoverPlaylist() },
                backdrop = backdrop,
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .onGloballyPositioned { detailTopBarHeightPx = it.size.height }
            )
        }
        return
    }

    val quickPlaylists = remember(state.playlists) { state.playlists.filter { it.pinned } }
    var mainTopBarHeightPx by remember { mutableIntStateOf(0) }
    val mainTopClearance = if (mainTopBarHeightPx > 0) {
        with(density) { mainTopBarHeightPx.toDp() }
    } else {
        statusBarTop + 68.dp
    }
    val emptyCardShape = remember { BottomBarSquircleShape(CornerSize(22.dp), smoothing = 0.6f) }

    Box(modifier = Modifier.fillMaxSize()) {
        LiquidGlassPageStage(backdrop = backdrop) {
            LazyColumn(
                state = mainListState,
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = startPad, top = mainTopClearance + 4.dp, bottom = bottomPad + 16.dp)
            ) {
            if (state.isLoadingDiscover) {
                item(key = "discover_loading", contentType = "loading") {
                    LiquidGlassProgressBar(
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp)
                    )
                }
            }

            if (!state.isLoadingDiscover && state.hotPlaylists.isEmpty() && state.charts.isEmpty()) {
                item(key = "discover_empty_or_error", contentType = "empty") {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 20.dp)
                            .clip(emptyCardShape)
                            .liquidGlassSurface(shape = emptyCardShape)
                            .padding(horizontal = 20.dp, vertical = 22.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Text(
                            text = "未能加载${sourceLabel(state.discoverSource)}推荐内容",
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                            color = MaterialTheme.colorScheme.onSurface
                        )
                        Text(
                            text = state.discoverError ?: "请检查网络连接或稍后重试",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            textAlign = TextAlign.Center
                        )
                        LiquidGlassButton(
                            onClick = { vm.loadDiscoverData(state.discoverSource) },
                            accent = true,
                            contentPadding = PaddingValues(horizontal = 16.dp, vertical = 8.dp)
                        ) {
                            Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(17.dp))
                            Spacer(Modifier.width(6.dp))
                            Text("重新加载")
                        }
                    }
                }
            }

            if (quickPlaylists.isNotEmpty()) {
                item(key = "quick_playlists_section", contentType = "quick_playlists_section") {
                    Column(modifier = Modifier.padding(top = 18.dp)) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 20.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.PushPin,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.primary,
                                modifier = Modifier.size(16.dp)
                            )
                            Text(
                                text = "快捷歌单",
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.Bold
                            )
                        }
                        Spacer(Modifier.height(10.dp))
                        LazyRow(
                            contentPadding = PaddingValues(horizontal = 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            items(
                                items = quickPlaylists,
                                key = { "quick_${it.id}" },
                                contentType = { "quick_playlist_card" }
                            ) { pl ->
                                val cover = pl.coverUrl ?: pl.tracks.firstOrNull { !it.coverUrl.isNullOrBlank() }?.coverUrl
                                DiscoverPlaylistCard(
                                    title = pl.name,
                                    subtitle = "${pl.tracks.size} 首歌曲",
                                    coverUrl = cover,
                                    isDark = isDark,
                                    onClick = { vm.openUserPlaylist(pl.id) },
                                    onQuickPlay = if (pl.tracks.isNotEmpty()) {
                                        { vm.playTracks(pl.tracks, 0) }
                                    } else {
                                        null
                                    }
                                )
                            }
                        }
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
                                DiscoverPlaylistCard(
                                    title = pl.name,
                                    subtitle = null,
                                    coverUrl = pl.coverUrl,
                                    isDark = isDark,
                                    onClick = { vm.openDiscoverPlaylist(pl) },
                                    onQuickPlay = null
                                )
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

            if (!state.isLoadingDiscover && state.charts.isNotEmpty() && state.chartTracks.isEmpty()) {
                item(key = "chart_tracks_empty", contentType = "empty") {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 10.dp)
                            .clip(emptyCardShape)
                            .liquidGlassSurface(shape = emptyCardShape)
                            .padding(16.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = state.discoverError ?: "该榜单曲目加载失败",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier
                                .weight(1f)
                                .padding(end = 10.dp)
                        )
                        LiquidGlassButton(
                            onClick = {
                                val cid = state.selectedChartId.ifBlank { state.charts.firstOrNull()?.id.orEmpty() }
                                if (cid.isNotBlank()) vm.selectChart(cid) else vm.loadDiscoverData(state.discoverSource)
                            },
                            accent = true,
                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                        ) {
                            Text("重试")
                        }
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

        LiquidGlassFloatingTopBar(
            title = "发现音乐",
            backdrop = backdrop,
            modifier = Modifier
                .align(Alignment.TopCenter)
                .onGloballyPositioned { mainTopBarHeightPx = it.size.height },
            bottomContent = {
                LiquidGlassSegmentedControl(
                    items = DISCOVER_PLATFORMS,
                    selected = state.discoverSource,
                    onSelect = { vm.loadDiscoverData(it) },
                    height = 38.dp,
                    modifier = Modifier.padding(horizontal = 16.dp)
                )
            }
        )
    }
}

@Composable
private fun DiscoverPlaylistCard(
    title: String,
    subtitle: String?,
    coverUrl: String?,
    isDark: Boolean,
    onClick: () -> Unit,
    onQuickPlay: (() -> Unit)?
) {
    val colors = GlassTheme.colors
    val cardShape = glassShape(GlassGeneratedTokens.Radii.lg)
    val artworkRadius = GlassGeneratedTokens.Radii.sm
    val highlightState = rememberInteractiveHighlightState()

    Column(
        modifier = Modifier
            .width(150.dp)
            .interactiveHighlight(
                state = highlightState,
                shape = cardShape,
                enableJelly = false
            )
            .clip(cardShape)
            .background(colors.surfaceCard, cardShape)
            .border(0.5.dp, colors.lineSoft, cardShape)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onClick
            )
            .padding(10.dp)
    ) {
        Box(modifier = Modifier.size(130.dp)) {
            CoverArtwork(url = coverUrl, size = 130.dp, cornerRadius = artworkRadius)
            if (onQuickPlay != null) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(6.dp)
                ) {
                    LiquidGlassIconButton(
                        onClick = onQuickPlay,
                        icon = Icons.Rounded.PlayArrow,
                        contentDescription = "播放歌单",
                        size = 32.dp,
                        iconSize = 18.dp
                    )
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            text = title,
            fontSize = GlassGeneratedTokens.Typography.fs13,
            fontWeight = FontWeight.SemiBold,
            color = colors.textPrimary,
            minLines = if (subtitle == null) 2 else 1,
            maxLines = if (subtitle == null) 2 else 1,
            overflow = TextOverflow.Ellipsis
        )
        if (subtitle != null) {
            Spacer(Modifier.height(2.dp))
            Text(
                text = subtitle,
                fontSize = GlassGeneratedTokens.Typography.fs11,
                color = colors.textSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun DiscoverPlaylistHeroCard(
    opened: FfiPlaylistDetail,
    isDark: Boolean,
    onPlayAll: () -> Unit
) {
    val colors = GlassTheme.colors
    val coverUrl = opened.summary.coverUrl
    val creator = opened.summary.creator.takeIf { it.isNotBlank() }
    val metaText = if (creator != null) {
        "$creator · ${opened.tracks.size} 首"
    } else {
        "${opened.tracks.size} 首歌曲"
    }

    GlassCard(
        modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
        contentPadding = PaddingValues(horizontal = 20.dp, vertical = 20.dp),
    ) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            CoverArtwork(
                url = coverUrl,
                size = 116.dp,
                cornerRadius = GlassGeneratedTokens.Radii.md
            )
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Text(
                    text = opened.summary.name,
                    fontSize = GlassGeneratedTokens.Typography.fs22,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    color = colors.textPrimary
                )
                Text(
                    text = metaText,
                    fontSize = GlassGeneratedTokens.Typography.fs12,
                    color = colors.textSecondary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            LiquidGlassButton(
                onClick = onPlayAll,
                enabled = opened.tracks.isNotEmpty(),
                accent = true,
                contentPadding = PaddingValues(horizontal = 24.dp, vertical = 10.dp)
            ) {
                Icon(Icons.Rounded.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(Modifier.width(4.dp))
                Text("播放全部", fontSize = GlassGeneratedTokens.Typography.fs15, fontWeight = FontWeight.SemiBold)
            }
        }
    }
}
