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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.aria.music.data.sourceLabel
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.AriaGlassTopBar
import com.aria.music.ui.components.AriaPlatformSwitchCapsule
import com.aria.music.ui.components.AriaTopBarIconCapsule
import com.aria.music.ui.components.CoverArtwork
import com.aria.music.ui.components.PlatformBadge
import com.aria.music.ui.components.PlatformIcon
import com.aria.music.ui.components.TrackListItem
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.glassdesign.components.ButtonVariant
import com.glassdesign.components.GlassButton
import com.glassdesign.components.GlassCard
import com.glassdesign.components.GlassErrorState
import com.glassdesign.components.GlassProgress
import com.glassdesign.glass.GlassWallpaperBackground
import com.glassdesign.glass.SurfaceKind
import com.glassdesign.glass.crystalBackdropSource
import com.glassdesign.glass.glassCapsuleShape
import com.glassdesign.glass.glassShape
import com.glassdesign.glass.glassSurface
import com.glassdesign.glass.interactiveHighlight
import com.glassdesign.glass.rememberCrystalLayerBackdrop
import com.glassdesign.glass.rememberLiquidPressState
import com.glassdesign.icons.GlassIcon
import com.glassdesign.theme.GlassTheme
import com.glassdesign.tokens.GlassGeneratedTokens
import uniffi.aria_uniffi.FfiPlaylistDetail

private val DISCOVER_PLATFORMS = listOf(
    "wy" to "网易云",
    "tx" to "QQ音乐",
    "kg" to "酷狗",
    "kw" to "酷我",
)

