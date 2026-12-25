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
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.aria.music.data.formatBytes
import com.aria.music.data.sourceLabel
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.AriaGlassTopBar
import com.aria.music.ui.components.AriaSwitchMenuCapsule
import com.aria.music.ui.components.AriaTopBarIconCapsule
import com.aria.music.ui.components.AriaTopBarMenuItem
import com.aria.music.ui.components.CoverArtwork
import com.aria.music.ui.components.TrackListItem
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.glassdesign.components.ButtonVariant
import com.glassdesign.components.GlassButton
import com.glassdesign.components.GlassCard
import com.glassdesign.components.GlassCollapsibleSearchBar
import com.glassdesign.components.GlassDivider
import com.glassdesign.components.GlassField
import com.glassdesign.components.GlassIconButton
import com.glassdesign.components.GlassProgress
import com.glassdesign.components.GlassSearchField
import com.glassdesign.components.GlassSheet
import com.glassdesign.components.IconButtonVariant
import com.glassdesign.components.rememberGlassCollapsibleCapsuleState
import com.glassdesign.glass.GlassWallpaperBackground
import com.glassdesign.glass.crystalBackdropSource
import com.glassdesign.glass.glassShape
import com.glassdesign.glass.interactiveHighlight
import com.glassdesign.glass.rememberCrystalLayerBackdrop
import com.glassdesign.glass.rememberLiquidPressState
import com.glassdesign.icons.GlassIcon
import com.glassdesign.theme.GlassTheme
import com.glassdesign.tokens.GlassGeneratedTokens
import uniffi.aria_uniffi.FfiTrack

private fun trackMatchesLibraryQuery(track: FfiTrack, queryLower: String): Boolean {
    if (queryLower.isEmpty()) return true
    return track.name.lowercase().contains(queryLower) ||
        track.artist.lowercase().contains(queryLower) ||
        track.album.lowercase().contains(queryLower) ||
        sourceLabel(track.source).lowercase().contains(queryLower)
}

