package com.aria.music.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.PlaylistAdd
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.MoreVert
import androidx.compose.material.icons.rounded.MusicNote
import androidx.compose.material.icons.rounded.OfflinePin
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.PushPin
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import coil.compose.AsyncImage
import coil.request.ImageRequest
import com.aria.music.data.formatDurationMs
import com.aria.music.data.sourceLabel
import com.aria.music.data.trackKey
import com.aria.music.lx.LxInitResult
import com.aria.music.ui.PlaybackProgress
import com.aria.music.ui.SourceCandidateInfo
import com.aria.music.ui.liquidglass.LayerBackdrop
import com.aria.music.ui.liquidglass.LocalLiquidBackdrop
import com.aria.music.ui.liquidglass.interactiveHighlight
import com.aria.music.ui.liquidglass.liquidGlass
import com.aria.music.ui.liquidglass.liquidGlassSurface
import com.aria.music.ui.liquidglass.rememberInteractiveHighlightState
import com.aria.music.ui.theme.LocalAriaDarkTheme
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.ui.semantics.Role
import com.glassdesign.components.ButtonVariant
import com.glassdesign.components.GlassButton
import com.glassdesign.components.GlassChip
import com.glassdesign.components.GlassDivider
import com.glassdesign.components.GlassField
import com.glassdesign.components.GlassIconButton
import com.glassdesign.components.GlassSearchField
import com.glassdesign.components.GlassSheet
import com.glassdesign.components.GlassSlider
import com.glassdesign.components.IconButtonVariant
import com.glassdesign.glass.SurfaceKind
import com.glassdesign.glass.glassCapsuleShape
import com.glassdesign.glass.glassEffectPrimitive
import com.glassdesign.glass.glassShape
import com.glassdesign.theme.GlassTheme
import com.glassdesign.tokens.GlassGeneratedTokens
import kotlinx.coroutines.flow.StateFlow
import uniffi.aria_uniffi.FfiLxSourceMeta
import uniffi.aria_uniffi.FfiTrack
import uniffi.aria_uniffi.FfiUserPlaylist

private fun optimizeThumbnailUrl(url: String, targetPx: Int): String {
    if (targetPx > 450 || !url.startsWith("http")) return url
    val bucket = if (targetPx <= 200) 180 else 320
    if (url.contains("music.126.net") && !url.contains("param=")) {
        val sep = if (url.contains('?')) '&' else '?'
        return "$url${sep}param=${bucket}y${bucket}"
    }
    if (url.contains("y.gtimg.cn/music/photo_new/T002R")) {
        val qqSize = if (targetPx <= 200) "150x150" else "300x300"
        return url.replace(Regex("T002R\\d+x\\d+M000"), "T002R${qqSize}M000")
    }
    return url
}

@Composable
fun CoverArtwork(
    url: String?,
    size: Dp,
    cornerRadius: Dp = 10.dp,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val sizePx = with(LocalDensity.current) { size.roundToPx().coerceAtLeast(48) }
    val shape = glassShape(cornerRadius)
    if (url.isNullOrBlank()) {
        Box(
            modifier = modifier
                .size(size)
                .clip(shape)
                .background(MaterialTheme.colorScheme.surfaceVariant),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = Icons.Rounded.MusicNote,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.55f),
                modifier = Modifier.size(size * 0.42f)
            )
        }
    } else {
        val request = remember(url, sizePx) {
            val optimized = optimizeThumbnailUrl(url, sizePx)
            ImageRequest.Builder(context)
                .data(optimized)
                .size(sizePx)
                .allowRgb565(true)
                .crossfade(false)
                .build()
        }
        AsyncImage(
            model = request,
            contentDescription = null,
            contentScale = ContentScale.Crop,
            modifier = modifier
                .size(size)
                .clip(shape)
                .background(MaterialTheme.colorScheme.surfaceVariant)
        )
    }
}