@Composable
fun DiscoverScreen(state: AriaUiState, vm: AriaViewModel) {
    val currentKey = state.currentTrack?.trackKey()
    val contentInsets = LocalLiquidContentPadding.current
    val startPad = contentInsets.calculateLeftPadding(LayoutDirection.Ltr)
    val bottomPad = contentInsets.calculateBottomPadding()
    val density = LocalDensity.current
    val statusBarTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val backdrop = rememberCrystalLayerBackdrop()
    val colors = GlassTheme.colors

    val mainListState = rememberLazyListState()
    val playlistRowState = rememberLazyListState()
    val chartChipRowState = rememberLazyListState()

    val opened = state.openedPlaylist
    if (opened != null) {
        val detailListState = rememberLazyListState()
        var detailTopBarHeight by remember { mutableStateOf(statusBarTop + 60.dp) }
        val detailTopClearance = detailTopBarHeight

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
                LazyColumn(
                    state = detailListState,
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(start = startPad, top = detailTopClearance + 4.dp, bottom = bottomPad + 16.dp),
                ) {
                    item(key = "playlist_hero", contentType = "playlist_hero") {
                        DiscoverPlaylistHeroCard(
                            opened = opened,
                            onPlayAll = { vm.playTracks(opened.tracks, 0) },
                        )
                        Spacer(Modifier.height(6.dp))
                    }

                    itemsIndexed(
                        items = opened.tracks,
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
                            onPlay = remember(opened.tracks, idx) { { vm.playTracks(opened.tracks, idx) } },
                            onToggleFavorite = remember(track) { { vm.toggleFavorite(track) } },
                            onEnqueueNext = remember(track) { { vm.enqueueNext(track) } },
                            onAddToPlaylist = remember(track) { { vm.openPlaylistPicker(track) } },
                            onFindFallback = remember(track) { { vm.openFallbackPicker(track) } },
                            onDownload = remember(track) { { vm.downloadTrack(track) } },
                        )
                    }
                }
            }

            AriaGlassTopBar(
                title = opened.summary.name,
                canGoBack = state.canGoBack,
                canGoForward = state.canGoForward,
                onBack = { vm.goBack() },
                onForward = { vm.goForward() },
                backdrop = backdrop,
                onBarHeightMeasured = { detailTopBarHeight = it },
                modifier = Modifier.align(Alignment.TopCenter),
                trailing = {
                    if (opened.tracks.isNotEmpty()) {
                        AriaTopBarIconCapsule(
                            iconKey = GlassGeneratedTokens.IconKey.PLAY,
                            contentDescription = "播放全部",
                            highlighted = true,
                            onClick = { vm.playTracks(opened.tracks, 0) },
                        )
                    }
                },
            )
        }
        return
    }

    val quickPlaylists = remember(state.playlists) { state.playlists.filter { it.pinned } }
    var mainTopBarHeight by remember { mutableStateOf(statusBarTop + 60.dp) }
    val mainTopClearance = mainTopBarHeight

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
            LazyColumn(
                state = mainListState,
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = startPad, top = mainTopClearance + 10.dp, bottom = bottomPad + 16.dp),
            ) {
                if (state.isLoadingDiscover) {
                    item(key = "discover_loading", contentType = "loading") {
                        GlassProgress(
                            value = 45f,
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                        )
                    }
                }

                if (!state.isLoadingDiscover && state.hotPlaylists.isEmpty() && state.charts.isEmpty()) {
                    item(key = "discover_empty_or_error", contentType = "empty") {
                        GlassErrorState(
                            title = "未能加载${sourceLabel(state.discoverSource)}推荐内容",
                            message = state.discoverError ?: "请检查网络连接或稍后重试",
                            retryLabel = "重新加载",
                            onRetry = { vm.loadDiscoverData(state.discoverSource) },
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                        )
                    }
                }

                if (quickPlaylists.isNotEmpty()) {
                    item(key = "quick_playlists_section", contentType = "quick_playlists_section") {
                        Column(modifier = Modifier.padding(top = 14.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 20.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                GlassIcon(
                                    key = GlassGeneratedTokens.IconKey.PIN,
                                    size = 15.dp,
                                    tint = colors.accent,
                                )
                                Text(
                                    text = "快捷歌单",
                                    color = colors.textPrimary,
                                    fontSize = GlassGeneratedTokens.Typography.fs17,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                            Spacer(Modifier.height(10.dp))
                            LazyRow(
                                contentPadding = PaddingValues(horizontal = 16.dp),
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                items(
                                    items = quickPlaylists,
                                    key = { "quick_${it.id}" },
                                    contentType = { "quick_playlist_card" },
                                ) { pl ->
                                    val cover = pl.coverUrl ?: pl.tracks.firstOrNull { !it.coverUrl.isNullOrBlank() }?.coverUrl
                                    DiscoverPlaylistCard(
                                        title = pl.name,
                                        subtitle = "${pl.tracks.size} 首歌曲",
                                        coverUrl = cover,
                                        onClick = { vm.openUserPlaylist(pl.id) },
                                        onQuickPlay = if (pl.tracks.isNotEmpty()) {
                                            { vm.playTracks(pl.tracks, 0) }
                                        } else {
                                            null
                                        },
                                    )
                                }
                            }
                        }
                    }
                }

                if (state.hotPlaylists.isNotEmpty()) {
                    item(key = "hot_playlists_section", contentType = "playlists_section") {
                        Column(modifier = Modifier.padding(top = 8.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 20.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Text(
                                    text = "精选歌单",
                                    color = colors.textPrimary,
                                    fontSize = GlassGeneratedTokens.Typography.fs17,
                                    fontWeight = FontWeight.Bold,
                                )
                                PlatformBadge(source = state.discoverSource, showLabel = true, branded = true)
                            }
                            Spacer(Modifier.height(10.dp))
                            LazyRow(
                                state = playlistRowState,
                                contentPadding = PaddingValues(horizontal = 16.dp),
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                            ) {
                                items(
                                    items = state.hotPlaylists,
                                    key = { "${it.source}:${it.id}" },
                                    contentType = { "playlist_card" },
                                ) { pl ->
                                    DiscoverPlaylistCard(
                                        title = pl.name,
                                        subtitle = null,
                                        coverUrl = pl.coverUrl,
                                        onClick = { vm.openDiscoverPlaylist(pl) },
                                        onQuickPlay = null,
                                    )
                                }
                            }
                        }
                    }
                }

                if (state.charts.isNotEmpty()) {
                    item(key = "charts_section", contentType = "charts_section") {
                        Column(modifier = Modifier.padding(top = 18.dp)) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 20.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = "热门榜单",
                                    color = colors.textPrimary,
                                    fontSize = GlassGeneratedTokens.Typography.fs17,
                                    fontWeight = FontWeight.Bold,
                                )
                                if (state.chartTracks.isNotEmpty()) {
                                    GlassButton(
                                        label = "播放全部",
                                        icon = GlassGeneratedTokens.IconKey.PLAY,
                                        variant = ButtonVariant.Primary,
                                        onClick = { vm.playTracks(state.chartTracks, 0) },
                                    )
                                }
                            }
                            Spacer(Modifier.height(8.dp))
                            LazyRow(
                                state = chartChipRowState,
                                contentPadding = PaddingValues(horizontal = 16.dp),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                items(
                                    items = state.charts,
                                    key = { "${it.source}:${it.id}" },
                                    contentType = { "chart_chip" },
                                ) { chart ->
                                    ChartChipPill(
                                        label = chart.name,
                                        selected = state.selectedChartId == chart.id,
                                        onClick = { vm.selectChart(chart.id) },
                                    )
                                }
                            }
                            Spacer(Modifier.height(8.dp))
                        }
                    }
                }

                if (!state.isLoadingDiscover && state.charts.isNotEmpty() && state.chartTracks.isEmpty()) {
                    item(key = "chart_tracks_empty", contentType = "empty") {
                        GlassCard(
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                            contentPadding = PaddingValues(16.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = state.discoverError ?: "该榜单曲目加载失败",
                                    color = colors.textSecondary,
                                    fontSize = GlassGeneratedTokens.Typography.fs13,
                                    modifier = Modifier
                                        .weight(1f)
                                        .padding(end = 10.dp),
                                )
                                GlassButton(
                                    label = "重试",
                                    variant = ButtonVariant.Primary,
                                    onClick = {
                                        val cid = state.selectedChartId.ifBlank { state.charts.firstOrNull()?.id.orEmpty() }
                                        if (cid.isNotBlank()) vm.selectChart(cid) else vm.loadDiscoverData(state.discoverSource)
                                    },
                                )
                            }
                        }
                    }
                }

                itemsIndexed(
                    items = state.chartTracks,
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
                        onPlay = remember(state.chartTracks, idx) { { vm.playTracks(state.chartTracks, idx) } },
                        onToggleFavorite = remember(track) { { vm.toggleFavorite(track) } },
                        onEnqueueNext = remember(track) { { vm.enqueueNext(track) } },
                        onAddToPlaylist = remember(track) { { vm.openPlaylistPicker(track) } },
                        onFindFallback = remember(track) { { vm.openFallbackPicker(track) } },
                        onDownload = remember(track) { { vm.downloadTrack(track) } },
                    )
                }
            }
        }

        AriaGlassTopBar(
            title = "发现",
            canGoBack = state.canGoBack,
            canGoForward = state.canGoForward,
            onBack = { vm.goBack() },
            onForward = { vm.goForward() },
            backdrop = backdrop,
            onBarHeightMeasured = { mainTopBarHeight = it },
            modifier = Modifier.align(Alignment.TopCenter),
            trailing = {
                AriaPlatformSwitchCapsule(
                    selectedSource = state.discoverSource,
                    onSelect = { vm.loadDiscoverData(it) },
                    includeAll = false,
                    showLabel = false,
                )
            },
        )
    }
}