@Composable
private fun LibraryEmptyState(
    message: String,
    bottomPadding: Dp,
    topPadding: Dp = 0.dp,
    actionLabel: String? = null,
    onAction: (() -> Unit)? = null,
) {
    val colors = GlassTheme.colors
    Box(
        modifier = Modifier
            .fillMaxSize()
            .padding(top = topPadding, bottom = bottomPadding)
            .padding(horizontal = 24.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier.fillMaxWidth(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            GlassIcon(
                key = GlassGeneratedTokens.IconKey.ALBUM,
                size = 34.dp,
                tint = colors.textTertiary,
            )
            Text(
                text = message,
                fontSize = GlassGeneratedTokens.Typography.fs17,
                fontWeight = FontWeight.SemiBold,
                color = colors.textPrimary,
            )
            Text(
                text = "前往「发现」收藏喜欢的歌曲或创建歌单",
                fontSize = GlassGeneratedTokens.Typography.fs12,
                color = colors.textSecondary,
            )
            if (actionLabel != null && onAction != null) {
                Spacer(Modifier.height(4.dp))
                GlassButton(
                    label = actionLabel,
                    variant = ButtonVariant.Primary,
                    onClick = onAction,
                )
            }
        }
    }
}

@Composable
fun LibraryScreen(state: AriaUiState, vm: AriaViewModel) {
    val selectedSubTab = state.librarySubTab
    var libraryQuery by remember { mutableStateOf("") }
    var playlistQuery by remember { mutableStateOf("") }
    var showNewPlaylistDialog by remember { mutableStateOf(false) }
    var newPlaylistName by remember { mutableStateOf("") }
    val contentInsets = LocalLiquidContentPadding.current
    val startPad = contentInsets.calculateLeftPadding(LayoutDirection.Ltr)
    val bottomPad = contentInsets.calculateBottomPadding()
    val density = LocalDensity.current
    val statusBarTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val colors = GlassTheme.colors

    val librarySections = remember {
        listOf(
            AriaTopBarMenuItem(value = 0, label = "我喜欢", iconKey = GlassGeneratedTokens.IconKey.HEART),
            AriaTopBarMenuItem(value = 1, label = "歌单", iconKey = GlassGeneratedTokens.IconKey.ALBUM),
            AriaTopBarMenuItem(value = 2, label = "历史", iconKey = GlassGeneratedTokens.IconKey.CLOCK),
            AriaTopBarMenuItem(value = 3, label = "本地", iconKey = GlassGeneratedTokens.IconKey.HARD_DRIVE),
        )
    }

    val currentOpened = state.openedUserPlaylistId?.let { curId -> state.playlists.firstOrNull { it.id == curId } }

    if (currentOpened != null) {
        val plQueryLower = playlistQuery.trim().lowercase()
        val filteredPlaylistTracks = remember(currentOpened.tracks, plQueryLower) {
            if (plQueryLower.isEmpty()) currentOpened.tracks
            else currentOpened.tracks.filter { trackMatchesLibraryQuery(it, plQueryLower) }
        }
        val detailBackdrop = rememberCrystalLayerBackdrop()
        var detailTopBarHeight by remember { mutableStateOf(statusBarTop + 60.dp) }
        val detailTopPad = detailTopBarHeight + 4.dp

        Box(modifier = Modifier.fillMaxSize()) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .crystalBackdropSource(detailBackdrop),
            ) {
                GlassWallpaperBackground(
                    colors = colors,
                    showAmbientOrbs = true,
                    modifier = Modifier.fillMaxSize(),
                )
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(start = startPad, top = detailTopPad, bottom = bottomPad + 16.dp),
                ) {
                    item(key = "playlist_hero") {
                        GlassCard(
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                            contentPadding = PaddingValues(14.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(14.dp),
                            ) {
                                CoverArtwork(
                                    url = currentOpened.coverUrl
                                        ?: currentOpened.tracks.firstOrNull { !it.coverUrl.isNullOrBlank() }?.coverUrl,
                                    size = 72.dp,
                                    cornerRadius = GlassGeneratedTokens.Radii.sm,
                                )
                                Column(
                                    modifier = Modifier.weight(1f),
                                    verticalArrangement = Arrangement.spacedBy(3.dp),
                                ) {
                                    Text(
                                        text = currentOpened.name,
                                        color = colors.textPrimary,
                                        fontSize = GlassGeneratedTokens.Typography.fs17,
                                        fontWeight = FontWeight.Bold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    val countLabel = buildString {
                                        append("共 ${currentOpened.tracks.size} 首歌曲")
                                        if (plQueryLower.isNotEmpty()) append(" · 匹配 ${filteredPlaylistTracks.size} 首")
                                        if (currentOpened.pinned) append(" · 已置顶")
                                    }
                                    Text(
                                        text = countLabel,
                                        color = colors.textSecondary,
                                        fontSize = GlassGeneratedTokens.Typography.fs12,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    if (currentOpened.description.isNotBlank()) {
                                        Text(
                                            text = currentOpened.description,
                                            color = colors.textTertiary,
                                            fontSize = GlassGeneratedTokens.Typography.fs11,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                            }
                            if (filteredPlaylistTracks.isNotEmpty()) {
                                GlassButton(
                                    label = "播放全部",
                                    icon = GlassGeneratedTokens.IconKey.PLAY,
                                    variant = ButtonVariant.Primary,
                                    onClick = { vm.playTracks(filteredPlaylistTracks, 0) },
                                )
                            }
                        }
                    }

                    item(key = "playlist_search") {
                        GlassSearchField(
                            value = playlistQuery,
                            onValueChange = { playlistQuery = it },
                            placeholder = "搜索歌单内歌曲、歌手或专辑",
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                        )
                    }

                    if (filteredPlaylistTracks.isEmpty()) {
                        item(key = "playlist_empty") {
                            GlassCard(
                                contentPadding = PaddingValues(horizontal = 24.dp, vertical = 28.dp),
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 24.dp, vertical = 20.dp),
                            ) {
                                Column(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                ) {
                                    Text(
                                        text = if (plQueryLower.isEmpty()) "歌单内暂无歌曲" else "未找到匹配的歌曲",
                                        color = colors.textSecondary,
                                        fontSize = GlassGeneratedTokens.Typography.fs13,
                                    )
                                }
                            }
                        }
                    } else {
                        itemsIndexed(
                            items = filteredPlaylistTracks,
                            key = { idx, t -> "${t.trackKey()}_$idx" },
                            contentType = { _, _ -> "track" },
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
                                onRemoveFromPlaylist = { vm.removeTrackFromPlaylist(track.trackKey(), currentOpened.id) },
                            )
                        }
                    }
                }
            }

            AriaGlassTopBar(
                title = currentOpened.name,
                canGoBack = state.canGoBack,
                canGoForward = state.canGoForward,
                onBack = { vm.goBack() },
                onForward = { vm.goForward() },
                backdrop = detailBackdrop,
                onBarHeightMeasured = { detailTopBarHeight = it },
                modifier = Modifier.align(Alignment.TopCenter),
                trailing = {
                    AriaTopBarIconCapsule(
                        iconKey = GlassGeneratedTokens.IconKey.PIN,
                        contentDescription = if (currentOpened.pinned) "从快捷歌单移除" else "添加到快捷歌单",
                        highlighted = currentOpened.pinned,
                        onClick = { vm.togglePlaylistPinned(currentOpened) },
                    )
                },
            )
        }
        return
    }

    val queryLower = libraryQuery.trim().lowercase()
    val filteredFavorites = remember(state.favorites, queryLower) {
        if (queryLower.isEmpty()) state.favorites
        else state.favorites.filter { trackMatchesLibraryQuery(it, queryLower) }
    }
    val filteredPlaylists = remember(state.playlists, queryLower) {
        val sorted = state.playlists.sortedBy { !it.pinned }
        if (queryLower.isEmpty()) sorted
        else sorted.filter { pl ->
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

    val libraryBackdrop = rememberCrystalLayerBackdrop()
    val searchCapsuleState = rememberGlassCollapsibleCapsuleState(initialExpanded = false)
    var headerHeight by remember { mutableStateOf(statusBarTop + 60.dp) }
    val contentTopPad = headerHeight + 4.dp
    val playlistCardShape = glassShape(GlassGeneratedTokens.Radii.lg)

    Box(modifier = Modifier.fillMaxSize()) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .crystalBackdropSource(libraryBackdrop),
        ) {
            GlassWallpaperBackground(
                colors = colors,
                showAmbientOrbs = true,
                modifier = Modifier.fillMaxSize(),
            )
            Box(modifier = Modifier.fillMaxSize().padding(start = startPad)) {
                when (selectedSubTab) {
                    0 -> {
                        if (filteredFavorites.isEmpty()) {
                            LibraryEmptyState(
                                message = if (queryLower.isEmpty()) "暂无收藏曲目" else "未找到匹配的收藏曲目",
                                bottomPadding = bottomPad,
                                topPadding = contentTopPad,
                                actionLabel = if (queryLower.isEmpty()) "去发现" else null,
                                onAction = if (queryLower.isEmpty()) {
                                    { vm.selectTab(com.aria.music.ui.MainTab.DISCOVER) }
                                } else null,
                            )
                        } else {
                            LazyColumn(
                                modifier = Modifier.fillMaxSize(),
                                contentPadding = PaddingValues(top = contentTopPad, bottom = bottomPad + 76.dp),
                            ) {
                                item(key = "lib_search") {
                                    GlassSearchField(
                                        value = libraryQuery,
                                        onValueChange = { libraryQuery = it },
                                        placeholder = "在音乐库中搜索歌名、歌手或歌单…",
                                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                                    )
                                }
                                item {
                                    val fc = state.favoriteCache
                                    GlassCard(
                                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                                        contentPadding = PaddingValues(14.dp),
                                    ) {
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Column(modifier = Modifier.weight(1f)) {
                                                Text(
                                                    text = "我喜欢 (${filteredFavorites.size})",
                                                    color = colors.textPrimary,
                                                    fontSize = GlassGeneratedTokens.Typography.fs15,
                                                    fontWeight = FontWeight.SemiBold,
                                                )
                                                Spacer(Modifier.height(2.dp))
                                                Text(
                                                    text = "已缓存 ${fc.cachedCount}/${state.favorites.count { it.source != "local" }} 首 (${formatBytes(fc.totalBytes)})",
                                                    color = colors.textSecondary,
                                                    fontSize = GlassGeneratedTokens.Typography.fs12,
                                                )
                                                if (fc.isSyncing && fc.syncingTotal > 0) {
                                                    Spacer(Modifier.height(2.dp))
                                                    Text(
                                                        text = "正在缓存 (${fc.syncingDone}/${fc.syncingTotal})：${fc.syncingTrackName.orEmpty()}",
                                                        color = colors.accent,
                                                        fontSize = GlassGeneratedTokens.Typography.fs11,
                                                        maxLines = 1,
                                                        overflow = TextOverflow.Ellipsis,
                                                    )
                                                }
                                            }
                                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                                GlassButton(
                                                    label = if (fc.isSyncing) "缓存中" else "同步缓存",
                                                    disabled = fc.isSyncing,
                                                    onClick = { vm.syncFavoritesCacheNow() },
                                                )
                                                GlassButton(
                                                    label = "播放",
                                                    icon = GlassGeneratedTokens.IconKey.PLAY,
                                                    variant = ButtonVariant.Primary,
                                                    onClick = { vm.playTracks(filteredFavorites, 0) },
                                                )
                                            }
                                        }
                                        if (fc.isSyncing && fc.syncingTotal > 0) {
                                            val frac = (fc.syncingDone.toFloat() / fc.syncingTotal.toFloat()).coerceIn(0f, 1f) * 100f
                                            GlassProgress(value = frac, modifier = Modifier.fillMaxWidth())
                                        }
                                    }
                                }
                                itemsIndexed(
                                    items = filteredFavorites,
                                    key = { idx, t -> "${t.trackKey()}_$idx" },
                                    contentType = { _, _ -> "track" },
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
                                        onDownload = { vm.downloadTrack(track) },
                                    )
                                }
                            }
                        }
                    }

                    1 -> {
                        if (filteredPlaylists.isEmpty()) {
                            LibraryEmptyState(
                                message = if (queryLower.isEmpty()) "暂无自建歌单" else "未找到匹配的歌单",
                                bottomPadding = bottomPad,
                                topPadding = contentTopPad,
                                actionLabel = if (queryLower.isEmpty()) "新建歌单" else null,
                                onAction = if (queryLower.isEmpty()) {
                                    { showNewPlaylistDialog = true }
                                } else null,
                            )
                        } else {
                            LazyColumn(
                                modifier = Modifier.fillMaxSize(),
                                contentPadding = PaddingValues(
                                    start = 16.dp,
                                    top = contentTopPad + 2.dp,
                                    end = 16.dp,
                                    bottom = bottomPad + 76.dp,
                                ),
                                verticalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                item(key = "playlists_header") {
                                    val pinnedCount = filteredPlaylists.count { it.pinned }
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(horizontal = 4.dp, vertical = 2.dp),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Column {
                                            Text(
                                                text = "我的歌单 (${filteredPlaylists.size})",
                                                color = colors.textPrimary,
                                                fontSize = GlassGeneratedTokens.Typography.fs15,
                                                fontWeight = FontWeight.Bold,
                                            )
                                            if (pinnedCount > 0) {
                                                Text(
                                                    text = "已置顶 $pinnedCount 个",
                                                    color = colors.accent,
                                                    fontSize = GlassGeneratedTokens.Typography.fs11,
                                                )
                                            }
                                        }
                                        GlassButton(
                                            label = "新建歌单",
                                            icon = GlassGeneratedTokens.IconKey.PLUS,
                                            variant = ButtonVariant.Primary,
                                            onClick = { showNewPlaylistDialog = true },
                                        )
                                    }
                                }
                                items(filteredPlaylists, key = { it.id }) { pl ->
                                    val highlightState = rememberLiquidPressState()
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .interactiveHighlight(
                                                state = highlightState,
                                                shape = playlistCardShape,
                                                enableJelly = false,
                                            )
                                            .clip(playlistCardShape)
                                            .background(colors.surfaceCard, playlistCardShape)
                                            .border(0.5.dp, colors.lineSoft, playlistCardShape)
                                            .clickable(
                                                interactionSource = remember { MutableInteractionSource() },
                                                indication = null,
                                                onClick = {
                                                    playlistQuery = libraryQuery
                                                    vm.openUserPlaylist(pl.id)
                                                },
                                            )
                                            .padding(horizontal = 12.dp, vertical = 10.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        CoverArtwork(
                                            url = pl.coverUrl
                                                ?: pl.tracks.firstOrNull { !it.coverUrl.isNullOrBlank() }?.coverUrl,
                                            size = 52.dp,
                                            cornerRadius = GlassGeneratedTokens.Radii.sm,
                                        )
                                        Spacer(Modifier.width(12.dp))
                                        Column(modifier = Modifier.weight(1f)) {
                                            Row(
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(5.dp),
                                            ) {
                                                if (pl.pinned) {
                                                    GlassIcon(
                                                        key = GlassGeneratedTokens.IconKey.PIN,
                                                        size = 13.dp,
                                                        tint = colors.accent,
                                                    )
                                                }
                                                Text(
                                                    text = pl.name,
                                                    color = colors.textPrimary,
                                                    fontSize = GlassGeneratedTokens.Typography.fs15,
                                                    fontWeight = FontWeight.SemiBold,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                )
                                            }
                                            Spacer(Modifier.height(2.dp))
                                            Text(
                                                text = "${pl.tracks.size} 首歌曲",
                                                color = colors.textSecondary,
                                                fontSize = GlassGeneratedTokens.Typography.fs12,
                                            )
                                        }
                                        GlassIconButton(
                                            icon = GlassGeneratedTokens.IconKey.PIN,
                                            label = if (pl.pinned) "从快捷歌单移除" else "添加到快捷歌单",
                                            variant = if (pl.pinned) IconButtonVariant.Tonal else IconButtonVariant.Plain,
                                            onClick = { vm.togglePlaylistPinned(pl) },
                                        )
                                        GlassIconButton(
                                            icon = GlassGeneratedTokens.IconKey.TRASH,
                                            label = "删除歌单",
                                            variant = IconButtonVariant.Plain,
                                            onClick = { vm.deletePlaylist(pl.id) },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    2 -> {
                        if (filteredPlayStats.isEmpty() && filteredHistory.isEmpty()) {
                            LibraryEmptyState(
                                message = if (queryLower.isEmpty()) "暂无播放历史" else "未找到匹配的统计或历史记录",
                                bottomPadding = bottomPad,
                                topPadding = contentTopPad,
                            )
                        } else {
                            LazyColumn(
                                modifier = Modifier.fillMaxSize(),
                                contentPadding = PaddingValues(top = contentTopPad, bottom = bottomPad + 76.dp),
                            ) {
                                item {
                                    GlassCard(
                                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                                        contentPadding = PaddingValues(14.dp),
                                    ) {
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Column(modifier = Modifier.weight(1f)) {
                                                Text(
                                                    text = "播放记录概览",
                                                    color = colors.textPrimary,
                                                    fontSize = GlassGeneratedTokens.Typography.fs15,
                                                    fontWeight = FontWeight.SemiBold,
                                                )
                                                Spacer(Modifier.height(2.dp))
                                                Text(
                                                    text = "排行 ${filteredPlayStats.size} 首 · 最近播放 ${filteredHistory.size} 首",
                                                    color = colors.textSecondary,
                                                    fontSize = GlassGeneratedTokens.Typography.fs12,
                                                )
                                            }
                                            if (filteredHistory.isNotEmpty()) {
                                                GlassButton(
                                                    label = "播放全部",
                                                    icon = GlassGeneratedTokens.IconKey.PLAY,
                                                    variant = ButtonVariant.Primary,
                                                    onClick = { vm.playTracks(filteredHistory, 0) },
                                                )
                                            }
                                        }
                                    }
                                }
                                if (filteredPlayStats.isNotEmpty()) {
                                    item {
                                        Text(
                                            text = "听歌排行 TOP (${filteredPlayStats.size})",
                                            color = colors.textPrimary,
                                            fontSize = GlassGeneratedTokens.Typography.fs15,
                                            fontWeight = FontWeight.Bold,
                                            modifier = Modifier.padding(horizontal = 20.dp, vertical = 10.dp),
                                        )
                                    }
                                    itemsIndexed(
                                        items = filteredPlayStats.take(20),
                                        key = { idx, s -> "stat_${s.track.trackKey()}_$idx" },
                                        contentType = { _, _ -> "track" },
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
                                            onDownload = { vm.downloadTrack(stat.track) },
                                        )
                                    }
                                    if (filteredHistory.isNotEmpty()) {
                                        item {
                                            GlassDivider(modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp))
                                        }
                                    }
                                }
                                item {
                                    Text(
                                        text = "最近播放 (${filteredHistory.size})",
                                        color = colors.textPrimary,
                                        fontSize = GlassGeneratedTokens.Typography.fs15,
                                        fontWeight = FontWeight.Bold,
                                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 10.dp),
                                    )
                                }
                                itemsIndexed(
                                    items = filteredHistory,
                                    key = { idx, t -> "hist_${t.trackKey()}_$idx" },
                                    contentType = { _, _ -> "track" },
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
                                        onDownload = { vm.downloadTrack(track) },
                                    )
                                }
                            }
                        }
                    }

                    3 -> {
                        if (filteredDownloads.isEmpty() && filteredLocalTracks.isEmpty()) {
                            LibraryEmptyState(
                                message = if (queryLower.isEmpty()) "暂无下载或本地音乐" else "未找到匹配的本地或下载曲目",
                                bottomPadding = bottomPad,
                                topPadding = contentTopPad,
                                actionLabel = if (queryLower.isEmpty()) "扫描本地" else null,
                                onAction = if (queryLower.isEmpty()) {
                                    { vm.scanLocalAudio() }
                                } else null,
                            )
                        } else {
                            LazyColumn(
                                modifier = Modifier.fillMaxSize(),
                                contentPadding = PaddingValues(top = contentTopPad, bottom = bottomPad + 76.dp),
                            ) {
                                item {
                                    GlassCard(
                                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                                        contentPadding = PaddingValues(14.dp),
                                    ) {
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                            verticalAlignment = Alignment.CenterVertically,
                                        ) {
                                            Column(modifier = Modifier.weight(1f)) {
                                                Text(
                                                    text = "本地与离线曲库",
                                                    color = colors.textPrimary,
                                                    fontSize = GlassGeneratedTokens.Typography.fs15,
                                                    fontWeight = FontWeight.SemiBold,
                                                )
                                                Spacer(Modifier.height(2.dp))
                                                Text(
                                                    text = "已下载 ${filteredDownloads.size} 首 · 本地音乐 ${filteredLocalTracks.size} 首",
                                                    color = colors.textSecondary,
                                                    fontSize = GlassGeneratedTokens.Typography.fs12,
                                                )
                                            }
                                            GlassButton(
                                                label = "扫描本地",
                                                icon = GlassGeneratedTokens.IconKey.REFRESH_CW,
                                                onClick = { vm.scanLocalAudio() },
                                            )
                                        }
                                    }
                                }
                                if (filteredDownloads.isNotEmpty()) {
                                    item {
                                        Text(
                                            text = "已下载歌曲 (${filteredDownloads.size})",
                                            color = colors.textPrimary,
                                            fontSize = GlassGeneratedTokens.Typography.fs15,
                                            fontWeight = FontWeight.Bold,
                                            modifier = Modifier.padding(horizontal = 20.dp, vertical = 10.dp),
                                        )
                                    }
                                    itemsIndexed(
                                        items = filteredDownloads,
                                        key = { idx, d -> "dl_${d.id}_$idx" },
                                        contentType = { _, _ -> "track" },
                                    ) { idx, rec ->
                                        TrackListItem(
                                            track = rec.track,
                                            index = idx,
                                            isCurrent = state.currentTrack?.trackKey() == rec.track.trackKey(),
                                            isFavorite = rec.track.trackKey() in state.favoriteKeys,
                                            onPlay = { vm.playSingle(rec.track) },
                                            onToggleFavorite = { vm.toggleFavorite(rec.track) },
                                            onEnqueueNext = { vm.enqueueNext(rec.track) },
                                            onAddToPlaylist = { vm.openPlaylistPicker(rec.track) },
                                        )
                                    }
                                    item {
                                        GlassDivider(modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp))
                                    }
                                }
                                item {
                                    Text(
                                        text = "设备本地音乐 (${filteredLocalTracks.size})",
                                        color = colors.textPrimary,
                                        fontSize = GlassGeneratedTokens.Typography.fs15,
                                        fontWeight = FontWeight.Bold,
                                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 10.dp),
                                    )
                                }
                                itemsIndexed(
                                    items = filteredLocalTracks,
                                    key = { idx, t -> "loc_${t.id}_$idx" },
                                    contentType = { _, _ -> "track" },
                                ) { idx, track ->
                                    TrackListItem(
                                        track = track,
                                        index = idx,
                                        isCurrent = state.currentTrack?.trackKey() == track.trackKey(),
                                        isFavorite = track.trackKey() in state.favoriteKeys,
                                        onPlay = { vm.playTracks(filteredLocalTracks, idx) },
                                        onToggleFavorite = { vm.toggleFavorite(track) },
                                        onEnqueueNext = { vm.enqueueNext(track) },
                                        onAddToPlaylist = { vm.openPlaylistPicker(track) },
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        AriaGlassTopBar(
            title = "音乐库",
            canGoBack = state.canGoBack,
            canGoForward = state.canGoForward,
            onBack = { vm.goBack() },
            onForward = { vm.goForward() },
            backdrop = libraryBackdrop,
            onBarHeightMeasured = { headerHeight = it },
            modifier = Modifier.align(Alignment.TopCenter),
            trailing = {
                AriaSwitchMenuCapsule(
                    items = librarySections,
                    selected = selectedSubTab,
                    onSelect = { vm.setLibrarySubTab(it) },
                    showLabel = false,
                )
            },
        )
    }

    GlassSheet(
        open = showNewPlaylistDialog,
        title = "新建歌单",
        onDismiss = { showNewPlaylistDialog = false },
        footer = {
            GlassButton(
                label = "取消",
                onClick = { showNewPlaylistDialog = false },
            )
            GlassButton(
                label = "创建",
                variant = ButtonVariant.Primary,
                disabled = newPlaylistName.isBlank(),
                onClick = {
                    if (newPlaylistName.isNotBlank()) {
                        vm.createPlaylist(newPlaylistName.trim())
                        newPlaylistName = ""
                        showNewPlaylistDialog = false
                    }
                },
            )
        },
    ) {
        GlassField(
            value = newPlaylistName,
            onValueChange = { newPlaylistName = it },
            placeholder = "输入歌单名称",
            singleLine = true,
        )
    }
}