@Composable
fun TrackListItem(
    track: FfiTrack,
    index: Int? = null,
    isCurrent: Boolean = false,
    isFavorite: Boolean = false,
    isCached: Boolean = false,
    isUnrecognized: Boolean = false,
    onPlay: () -> Unit,
    onToggleFavorite: () -> Unit,
    onEnqueueNext: () -> Unit,
    onAddToPlaylist: () -> Unit,
    onFindFallback: (() -> Unit)? = null,
    onDownload: (() -> Unit)? = null,
    onRemoveFromPlaylist: (() -> Unit)? = null
) {
    var showActions by remember { mutableStateOf(false) }
    val colors = GlassTheme.colors
    val rowShape = glassShape(GlassGeneratedTokens.Radii.md)
    val badgeShape = glassShape(GlassGeneratedTokens.Radii.xs)
    val rowHighlight = rememberInteractiveHighlightState()
    val activeRowModifier = if (isCurrent) {
        Modifier
            .padding(horizontal = 12.dp, vertical = 2.dp)
            .background(colors.accentSoft, rowShape)
    } else {
        Modifier.padding(horizontal = 12.dp, vertical = 1.dp)
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .then(activeRowModifier)
            .interactiveHighlight(
                state = rowHighlight,
                shape = rowShape,
                highlightColor = if (isCurrent) colors.accent else Color.Unspecified,
                enableJelly = false
            )
            .clip(rowShape)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = onPlay
            )
            .padding(horizontal = 10.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (index != null) {
            Text(
                text = "${index + 1}",
                fontSize = GlassGeneratedTokens.Typography.fs12,
                fontWeight = if (isCurrent) FontWeight.Bold else FontWeight.Medium,
                color = if (isCurrent) colors.accent else colors.textTertiary,
                modifier = Modifier.width(26.dp)
            )
        }
        CoverArtwork(url = track.coverUrl, size = 48.dp, cornerRadius = GlassGeneratedTokens.Radii.sm)
        Spacer(Modifier.width(12.dp))
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = track.name,
                    fontSize = GlassGeneratedTokens.Typography.fs15,
                    fontWeight = if (isCurrent) FontWeight.SemiBold else FontWeight.Medium,
                    color = if (isCurrent) colors.accent else colors.textPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f, fill = false)
                )
                Spacer(Modifier.width(6.dp))
                PlatformBadge(source = track.source, showLabel = false, branded = true)
                if (isCached) {
                    Spacer(Modifier.width(4.dp))
                    Icon(
                        imageVector = Icons.Rounded.OfflinePin,
                        contentDescription = "已缓存",
                        tint = colors.accent,
                        modifier = Modifier.size(14.dp)
                    )
                }
                if (isUnrecognized) {
                    Spacer(Modifier.width(4.dp))
                    Text(
                        text = "无法识别",
                        fontSize = GlassGeneratedTokens.Typography.fs11,
                        color = colors.danger,
                        modifier = Modifier
                            .background(color = colors.danger.copy(alpha = 0.14f), shape = badgeShape)
                            .padding(horizontal = 6.dp, vertical = 1.dp)
                    )
                }
            }
            val subtitle = remember(track.artist, track.album, track.durationMs) {
                buildString {
                    append(track.artist)
                    if (track.album.isNotBlank()) append(" · ${track.album}")
                    if (track.durationMs > 0UL) append(" · ${formatDurationMs(track.durationMs.toLong())}")
                }
            }
            Text(
                text = subtitle,
                fontSize = GlassGeneratedTokens.Typography.fs12,
                color = colors.textSecondary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
        Box(
            modifier = Modifier
                .size(40.dp)
                .clip(CircleShape)
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    role = Role.Button,
                    onClick = onToggleFavorite
                ),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = if (isFavorite) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                contentDescription = "收藏",
                tint = if (isFavorite) Color(0xFFFF375F) else colors.textTertiary,
                modifier = Modifier.size(20.dp)
            )
        }
        Box(
            modifier = Modifier
                .size(36.dp)
                .clip(CircleShape)
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    role = Role.Button,
                    onClick = { showActions = true }
                ),
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = Icons.Rounded.MoreVert,
                contentDescription = "更多",
                tint = colors.textTertiary,
                modifier = Modifier.size(20.dp)
            )
        }
    }

    GlassSheet(
        open = showActions,
        title = track.name,
        description = "${track.artist} · ${sourceLabel(track.source)}",
        onDismiss = { showActions = false },
    ) {
        val headerShape = glassShape(GlassGeneratedTokens.Radii.md)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(headerShape)
                .background(colors.surfaceWell, headerShape)
                .padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CoverArtwork(url = track.coverUrl, size = 48.dp, cornerRadius = GlassGeneratedTokens.Radii.sm)
            Spacer(Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(
                    track.name,
                    fontSize = GlassGeneratedTokens.Typography.fs15,
                    fontWeight = FontWeight.SemiBold,
                    color = colors.textPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    PlatformBadge(source = track.source, showLabel = true, branded = true)
                    Text(
                        track.artist,
                        fontSize = GlassGeneratedTokens.Typography.fs12,
                        color = colors.textSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        SheetActionRow(
            icon = Icons.AutoMirrored.Rounded.QueueMusic,
            label = "下一首播放",
            onClick = { showActions = false; onEnqueueNext() },
        )
        SheetActionRow(
            icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
            label = "添加到歌单",
            onClick = { showActions = false; onAddToPlaylist() },
        )
        if (onFindFallback != null && track.source != "local") {
            SheetActionRow(
                icon = Icons.Rounded.SwapHoriz,
                label = "跨源换源匹配",
                onClick = { showActions = false; onFindFallback() },
            )
        }
        if (onDownload != null && track.source != "local") {
            SheetActionRow(
                icon = Icons.Rounded.Download,
                label = "下载到本地",
                onClick = { showActions = false; onDownload() },
            )
        }
        if (onRemoveFromPlaylist != null) {
            SheetActionRow(
                icon = Icons.Rounded.DeleteOutline,
                label = "从当前歌单移除",
                tint = colors.danger,
                onClick = { showActions = false; onRemoveFromPlaylist() },
            )
        }
    }
}

@Composable
private fun SheetActionRow(
    icon: ImageVector,
    label: String,
    tint: Color = MaterialTheme.colorScheme.onSurface,
    onClick: () -> Unit
) {
    val actionShape = glassShape(GlassGeneratedTokens.Radii.sm)
    val actionHighlight = rememberInteractiveHighlightState()
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .interactiveHighlight(
                state = actionHighlight,
                shape = actionShape,
                enableJelly = false
            )
            .clip(actionShape)
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(imageVector = icon, contentDescription = null, tint = tint, modifier = Modifier.size(21.dp))
        Spacer(Modifier.width(14.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.bodyLarge,
            fontWeight = FontWeight.Medium,
            color = tint
        )
    }
}

@Composable
fun MiniPlayerBar(
    track: FfiTrack,
    isPlaying: Boolean,
    isLoading: Boolean,
    progressFlow: StateFlow<PlaybackProgress>,
    backdrop: LayerBackdrop? = null,
    onClick: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
    onOpenQueue: () -> Unit,
    onDragStart: (() -> Unit)? = null,
    onDragDelta: ((Float) -> Unit)? = null,
    onDragEnd: ((velocityPxPerSec: Float) -> Unit)? = null
) {
    val activeBackdrop = backdrop ?: LocalLiquidBackdrop.current
    val colors = GlassTheme.colors
    val isDark = colors.isDark
    val currentOnClick by rememberUpdatedState(onClick)
    val currentOnDragStart by rememberUpdatedState(onDragStart)
    val currentOnDragDelta by rememberUpdatedState(onDragDelta)
    val currentOnDragEnd by rememberUpdatedState(onDragEnd)
    val swipeUpThresholdPx = with(LocalDensity.current) { 26.dp.toPx() }
    val pillShape = glassShape(GlassGeneratedTokens.Radii.xl)
    val barHighlight = rememberInteractiveHighlightState()

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .pointerInput(swipeUpThresholdPx) {
                var totalDragY = 0f
                var triggered = false
                var dragEngaged = false
                val velocityTracker = androidx.compose.ui.input.pointer.util.VelocityTracker()
                detectVerticalDragGestures(
                    onDragStart = {
                        totalDragY = 0f
                        triggered = false
                        dragEngaged = false
                        velocityTracker.resetTracking()
                    },
                    onDragEnd = {
                        if (dragEngaged) {
                            val vy = velocityTracker.calculateVelocity().y
                            currentOnDragEnd?.invoke(vy)
                        }
                        totalDragY = 0f
                        triggered = false
                        dragEngaged = false
                    },
                    onDragCancel = {
                        if (dragEngaged) {
                            currentOnDragEnd?.invoke(0f)
                        }
                        totalDragY = 0f
                        triggered = false
                        dragEngaged = false
                    }
                ) { change, dragAmount ->
                    totalDragY += dragAmount
                    val deltaCb = currentOnDragDelta
                    if (deltaCb != null) {
                        if (!dragEngaged && totalDragY < -6f) {
                            dragEngaged = true
                            currentOnDragStart?.invoke()
                        }
                        if (dragEngaged) {
                            change.consume()
                            velocityTracker.addPosition(change.uptimeMillis, change.position)
                            deltaCb(dragAmount)
                        }
                    } else if (!triggered && totalDragY <= -swipeUpThresholdPx) {
                        triggered = true
                        currentOnClick()
                    }
                }
            }
            .glassEffectPrimitive(
                kind = SurfaceKind.Dock,
                shape = pillShape,
                interactive = false,
            )
            .interactiveHighlight(
                state = barHighlight,
                shape = pillShape,
                enableJelly = false
            )
            .clip(pillShape)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onClick = { currentOnClick() }
            )
    ) {
        Column(modifier = Modifier.fillMaxWidth()) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 5.dp),
                contentAlignment = Alignment.Center
            ) {
                Box(
                    modifier = Modifier
                        .width(34.dp)
                        .height(3.dp)
                        .clip(CircleShape)
                        .background(colors.textGlass3.copy(alpha = 0.45f))
                )
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 12.dp, end = 10.dp, top = 4.dp, bottom = 7.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                CoverArtwork(url = track.coverUrl, size = 44.dp, cornerRadius = GlassGeneratedTokens.Radii.sm)
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(1.dp)) {
                    Text(
                        text = track.name,
                        fontSize = GlassGeneratedTokens.Typography.fs15,
                        fontWeight = FontWeight.SemiBold,
                        color = colors.textGlass1,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        text = track.artist,
                        fontSize = GlassGeneratedTokens.Typography.fs12,
                        color = colors.textGlass3,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                Spacer(Modifier.width(4.dp))
                if (isLoading) {
                    Box(
                        modifier = Modifier.size(38.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.dp)
                    }
                } else {
                    GlassIconButton(
                        icon = if (isPlaying) GlassGeneratedTokens.IconKey.PAUSE else GlassGeneratedTokens.IconKey.PLAY,
                        label = "播放/暂停",
                        variant = if (isPlaying) IconButtonVariant.Tonal else IconButtonVariant.Default,
                        size = 36.dp,
                        onClick = onTogglePlay,
                    )
                }
                Spacer(Modifier.width(2.dp))
                GlassIconButton(
                    icon = GlassGeneratedTokens.MediaIconKey.SKIP_FORWARD,
                    label = "下一首",
                    variant = IconButtonVariant.Plain,
                    size = 34.dp,
                    onClick = onNext,
                )
                GlassIconButton(
                    icon = GlassGeneratedTokens.MediaIconKey.LIST_MUSIC,
                    label = "播放队列",
                    variant = IconButtonVariant.Plain,
                    size = 34.dp,
                    onClick = onOpenQueue,
                )
            }
            MiniPlaybackProgressBar(progressFlow = progressFlow)
        }
    }
}