@Composable
private fun PlatformFilterPill(
    source: String,
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val colors = GlassTheme.colors
    val shape = glassCapsuleShape()
    val pressState = rememberLiquidPressState()
    val bg = if (selected) colors.accent.copy(alpha = if (colors.isDark) 0.28f else 0.14f) else colors.surfaceCard
    val borderColor = if (selected) colors.accent.copy(alpha = 0.65f) else colors.lineSoft
    val fg = if (selected) colors.textPrimary else colors.textPrimary.copy(alpha = 0.86f)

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
            .background(bg, shape)
            .border(0.6.dp, borderColor, shape)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        PlatformIcon(
            source = source,
            size = 14.dp,
            tint = fg,
            branded = selected,
        )
        Text(
            text = label,
            color = fg,
            fontSize = GlassGeneratedTokens.Typography.fs12,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
        )
    }
}

@Composable
private fun ChartChipPill(
    label: String,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val colors = GlassTheme.colors
    val shape = glassCapsuleShape()
    val pressState = rememberLiquidPressState()
    val bg = if (selected) colors.accent else colors.surfaceCard
    val fg = if (selected) colors.textOnAccent else colors.textPrimary

    Box(
        modifier = Modifier
            .height(34.dp)
            .interactiveHighlight(
                state = pressState,
                shape = shape,
                highlightColor = if (selected) Color.White else Color.Unspecified,
                enableJelly = false,
            )
            .clip(shape)
            .background(bg, shape)
            .then(
                if (!selected) Modifier.border(0.5.dp, colors.lineSoft, shape) else Modifier,
            )
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = 14.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = fg,
            fontSize = GlassGeneratedTokens.Typography.fs12,
            fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1,
        )
    }
}

