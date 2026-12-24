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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.PushPin
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.aria.music.data.formatBytes
import com.aria.music.data.sourceLabel
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.components.CoverArtwork
import com.aria.music.ui.components.TrackListItem
import com.aria.music.ui.liquidglass.BottomBarSquircleShape
import com.aria.music.ui.liquidglass.LiquidGlassBottomSheet
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassDivider
import androidx.compose.ui.unit.LayoutDirection
import com.aria.music.ui.liquidglass.LiquidGlassFloatingTopBar
import com.aria.music.ui.liquidglass.LiquidGlassIconButton
import com.aria.music.ui.liquidglass.LiquidGlassPageStage
import com.aria.music.ui.liquidglass.LiquidGlassProgressBar
import com.aria.music.ui.liquidglass.LiquidGlassSearchBar
import com.aria.music.ui.liquidglass.LiquidGlassSection
import com.aria.music.ui.liquidglass.LiquidGlassSegmentedControl
import com.aria.music.ui.liquidglass.LiquidGlassTextField
import com.aria.music.ui.liquidglass.LocalLiquidBackdrop
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.aria.music.ui.liquidglass.interactiveHighlight
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import com.aria.music.ui.liquidglass.rememberInteractiveHighlightState
import com.aria.music.ui.liquidglass.rememberLayerBackdrop
import com.glassdesign.components.GlassCard
import com.glassdesign.components.GlassSettingsGroup
import com.glassdesign.components.GlassCollapsibleSearchBar
import com.glassdesign.components.rememberGlassCollapsibleCapsuleState
import com.glassdesign.glass.glassShape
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
    onAction: (() -> Unit)? = null
) {
    Box(
        modifier = Modifier
            .fillMaxSize()
            .padding(top = topPadding, bottom = bottomPadding)
            .padding(horizontal = 24.dp),
        contentAlignment = Alignment.Center
    ) {
        GlassCard(
            contentPadding = PaddingValues(horizontal = 24.dp, vertical = 22.dp),
            modifier = Modifier.fillMaxWidth()
        ) {
            Column(
                modifier = Modifier.fillMaxWidth(),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Text(
                    text = message,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                if (actionLabel != null && onAction != null) {
                    LiquidGlassButton(onClick = onAction, accent = true) {
                        Text(actionLabel)
                    }
                }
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

    // Keep opened playlist synced with latest state
    val currentOpened = state.openedUserPlaylistId?.let { curId -> state.playlists.firstOrNull { it.id == curId } }

    if (currentOpened != null) {
        val plQueryLower = playlistQuery.trim().lowercase()
        val filteredPlaylistTracks = remember(currentOpened.tracks, plQueryLower) {
            if (plQueryLower.isEmpty()) currentOpened.tracks
            else currentOpened.tracks.filter { trackMatchesLibraryQuery(it, plQueryLower) }
        }
        val detailBackdrop = rememberLayerBackdrop()
        var detailTopBarHeightPx by remember { mutableIntStateOf(0) }
        val detailTopPad = if (detailTopBarHeightPx > 0) {
            with(density) { detailTopBarHeightPx.toDp() } + 6.dp
        } else {
            104.dp
        }
        Box(modifier = Modifier.fillMaxSize()) {
            LiquidGlassPageStage(backdrop = detailBackdrop) {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(start = startPad, top = detailTopPad, bottom = bottomPad + 16.dp)
                ) {
                item(key = "playlist_hero") {
                    GlassCard(
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 4.dp),
                        contentPadding = PaddingValues(14.dp)
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(14.dp)
                        ) {
                            CoverArtwork(
                                url = currentOpened.coverUrl
                                    ?: currentOpened.tracks.firstOrNull { !it.coverUrl.isNullOrBlank() }?.coverUrl,
                                size = 72.dp,
                                cornerRadius = GlassGeneratedTokens.Radii.sm
                            )
                        Column(
                            modifier = Modifier.weight(1f),
                            verticalArrangement = Arrangement.spacedBy(3.dp)
                        ) {
                            Text(
                                text = currentOpened.name,
                                style = MaterialTheme.typography.titleMedium,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            val countLabel = buildString {
                                append("共 ${currentOpened.tracks.size} 首歌曲")
                                if (plQueryLower.isNotEmpty()) {
                                    append(" · 匹配 ${filteredPlaylistTracks.size} 首")
                                }
                                if (currentOpened.pinned) {
                                    append(" · 已置顶")
                                }
                            }
                            Text(
                                text = countLabel,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            if (currentOpened.description.isNotBlank()) {
                                Text(
                                    text = currentOpened.description,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.85f),
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                        }
                    }
                }

                item(key = "playlist_search") {
                    LiquidGlassSearchBar(
                        query = playlistQuery,
                        onQueryChange = { playlistQuery = it },
                        placeholder = "搜索歌单内歌曲、歌手或专辑",
                        backdrop = null,
                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp)
                    )
                }

                if (filteredPlaylistTracks.isEmpty()) {
                    item(key = "playlist_empty") {
                        GlassCard(
                            contentPadding = PaddingValues(horizontal = 24.dp, vertical = 28.dp),
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 24.dp, vertical = 20.dp)
                        ) {
                            Column(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalAlignment = Alignment.CenterHorizontally
                            ) {
                                Text(
                                    text = if (plQueryLower.isEmpty()) "歌单内暂无歌曲" else "未找到匹配的歌曲",
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant
                                )
                            }
                        }
                    }
                } else {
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
                }
                }
            }

            CompositionLocalProvider(LocalLiquidBackdrop provides detailBackdrop) {
                LiquidGlassFloatingTopBar(
                    title = currentOpened.name,
                    subtitle = "${currentOpened.tracks.size} 首歌曲",
                    onBack = {
                        vm.openUserPlaylist(null)
                        playlistQuery = ""
                    },
                    backdrop = detailBackdrop,
                    modifier = Modifier
                        .align(Alignment.TopCenter)
                        .onSizeChanged { detailTopBarHeightPx = it.height },
                    trailing = {
                        LiquidGlassIconButton(
                            onClick = { vm.togglePlaylistPinned(currentOpened) },
                            icon = if (currentOpened.pinned) Icons.Rounded.PushPin else Icons.Outlined.PushPin,
                            contentDescription = if (currentOpened.pinned) "从快捷歌单移除" else "添加到快捷歌单",
                            highlighted = currentOpened.pinned,
                            tint = if (currentOpened.pinned) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.onSurfaceVariant
                            }
                        )
                        LiquidGlassButton(
                            onClick = { vm.playTracks(filteredPlaylistTracks, 0) },
                            enabled = filteredPlaylistTracks.isNotEmpty(),
                            accent = true,
                            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 7.dp)
                        ) {
                            Icon(Icons.Rounded.PlayArrow, null, modifier = Modifier.size(18.dp))
                            Spacer(Modifier.width(4.dp))
                            Text("播放全部")
                        }
                    }
                )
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

    val subTabItems = remember {
        listOf(
            0 to "我喜欢",
            1 to "歌单",
            2 to "历史",
            3 to "本地"
        )
    }
    val libraryBackdrop = rememberLayerBackdrop()
    val colors = GlassTheme.colors
    val searchCapsuleState = rememberGlassCollapsibleCapsuleState(initialExpanded = false)
    var headerHeightPx by remember { mutableIntStateOf(0) }
    val contentTopPad = if (headerHeightPx > 0) {
        with(density) { headerHeightPx.toDp() } + 6.dp
    } else {
        124.dp
    }
    val playlistCardShape = glassShape(GlassGeneratedTokens.Radii.lg)

    Box(modifier = Modifier.fillMaxSize()) {
        LiquidGlassPageStage(
            backdrop = libraryBackdrop,
            modifier = Modifier.nestedScroll(searchCapsuleState.nestedScrollConnection)
        ) {
            Box(modifier = Modifier.fillMaxSize().padding(start = startPad)) {
            when (selectedSubTab) {
                0 -> {
                    if (filteredFavorites.isEmpty()) {
                        LibraryEmptyState(
                            message = if (queryLower.isEmpty()) "暂无收藏曲目" else "未找到匹配的收藏曲目",
                            bottomPadding = bottomPad,
                            topPadding = contentTopPad
                        )
                    } else {
                        LazyColumn(
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(top = contentTopPad, bottom = bottomPad + 16.dp)
                        ) {
                            item {
                                val fc = state.favoriteCache
                                GlassCard(
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                                    contentPadding = PaddingValues(14.dp)
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                text = "我喜欢 (${filteredFavorites.size})",
                                                style = MaterialTheme.typography.titleSmall,
                                                fontWeight = FontWeight.SemiBold
                                            )
                                            Spacer(Modifier.height(2.dp))
                                            Text(
                                                text = "已缓存 ${fc.cachedCount}/${state.favorites.count { it.source != "local" }} 首 (${formatBytes(fc.totalBytes)})",
                                                style = MaterialTheme.typography.bodySmall,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant
                                            )
                                            if (fc.isSyncing && fc.syncingTotal > 0) {
                                                Spacer(Modifier.height(2.dp))
                                                Text(
                                                    text = "正在缓存 (${fc.syncingDone}/${fc.syncingTotal})：${fc.syncingTrackName.orEmpty()}",
                                                    style = MaterialTheme.typography.labelSmall,
                                                    color = MaterialTheme.colorScheme.primary,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis
                                                )
                                            }
                                        }
                                        Spacer(Modifier.width(8.dp))
                                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                            LiquidGlassButton(
                                                onClick = { vm.syncFavoritesCacheNow() },
                                                enabled = !fc.isSyncing,
                                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 7.dp)
                                            ) {
                                                Text(if (fc.isSyncing) "缓存中" else "同步缓存")
                                            }
                                            LiquidGlassButton(
                                                onClick = { vm.playTracks(filteredFavorites, 0) },
                                                accent = true,
                                                contentPadding = PaddingValues(horizontal = 14.dp, vertical = 7.dp)
                                            ) {
                                                Icon(Icons.Rounded.PlayArrow, null, modifier = Modifier.size(18.dp))
                                                Spacer(Modifier.width(4.dp))
                                                Text("播放全部")
                                            }
                                        }
                                    }
                                    if (fc.isSyncing && fc.syncingTotal > 0) {
                                        val frac = (fc.syncingDone.toFloat() / fc.syncingTotal.toFloat()).coerceIn(0f, 1f)
                                        Spacer(Modifier.height(4.dp))
                                        LiquidGlassProgressBar(
                                            progress = frac,
                                            modifier = Modifier.fillMaxWidth()
                                        )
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
                            } else null
                        )
                    } else {
                        LazyColumn(
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(
                                start = 16.dp,
                                top = contentTopPad + 2.dp,
                                end = 16.dp,
                                bottom = bottomPad + 16.dp
                            ),
                            verticalArrangement = Arrangement.spacedBy(10.dp)
                        ) {
                            item(key = "playlists_header") {
                                val pinnedCount = filteredPlaylists.count { it.pinned }
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 4.dp, vertical = 2.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    Text(
                                        text = "我的歌单 (${filteredPlaylists.size})",
                                        style = MaterialTheme.typography.titleSmall,
                                        fontWeight = FontWeight.Bold
                                    )
                                    if (pinnedCount > 0) {
                                        Text(
                                            text = "已置顶 $pinnedCount 个",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.primary
                                        )
                                    }
                                }
                            }
                            items(filteredPlaylists, key = { it.id }) { pl ->
                                val highlightState = rememberInteractiveHighlightState()
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .interactiveHighlight(
                                            state = highlightState,
                                            shape = playlistCardShape,
                                            enableJelly = false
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
                                            }
                                        )
                                        .padding(horizontal = 12.dp, vertical = 10.dp),
                                    verticalAlignment = Alignment.CenterVertically
                                ) {
                                    CoverArtwork(
                                        url = pl.coverUrl
                                            ?: pl.tracks.firstOrNull { !it.coverUrl.isNullOrBlank() }?.coverUrl,
                                        size = 52.dp,
                                        cornerRadius = GlassGeneratedTokens.Radii.sm
                                    )
                                    Spacer(Modifier.width(12.dp))
                                    Column(modifier = Modifier.weight(1f)) {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(5.dp)
                                        ) {
                                            if (pl.pinned) {
                                                Icon(
                                                    imageVector = Icons.Rounded.PushPin,
                                                    contentDescription = "快捷歌单",
                                                    tint = MaterialTheme.colorScheme.primary,
                                                    modifier = Modifier.size(14.dp)
                                                )
                                            }
                                            Text(
                                                text = pl.name,
                                                style = MaterialTheme.typography.bodyLarge,
                                                fontWeight = FontWeight.SemiBold,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis
                                            )
                                        }
                                        Spacer(Modifier.height(2.dp))
                                        Text(
                                            text = "${pl.tracks.size} 首歌曲",
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant
                                        )
                                    }
                                    LiquidGlassIconButton(
                                        onClick = { vm.togglePlaylistPinned(pl) },
                                        icon = if (pl.pinned) Icons.Rounded.PushPin else Icons.Outlined.PushPin,
                                        contentDescription = if (pl.pinned) "从快捷歌单移除" else "添加到快捷歌单",
                                        highlighted = pl.pinned,
                                        tint = if (pl.pinned) {
                                            MaterialTheme.colorScheme.primary
                                        } else {
                                            MaterialTheme.colorScheme.onSurfaceVariant
                                        },
                                        size = 36.dp,
                                        iconSize = 18.dp
                                    )
                                    Spacer(Modifier.width(4.dp))
                                    LiquidGlassIconButton(
                                        onClick = { vm.deletePlaylist(pl.id) },
                                        icon = Icons.Rounded.Delete,
                                        contentDescription = "删除歌单",
                                        size = 36.dp,
                                        iconSize = 18.dp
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
                            topPadding = contentTopPad
                        )
                    } else {
                        LazyColumn(
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(top = contentTopPad, bottom = bottomPad + 16.dp)
                        ) {
                            item {
                                GlassCard(
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                                    contentPadding = PaddingValues(14.dp)
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                text = "播放记录概览",
                                                style = MaterialTheme.typography.titleSmall,
                                                fontWeight = FontWeight.SemiBold
                                            )
                                            Spacer(Modifier.height(2.dp))
                                            Text(
                                                text = "排行 ${filteredPlayStats.size} 首 · 最近播放 ${filteredHistory.size} 首",
                                                style = MaterialTheme.typography.bodySmall,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant
                                            )
                                        }
                                        if (filteredHistory.isNotEmpty()) {
                                            LiquidGlassButton(
                                                onClick = { vm.playTracks(filteredHistory, 0) },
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
                            }
                            if (filteredPlayStats.isNotEmpty()) {
                                item {
                                    Text(
                                        text = "听歌排行 TOP (${filteredPlayStats.size})",
                                        style = MaterialTheme.typography.titleSmall,
                                        fontWeight = FontWeight.Bold,
                                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 10.dp)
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
                                if (filteredHistory.isNotEmpty()) {
                                    item {
                                        LiquidGlassDivider(
                                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp)
                                        )
                                    }
                                }
                            }
                            item {
                                Text(
                                    text = "最近播放 (${filteredHistory.size})",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier.padding(horizontal = 20.dp, vertical = 10.dp)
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
                            } else null
                        )
                    } else {
                        LazyColumn(
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(top = contentTopPad, bottom = bottomPad + 16.dp)
                        ) {
                            item {
                                GlassCard(
                                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp),
                                    contentPadding = PaddingValues(14.dp)
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                text = "本地与离线曲库",
                                                style = MaterialTheme.typography.titleSmall,
                                                fontWeight = FontWeight.SemiBold
                                            )
                                            Spacer(Modifier.height(2.dp))
                                            Text(
                                                text = "已下载 ${filteredDownloads.size} 首 · 本地音乐 ${filteredLocalTracks.size} 首",
                                                style = MaterialTheme.typography.bodySmall,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant
                                            )
                                        }
                                        LiquidGlassButton(
                                            onClick = { vm.scanLocalAudio() },
                                            contentPadding = PaddingValues(horizontal = 12.dp, vertical = 7.dp)
                                        ) {
                                            Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                                            Spacer(Modifier.width(4.dp))
                                            Text("扫描本地")
                                        }
                                    }
                                }
                            }
                            if (filteredDownloads.isNotEmpty()) {
                                item {
                                    Text(
                                        text = "已下载歌曲 (${filteredDownloads.size})",
                                        style = MaterialTheme.typography.titleSmall,
                                        fontWeight = FontWeight.Bold,
                                        modifier = Modifier.padding(horizontal = 20.dp, vertical = 10.dp)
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
                                item {
                                    LiquidGlassDivider(
                                        modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp)
                                    )
                                }
                            }
                            item {
                                Text(
                                    text = "设备本地音乐 (${filteredLocalTracks.size})",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier.padding(horizontal = 20.dp, vertical = 10.dp)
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
                        }
                    }
                }
            }
            }
        }

        LiquidGlassFloatingTopBar(
            title = "音乐库",
            backdrop = libraryBackdrop,
            modifier = Modifier
                .align(Alignment.TopCenter)
                .onSizeChanged { headerHeightPx = it.height },
            trailing = {
                if (selectedSubTab == 1) {
                    LiquidGlassButton(
                        onClick = { showNewPlaylistDialog = true },
                        accent = true,
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 7.dp)
                    ) {
                        Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("新建歌单")
                    }
                } else if (selectedSubTab == 3) {
                    LiquidGlassButton(
                        onClick = { vm.scanLocalAudio() },
                        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 7.dp)
                    ) {
                        Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(4.dp))
                        Text("扫描本地")
                    }
                }
            },
            bottomContent = {
                LiquidGlassSegmentedControl(
                    items = subTabItems,
                    selected = selectedSubTab,
                    onSelect = { vm.setLibrarySubTab(it) },
                    height = 36.dp,
                    modifier = Modifier.padding(horizontal = 16.dp)
                )
            }
        )

        GlassCollapsibleSearchBar(
            query = libraryQuery,
            onQueryChange = { libraryQuery = it },
            state = searchCapsuleState,
            placeholder = "在音乐库中搜索歌名、歌手或歌单…",
            collapsedAlignment = Alignment.CenterEnd,
            backdrop = libraryBackdrop,
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .padding(horizontal = 16.dp)
                .padding(bottom = bottomPad + 10.dp)
        )
    }

    if (showNewPlaylistDialog) {
        LiquidGlassBottomSheet(onDismissRequest = { showNewPlaylistDialog = false }) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 20.dp, vertical = 12.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                Text(
                    text = "新建歌单",
                    fontSize = GlassGeneratedTokens.Typography.fs17,
                    fontWeight = FontWeight.Bold,
                    color = colors.textPrimary
                )
                LiquidGlassTextField(
                    value = newPlaylistName,
                    onValueChange = { newPlaylistName = it },
                    placeholder = "输入歌单名称",
                    singleLine = true
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)
                ) {
                    LiquidGlassButton(onClick = { showNewPlaylistDialog = false }) {
                        Text("取消")
                    }
                    LiquidGlassButton(
                        onClick = {
                            if (newPlaylistName.isNotBlank()) {
                                vm.createPlaylist(newPlaylistName.trim())
                                newPlaylistName = ""
                                showNewPlaylistDialog = false
                            }
                        },
                        enabled = newPlaylistName.isNotBlank(),
                        accent = true
                    ) {
                        Text("创建")
                    }
                }
                Spacer(Modifier.height(8.dp))
            }
        }
    }
}