@Composable
private fun MiniPlaybackProgressBar(progressFlow: StateFlow<PlaybackProgress>) {
    val prog by progressFlow.collectAsState()
    val fraction = if (prog.durationMs > 0L) {
        (prog.currentMs.toFloat() / prog.durationMs.toFloat()).coerceIn(0f, 1f)
    } else 0f
    val accent = MaterialTheme.colorScheme.primary
    val isDark = LocalAriaDarkTheme.current
    val trackColor = if (isDark) Color.White.copy(alpha = 0.13f) else Color(0xFF0F172A).copy(alpha = 0.08f)
    val highlightEnd = lerp(accent, Color.White, if (isDark) 0.34f else 0.22f)

    Canvas(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp)
            .padding(bottom = 3.dp)
            .height(6.dp)
    ) {
        val w = size.width
        val h = size.height
        if (w <= 0f || h <= 0f) return@Canvas
        val barH = 2.6.dp.toPx()
        val barTop = (h - barH) * 0.5f
        val corner = CornerRadius(barH * 0.5f, barH * 0.5f)

        drawRoundRect(
            color = trackColor,
            topLeft = Offset(0f, barTop),
            size = Size(w, barH),
            cornerRadius = corner
        )

        val activeW = (w * fraction).coerceIn(0f, w)
        if (activeW > 0.5f) {
            val glowH = barH * 2.2f
            val glowTop = (h - glowH) * 0.5f
            drawRoundRect(
                brush = Brush.horizontalGradient(
                    colors = listOf(
                        accent.copy(alpha = 0.14f),
                        accent.copy(alpha = 0.32f),
                        highlightEnd.copy(alpha = 0.42f)
                    ),
                    startX = 0f,
                    endX = activeW
                ),
                topLeft = Offset(0f, glowTop),
                size = Size(activeW, glowH),
                cornerRadius = CornerRadius(glowH * 0.5f, glowH * 0.5f)
            )
            drawRoundRect(
                brush = Brush.horizontalGradient(
                    colors = listOf(accent.copy(alpha = 0.72f), accent, highlightEnd),
                    startX = 0f,
                    endX = activeW
                ),
                topLeft = Offset(0f, barTop),
                size = Size(activeW, barH),
                cornerRadius = corner
            )
        }
    }
}