@Composable
private fun DiscoverPlaylistCard(
    title: String,
    subtitle: String?,
    coverUrl: String?,
    onClick: () -> Unit,
    onQuickPlay: (() -> Unit)?,
) {
    val colors = GlassTheme.colors
    val cardShape = glassShape(GlassGeneratedTokens.Radii.lg)
    val artworkRadius = GlassGeneratedTokens.Radii.sm
    val highlightState = rememberLiquidPressState()

    Column(
        modifier = Modifier
            .width(150.dp)
            .interactiveHighlight(
                state = highlightState,
                shape = cardShape,
                enableJelly = false,
            )
            .clip(cardShape)
            .background(colors.surfaceCard, cardShape)
            .border(0.5.dp, colors.lineSoft, cardShape)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onClick,
            )
            .padding(10.dp),
    ) {
        Box(modifier = Modifier.size(130.dp)) {
            CoverArtwork(url = coverUrl, size = 130.dp, cornerRadius = artworkRadius)
            if (onQuickPlay != null) {
                Box(
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(6.dp)
                        .size(32.dp)
                        .clip(CircleShape)
                        .glassSurface(
                            surface = SurfaceKind.Capsule,
                            shape = CircleShape,
                            backdrop = null,
                        )
                        .background(colors.surfaceElevated.copy(alpha = if (colors.isDark) 0.78f else 0.86f), CircleShape)
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            role = Role.Button,
                            onClick = onQuickPlay,
                        ),
                    contentAlignment = Alignment.Center,
                ) {
                    GlassIcon(
                        key = GlassGeneratedTokens.IconKey.PLAY,
                        size = 15.dp,
                        tint = colors.textPrimary,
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
            overflow = TextOverflow.Ellipsis,
        )
        if (subtitle != null) {
            Spacer(Modifier.height(2.dp))
            Text(
                text = subtitle,
                fontSize = GlassGeneratedTokens.Typography.fs11,
                color = colors.textSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@Composable
private fun DiscoverPlaylistHeroCard(
    opened: FfiPlaylistDetail,
    onPlayAll: () -> Unit,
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
                cornerRadius = GlassGeneratedTokens.Radii.md,
            )
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = opened.summary.name,
                    fontSize = GlassGeneratedTokens.Typography.fs22,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    color = colors.textPrimary,
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    PlatformBadge(source = opened.summary.source, showLabel = true, branded = true)
                    Text(
                        text = metaText,
                        fontSize = GlassGeneratedTokens.Typography.fs12,
                        color = colors.textSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
            GlassButton(
                label = "播放全部",
                icon = GlassGeneratedTokens.IconKey.PLAY,
                variant = ButtonVariant.Primary,
                disabled = opened.tracks.isEmpty(),
                onClick = onPlayAll,
            )
        }
    }
}