@Composable
fun PlaylistPickerSheet(
    track: FfiTrack,
    playlists: List<FfiUserPlaylist>,
    onDismiss: () -> Unit,
    onCreateAndAdd: (String) -> Unit,
    onSelectPlaylist: (String) -> Unit
) {
    val colors = GlassTheme.colors
    var newName by remember { mutableStateOf("") }
    GlassSheet(
        open = true,
        title = "添加到歌单",
        onDismiss = onDismiss,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            GlassField(
                value = newName,
                onValueChange = { newName = it },
                placeholder = "新建歌单名称…",
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
            GlassButton(
                label = "新建",
                icon = GlassGeneratedTokens.IconKey.PLUS,
                variant = ButtonVariant.Primary,
                disabled = newName.isBlank(),
                onClick = {
                    if (newName.isNotBlank()) {
                        onCreateAndAdd(newName.trim())
                        onDismiss()
                    }
                },
            )
        }
        val orderedPlaylists = remember(playlists) { playlists.sortedBy { !it.pinned } }
        val itemShape = glassShape(GlassGeneratedTokens.Radii.sm)
        LazyColumn(
            modifier = Modifier.height(240.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            itemsIndexed(orderedPlaylists) { _, pl ->
                val itemHighlight = rememberInteractiveHighlightState()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(itemShape)
                        .background(colors.surfaceWell, itemShape)
                        .interactiveHighlight(state = itemHighlight, shape = itemShape, enableJelly = false)
                        .clickable { onSelectPlaylist(pl.id) }
                        .padding(horizontal = 14.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        modifier = Modifier.weight(1f),
                    ) {
                        if (pl.pinned) {
                            Icon(
                                imageVector = Icons.Rounded.PushPin,
                                contentDescription = "快捷歌单",
                                tint = colors.accent,
                                modifier = Modifier.size(14.dp),
                            )
                        }
                        Text(pl.name, fontSize = GlassGeneratedTokens.Typography.fs15, fontWeight = FontWeight.Medium, color = colors.textPrimary)
                    }
                    Text("${pl.tracks.size} 首", fontSize = GlassGeneratedTokens.Typography.fs12, color = colors.textSecondary)
                }
            }
        }
    }
}

@Composable
fun FallbackPickerSheet(
    track: FfiTrack,
    candidates: List<FfiTrack>,
    isLoading: Boolean,
    onDismiss: () -> Unit,
    onPick: (FfiTrack) -> Unit
) {
    val colors = GlassTheme.colors
    GlassSheet(
        open = true,
        title = "跨源换源匹配",
        description = "原曲：${track.name} - ${track.artist} [${sourceLabel(track.source)}]",
        onDismiss = onDismiss,
    ) {
        when {
            isLoading -> Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(180.dp),
                contentAlignment = Alignment.Center,
            ) { CircularProgressIndicator(color = colors.accent) }

            candidates.isEmpty() -> Text(
                "未找到高匹配度的替代音源",
                color = colors.textSecondary,
                modifier = Modifier.padding(vertical = 24.dp),
            )

            else -> {
                val itemShape = glassShape(GlassGeneratedTokens.Radii.sm)
                LazyColumn(
                    modifier = Modifier.height(280.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    itemsIndexed(candidates) { _, cand ->
                        val itemHighlight = rememberInteractiveHighlightState()
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(itemShape)
                                .background(colors.surfaceWell, itemShape)
                                .interactiveHighlight(state = itemHighlight, shape = itemShape, enableJelly = false)
                                .clickable { onPick(cand) }
                                .padding(horizontal = 12.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            CoverArtwork(url = cand.coverUrl, size = 40.dp, cornerRadius = GlassGeneratedTokens.Radii.xs)
                            Spacer(Modifier.width(10.dp))
                            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                Text(cand.name, color = colors.textPrimary, maxLines = 1, overflow = TextOverflow.Ellipsis, fontWeight = FontWeight.Medium)
                                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                    PlatformBadge(source = cand.source, showLabel = true, branded = true)
                                    Text(
                                        cand.artist,
                                        fontSize = GlassGeneratedTokens.Typography.fs12,
                                        color = colors.textSecondary,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                            }
                            Spacer(Modifier.width(8.dp))
                            GlassButton(
                                label = "替换播放",
                                variant = ButtonVariant.Primary,
                                onClick = { onPick(cand) },
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun QueueSheet(
    queue: List<FfiTrack>,
    currentIndex: Int?,
    onDismiss: () -> Unit,
    onSelectIndex: (Int) -> Unit
) {
    val colors = GlassTheme.colors
    val itemShape = glassShape(GlassGeneratedTokens.Radii.sm)
    GlassSheet(
        open = true,
        title = "播放队列 (${queue.size})",
        onDismiss = onDismiss,
    ) {
        LazyColumn(
            modifier = Modifier.height(320.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            itemsIndexed(queue, key = { idx, t -> "${t.trackKey()}_$idx" }) { idx, track ->
                val active = idx == currentIndex
                val itemHighlight = rememberInteractiveHighlightState()
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(itemShape)
                        .background(if (active) colors.accentSoft else colors.surfaceWell, itemShape)
                        .interactiveHighlight(
                            state = itemHighlight,
                            shape = itemShape,
                            highlightColor = if (active) colors.accent else Color.Unspecified,
                            enableJelly = false,
                        )
                        .clickable {
                            onSelectIndex(idx)
                            onDismiss()
                        }
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    CoverArtwork(url = track.coverUrl, size = 40.dp, cornerRadius = GlassGeneratedTokens.Radii.xs)
                    Spacer(Modifier.width(10.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            track.name,
                            color = if (active) colors.accent else colors.textPrimary,
                            fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            track.artist,
                            fontSize = GlassGeneratedTokens.Typography.fs12,
                            color = colors.textSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    Spacer(Modifier.width(8.dp))
                    PlatformBadge(source = track.source, showLabel = true, branded = active)
                }
            }
        }
    }
}

private val EQ_FREQS = listOf("32", "64", "125", "250", "500", "1K", "2K", "4K", "8K", "16K")
private val EQ_PRESETS = listOf(
    "flat" to listOf(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    "pop" to listOf(-1.0, 2.0, 4.0, 4.0, 2.0, 0.0, -1.0, -1.0, 1.0, 2.0),
    "rock" to listOf(4.0, 3.0, 2.0, 0.0, -1.0, -1.0, 1.0, 3.0, 4.0, 4.0),
    "bass" to listOf(6.0, 5.0, 4.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    "vocal" to listOf(-2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 3.0, 1.0, 0.0, -1.0)
)

@Composable
fun EqualizerSheet(
    currentPreset: String,
    currentBands: List<Double>,
    onDismiss: () -> Unit,
    onPreview: (List<Double>) -> Unit,
    onApply: (String, List<Double>) -> Unit
) {
    val colors = GlassTheme.colors
    var bands by remember(currentBands) {
        mutableStateOf(if (currentBands.size == 10) currentBands else List(10) { 0.0 })
    }
    var preset by remember(currentPreset) { mutableStateOf(currentPreset) }

    GlassSheet(
        open = true,
        title = "10 段均衡器",
        onDismiss = onDismiss,
        footer = {
            GlassButton(
                label = "重置",
                onClick = {
                    val flat = List(10) { 0.0 }
                    preset = "flat"
                    bands = flat
                    onApply("flat", flat)
                },
            )
            GlassButton(
                label = "完成",
                variant = ButtonVariant.Primary,
                onClick = onDismiss,
            )
        },
    ) {
        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            items(EQ_PRESETS.size) { idx ->
                val (name, values) = EQ_PRESETS[idx]
                GlassChip(
                    label = name.uppercase(),
                    selected = preset == name,
                    onClick = {
                        preset = name
                        bands = values
                        onApply(name, values)
                    },
                )
            }
        }
        LazyColumn(
            modifier = Modifier.height(260.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            itemsIndexed(EQ_FREQS) { idx, freq ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(freq, modifier = Modifier.width(42.dp), fontSize = GlassGeneratedTokens.Typography.fs12, color = colors.textSecondary)
                    GlassSlider(
                        value = bands[idx],
                        onValueChange = { v ->
                            val next = bands.toMutableList()
                            next[idx] = v
                            bands = next
                            preset = "custom"
                            onPreview(next)
                            onApply("custom", next)
                        },
                        min = -12.0,
                        max = 12.0,
                        step = 0.5,
                        modifier = Modifier.weight(1f),
                    )
                    Spacer(Modifier.width(8.dp))
                    Text(
                        "%+.1f".format(bands[idx]),
                        modifier = Modifier.width(42.dp),
                        fontSize = GlassGeneratedTokens.Typography.fs11,
                        color = colors.textSecondary,
                    )
                }
            }
        }
    }
}

private val SOURCE_SHEET_QUALITIES = listOf(
    "128k" to "128k",
    "320k" to "320k",
    "flac" to "FLAC",
    "flac24bit" to "Hi-Res"
)

@Composable
fun TrackSourceSheet(
    track: FfiTrack,
    activeSourceLabel: String?,
    activeQuality: String?,
    activeLxSourceId: String?,
    activeLxSourceName: String?,
    fromFavoriteCache: Boolean,
    preferredQuality: String,
    lxSources: List<FfiLxSourceMeta>,
    lxInitResults: Map<String, LxInitResult>,
    activeLxIds: List<String>,
    candidates: List<SourceCandidateInfo>,
    isLoadingCandidates: Boolean,
    filteredUnrecognizedCount: Int,
    searchQuery: String,
    onSearchQueryChange: (String) -> Unit,
    onSearchSubmit: () -> Unit,
    onSelectQuality: (String) -> Unit,
    onSelectLxSource: (String?) -> Unit,
    onSelectCandidate: (FfiTrack) -> Unit,
    onDismiss: () -> Unit
) {
    val colors = GlassTheme.colors
    GlassSheet(
        open = true,
        title = "播放音源与换源调整",
        onDismiss = onDismiss,
    ) {
        val headerShape = glassShape(GlassGeneratedTokens.Radii.md)
        val itemShape = glassShape(GlassGeneratedTokens.Radii.sm)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(headerShape)
                .background(colors.surfaceWell, headerShape)
                .padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            CoverArtwork(url = track.coverUrl, size = 46.dp, cornerRadius = GlassGeneratedTokens.Radii.sm)
            Spacer(Modifier.width(12.dp))
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(
                    text = "${track.name} - ${track.artist}",
                    fontSize = GlassGeneratedTokens.Typography.fs13,
                    fontWeight = FontWeight.SemiBold,
                    color = colors.textPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    PlatformBadge(source = track.source, showLabel = true, branded = true, labelOverride = activeSourceLabel)
                    val extra = buildList {
                        if (!activeQuality.isNullOrBlank()) add(activeQuality)
                        if (!activeLxSourceName.isNullOrBlank()) add(activeLxSourceName)
                        if (fromFavoriteCache) add("已缓存")
                    }.joinToString(" · ")
                    if (extra.isNotBlank()) {
                        Text(
                            text = extra,
                            fontSize = GlassGeneratedTokens.Typography.fs11,
                            color = colors.textSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                }
            }
        }

        if (track.source != "local") {
            Text("音质切换", fontSize = GlassGeneratedTokens.Typography.fs12, fontWeight = FontWeight.SemiBold, color = colors.textPrimary)
            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                items(SOURCE_SHEET_QUALITIES) { (qCode, qLabel) ->
                    GlassChip(
                        label = qLabel,
                        selected = preferredQuality.equals(qCode, ignoreCase = true),
                        onClick = { onSelectQuality(qCode) },
                    )
                }
            }

            val readyLxSources = activeLxIds.mapNotNull { id ->
                val meta = lxSources.firstOrNull { it.id == id } ?: return@mapNotNull null
                val initRes = lxInitResults[id]
                if (initRes?.ok == true) meta else null
            }
            if (readyLxSources.isNotEmpty()) {
                Text("自定义解析源", fontSize = GlassGeneratedTokens.Typography.fs12, fontWeight = FontWeight.SemiBold, color = colors.textPrimary)
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    item {
                        GlassChip(
                            label = "自动优先级",
                            selected = activeLxSourceId == null && !fromFavoriteCache,
                            onClick = { onSelectLxSource(null) },
                        )
                    }
                    items(readyLxSources, key = { it.id }) { src ->
                        GlassChip(
                            label = src.name,
                            selected = activeLxSourceId == src.id,
                            onClick = { onSelectLxSource(src.id) },
                        )
                    }
                }
            }
        }

        GlassDivider()

        Text("跨平台换源（有封面歌词优先 · 已过滤 <45s）", fontSize = GlassGeneratedTokens.Typography.fs12, fontWeight = FontWeight.SemiBold, color = colors.textPrimary)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            GlassSearchField(
                value = searchQuery,
                onValueChange = onSearchQueryChange,
                placeholder = "手动搜索替代版本…",
                onSubmit = { onSearchSubmit() },
                modifier = Modifier.weight(1f),
            )
            GlassButton(
                label = "检索",
                icon = GlassGeneratedTokens.IconKey.SEARCH,
                variant = ButtonVariant.Primary,
                onClick = onSearchSubmit,
            )
        }

        if (filteredUnrecognizedCount > 0) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Icon(
                    Icons.Rounded.WarningAmber,
                    contentDescription = null,
                    tint = colors.textTertiary,
                    modifier = Modifier.size(14.dp),
                )
                Spacer(Modifier.width(4.dp))
                Text(
                    text = "已自动过滤 $filteredUnrecognizedCount 个 <45s 无法识别的候选音源",
                    fontSize = GlassGeneratedTokens.Typography.fs11,
                    color = colors.textTertiary,
                )
            }
        }

        when {
            isLoadingCandidates -> Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(180.dp),
                contentAlignment = Alignment.Center,
            ) {
                CircularProgressIndicator(color = colors.accent)
            }

            candidates.isEmpty() -> Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(140.dp),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    "未找到可用替代音源，可修改上方关键词重新检索",
                    fontSize = GlassGeneratedTokens.Typography.fs12,
                    color = colors.textSecondary,
                )
            }

            else -> LazyColumn(
                modifier = Modifier.height(220.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                itemsIndexed(candidates, key = { idx, c -> "${c.track.trackKey()}_$idx" }) { _, candInfo ->
                    val cand = candInfo.track
                    val durLabel = if (cand.durationMs > 0UL) " · ${formatDurationMs(cand.durationMs.toLong())}" else ""
                    val itemHighlight = rememberInteractiveHighlightState()
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(itemShape)
                            .background(colors.surfaceWell, itemShape)
                            .interactiveHighlight(state = itemHighlight, shape = itemShape, enableJelly = false)
                            .clickable { onSelectCandidate(cand) }
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        CoverArtwork(url = cand.coverUrl, size = 44.dp, cornerRadius = GlassGeneratedTokens.Radii.xs)
                        Spacer(Modifier.width(10.dp))
                        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    cand.name,
                                    color = colors.textPrimary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                    fontWeight = FontWeight.Medium,
                                    modifier = Modifier.weight(1f, fill = false),
                                )
                                if (candInfo.hasCover) {
                                    Spacer(Modifier.width(4.dp))
                                    Text(
                                        "封面",
                                        fontSize = GlassGeneratedTokens.Typography.fs11,
                                        color = colors.accent,
                                        modifier = Modifier
                                            .background(colors.accentSoft, glassCapsuleShape())
                                            .padding(horizontal = 5.dp, vertical = 1.dp),
                                    )
                                }
                                if (candInfo.hasLyrics) {
                                    Spacer(Modifier.width(4.dp))
                                    Text(
                                        "歌词",
                                        fontSize = GlassGeneratedTokens.Typography.fs11,
                                        color = colors.textSecondary,
                                        modifier = Modifier
                                            .background(colors.surfaceControl, glassCapsuleShape())
                                            .padding(horizontal = 5.dp, vertical = 1.dp),
                                    )
                                }
                            }
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                                PlatformBadge(source = cand.source, showLabel = true, branded = true)
                                Text(
                                    "${cand.artist}$durLabel",
                                    fontSize = GlassGeneratedTokens.Typography.fs12,
                                    color = colors.textSecondary,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                        Spacer(Modifier.width(8.dp))
                        GlassButton(
                            label = "切换",
                            variant = ButtonVariant.Primary,
                            onClick = { onSelectCandidate(cand) },
                        )
                    }
                }
            }
        }
    }
}
