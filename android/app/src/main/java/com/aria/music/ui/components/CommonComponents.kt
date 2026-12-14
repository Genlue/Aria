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
import com.aria.music.ui.liquidglass.BottomBarSquircleShape
import com.aria.music.ui.liquidglass.LayerBackdrop
import com.aria.music.ui.liquidglass.LiquidGlassBottomSheet
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassChip
import com.aria.music.ui.liquidglass.LiquidGlassDivider
import com.aria.music.ui.liquidglass.LiquidGlassIconButton
import com.aria.music.ui.liquidglass.LiquidGlassSearchBar
import com.aria.music.ui.liquidglass.LiquidGlassSlider
import com.aria.music.ui.liquidglass.LiquidGlassTextField
import com.aria.music.ui.liquidglass.LocalLiquidBackdrop
import com.aria.music.ui.liquidglass.interactiveHighlight
import com.aria.music.ui.liquidglass.liquidGlass
import com.aria.music.ui.liquidglass.liquidGlassSurface
import com.aria.music.ui.liquidglass.rememberInteractiveHighlightState
import com.aria.music.ui.theme.LocalAriaDarkTheme
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.ui.semantics.Role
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
    val shape = remember(cornerRadius) { BottomBarSquircleShape(CornerSize(cornerRadius), smoothing = 0.6f) }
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
                Text(
                    text = sourceLabel(track.source),
                    fontSize = GlassGeneratedTokens.Typography.fs11,
                    color = colors.textTertiary,
                    modifier = Modifier
                        .background(color = colors.surfaceControl, shape = badgeShape)
                        .padding(horizontal = 6.dp, vertical = 1.dp)
                )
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

    if (showActions) {
        LiquidGlassBottomSheet(onDismissRequest = { showActions = false }) {
            val headerShape = remember { BottomBarSquircleShape(CornerSize(16.dp), smoothing = 0.6f) }
            Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 6.dp)) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .liquidGlassSurface(shape = headerShape)
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    CoverArtwork(url = track.coverUrl, size = 48.dp, cornerRadius = 10.dp)
                    Spacer(Modifier.width(12.dp))
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            track.name,
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Text(
                            "${track.artist} · ${sourceLabel(track.source)}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
                Spacer(Modifier.height(10.dp))
                SheetActionRow(
                    icon = Icons.AutoMirrored.Rounded.QueueMusic,
                    label = "下一首播放",
                    onClick = { showActions = false; onEnqueueNext() }
                )
                SheetActionRow(
                    icon = Icons.AutoMirrored.Rounded.PlaylistAdd,
                    label = "添加到歌单",
                    onClick = { showActions = false; onAddToPlaylist() }
                )
                if (onFindFallback != null && track.source != "local") {
                    SheetActionRow(
                        icon = Icons.Rounded.SwapHoriz,
                        label = "跨源换源匹配",
                        onClick = { showActions = false; onFindFallback() }
                    )
                }
                if (onDownload != null && track.source != "local") {
                    SheetActionRow(
                        icon = Icons.Rounded.Download,
                        label = "下载到本地",
                        onClick = { showActions = false; onDownload() }
                    )
                }
                if (onRemoveFromPlaylist != null) {
                    SheetActionRow(
                        icon = Icons.Rounded.DeleteOutline,
                        label = "从当前歌单移除",
                        tint = MaterialTheme.colorScheme.error,
                        onClick = { showActions = false; onRemoveFromPlaylist() }
                    )
                }
                Spacer(Modifier.height(12.dp))
            }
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
    val actionShape = remember { BottomBarSquircleShape(CornerSize(14.dp), smoothing = 0.6f) }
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
    val pillShape = remember { BottomBarSquircleShape(CornerSize(GlassGeneratedTokens.Radii.xl), smoothing = 0.6f) }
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
            .liquidGlass(
                backdrop = activeBackdrop,
                shape = pillShape,
                blurRadius = 8.dp,
                refractionHeight = 14.dp,
                refractionAmount = 18.dp,
                tint = colors.glassRgb.copy(alpha = if (isDark) 0.42f else 0.50f),
                vibrancySaturation = 1.25f,
                highlightAlpha = if (isDark) 0.78f else 0.62f,
                depthEffect = 0.12f,
                chromaticAberration = 0f,
                innerGlowAlpha = 0.40f,
                drawShadow = true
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
                    LiquidGlassIconButton(
                        onClick = onTogglePlay,
                        icon = if (isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                        contentDescription = "播放/暂停",
                        size = 38.dp,
                        iconSize = 21.dp,
                        highlighted = isPlaying
                    )
                }
                Spacer(Modifier.width(4.dp))
                LiquidGlassIconButton(
                    onClick = onNext,
                    icon = Icons.Rounded.SkipNext,
                    contentDescription = "下一首",
                    size = 34.dp,
                    iconSize = 19.dp
                )
                Spacer(Modifier.width(4.dp))
                LiquidGlassIconButton(
                    onClick = onOpenQueue,
                    icon = Icons.AutoMirrored.Rounded.QueueMusic,
                    contentDescription = "播放队列",
                    size = 34.dp,
                    iconSize = 19.dp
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
    var newName by remember { mutableStateOf("") }
    LiquidGlassBottomSheet(onDismissRequest = onDismiss) {
        Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
            Text("添加到歌单", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                LiquidGlassTextField(
                    value = newName,
                    onValueChange = { newName = it },
                    placeholder = "新建歌单名称…",
                    singleLine = true,
                    modifier = Modifier.weight(1f)
                )
                Spacer(Modifier.width(8.dp))
                LiquidGlassButton(
                    onClick = {
                        if (newName.isNotBlank()) {
                            onCreateAndAdd(newName.trim())
                            onDismiss()
                        }
                    },
                    enabled = newName.isNotBlank(),
                    accent = true,
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 10.dp)
                ) {
                    Icon(Icons.Rounded.Add, null, modifier = Modifier.size(18.dp))
                }
            }
            Spacer(Modifier.height(12.dp))
            val orderedPlaylists = remember(playlists) { playlists.sortedBy { !it.pinned } }
            val itemShape = remember { BottomBarSquircleShape(CornerSize(14.dp), smoothing = 0.6f) }
            LazyColumn(
                modifier = Modifier.height(260.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                itemsIndexed(orderedPlaylists) { _, pl ->
                    val itemHighlight = rememberInteractiveHighlightState()
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .liquidGlassSurface(shape = itemShape)
                            .interactiveHighlight(
                                state = itemHighlight,
                                shape = itemShape,
                                enableJelly = false
                            )
                            .clip(itemShape)
                            .clickable { onSelectPlaylist(pl.id) }
                            .padding(horizontal = 14.dp, vertical = 12.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            modifier = Modifier.weight(1f)
                        ) {
                            if (pl.pinned) {
                                Icon(
                                    imageVector = Icons.Rounded.PushPin,
                                    contentDescription = "快捷歌单",
                                    tint = MaterialTheme.colorScheme.primary,
                                    modifier = Modifier.size(14.dp)
                                )
                            }
                            Text(pl.name, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Medium)
                        }
                        Text(
                            "${pl.tracks.size} 首",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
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
    LiquidGlassBottomSheet(onDismissRequest = onDismiss) {
        Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
            Text("跨源换源匹配", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            Text(
                text = "原曲：${track.name} - ${track.artist} [${sourceLabel(track.source)}]",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Spacer(Modifier.height(12.dp))
            when {
                isLoading -> Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(180.dp),
                    contentAlignment = Alignment.Center
                ) { CircularProgressIndicator() }

                candidates.isEmpty() -> Text(
                    "未找到高匹配度的替代音源",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(vertical = 24.dp)
                )

                else -> {
                    val itemShape = remember { BottomBarSquircleShape(CornerSize(14.dp), smoothing = 0.6f) }
                    LazyColumn(
                        modifier = Modifier.height(280.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        itemsIndexed(candidates) { _, cand ->
                            val itemHighlight = rememberInteractiveHighlightState()
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .liquidGlassSurface(shape = itemShape)
                                    .interactiveHighlight(
                                        state = itemHighlight,
                                        shape = itemShape,
                                        enableJelly = false
                                    )
                                    .clip(itemShape)
                                    .clickable { onPick(cand) }
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                CoverArtwork(url = cand.coverUrl, size = 40.dp, cornerRadius = 8.dp)
                                Spacer(Modifier.width(10.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(cand.name, maxLines = 1, overflow = TextOverflow.Ellipsis, fontWeight = FontWeight.Medium)
                                    Text(
                                        "${cand.artist} · ${sourceLabel(cand.source)}",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                                Spacer(Modifier.width(8.dp))
                                LiquidGlassButton(
                                    onClick = { onPick(cand) },
                                    accent = true,
                                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                                ) {
                                    Text(
                                        "替换播放",
                                        style = MaterialTheme.typography.labelMedium,
                                        fontWeight = FontWeight.SemiBold
                                    )
                                }
                            }
                        }
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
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
    val isDark = LocalAriaDarkTheme.current
    val itemShape = remember { BottomBarSquircleShape(CornerSize(14.dp), smoothing = 0.6f) }
    LiquidGlassBottomSheet(onDismissRequest = onDismiss) {
        Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
            Text("播放队列 (${queue.size})", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
            Spacer(Modifier.height(10.dp))
            LazyColumn(
                modifier = Modifier.height(360.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                itemsIndexed(queue, key = { idx, t -> "${t.trackKey()}_$idx" }) { idx, track ->
                    val active = idx == currentIndex
                    val itemHighlight = rememberInteractiveHighlightState()
                    val tint = if (active) {
                        MaterialTheme.colorScheme.primary.copy(alpha = if (isDark) 0.22f else 0.14f)
                    } else Color.Unspecified
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .liquidGlassSurface(shape = itemShape, tint = tint)
                            .interactiveHighlight(
                                state = itemHighlight,
                                shape = itemShape,
                                highlightColor = if (active) MaterialTheme.colorScheme.primary else Color.Unspecified,
                                enableJelly = false
                            )
                            .clip(itemShape)
                            .clickable {
                                onSelectIndex(idx)
                                onDismiss()
                            }
                            .padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        CoverArtwork(url = track.coverUrl, size = 40.dp, cornerRadius = 8.dp)
                        Spacer(Modifier.width(10.dp))
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                track.name,
                                color = if (active) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                                fontWeight = if (active) FontWeight.SemiBold else FontWeight.Medium,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                            Text(
                                track.artist,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                        Spacer(Modifier.width(8.dp))
                        Text(
                            sourceLabel(track.source),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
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
    var bands by remember(currentBands) {
        mutableStateOf(if (currentBands.size == 10) currentBands else List(10) { 0.0 })
    }
    var preset by remember(currentPreset) { mutableStateOf(currentPreset) }

    LiquidGlassBottomSheet(onDismissRequest = onDismiss) {
        Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("10 段均衡器", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                LiquidGlassButton(
                    onClick = {
                        val flat = List(10) { 0.0 }
                        preset = "flat"
                        bands = flat
                        onApply("flat", flat)
                    },
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 6.dp)
                ) {
                    Text(
                        "重置",
                        style = MaterialTheme.typography.labelMedium,
                        fontWeight = FontWeight.SemiBold
                    )
                }
            }
            Spacer(Modifier.height(8.dp))
            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                items(EQ_PRESETS.size) { idx ->
                    val (name, values) = EQ_PRESETS[idx]
                    LiquidGlassChip(
                        selected = preset == name,
                        onClick = {
                            preset = name
                            bands = values
                            onApply(name, values)
                        },
                        label = name.uppercase()
                    )
                }
            }
            Spacer(Modifier.height(12.dp))
            LazyColumn(
                modifier = Modifier.height(300.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                itemsIndexed(EQ_FREQS) { idx, freq ->
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(freq, modifier = Modifier.width(42.dp), style = MaterialTheme.typography.labelMedium)
                        LiquidGlassSlider(
                            value = bands[idx].toFloat(),
                            onValueChange = { v ->
                                val next = bands.toMutableList()
                                next[idx] = v.toDouble()
                                bands = next
                                preset = "custom"
                                onPreview(next)
                            },
                            onValueChangeFinished = {
                                onApply(preset, bands)
                            },
                            valueRange = -12f..12f,
                            modifier = Modifier.weight(1f)
                        )
                        Spacer(Modifier.width(8.dp))
                        Text(
                            "%+.1f".format(bands[idx]),
                            modifier = Modifier.width(42.dp),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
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
    LiquidGlassBottomSheet(onDismissRequest = onDismiss) {
        val headerShape = remember { BottomBarSquircleShape(CornerSize(16.dp), smoothing = 0.6f) }
        val itemShape = remember { BottomBarSquircleShape(CornerSize(14.dp), smoothing = 0.6f) }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 6.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .liquidGlassSurface(shape = headerShape)
                    .padding(12.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                CoverArtwork(url = track.coverUrl, size = 46.dp, cornerRadius = 10.dp)
                Spacer(Modifier.width(12.dp))
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = "播放音源与换源调整",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.Bold
                    )
                    val curMeta = buildString {
                        append(activeSourceLabel ?: sourceLabel(track.source))
                        if (!activeQuality.isNullOrBlank()) append(" · $activeQuality")
                        if (!activeLxSourceName.isNullOrBlank()) append(" · $activeLxSourceName")
                        if (fromFavoriteCache) append(" · 已缓存")
                    }
                    Text(
                        text = "${track.name} - ${track.artist} ($curMeta)",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis
                    )
                }
            }

            if (track.source != "local") {
                Text("音质切换", style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.SemiBold)
                LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    items(SOURCE_SHEET_QUALITIES) { (qCode, qLabel) ->
                        LiquidGlassChip(
                            selected = preferredQuality.equals(qCode, ignoreCase = true),
                            onClick = { onSelectQuality(qCode) },
                            label = qLabel
                        )
                    }
                }

                val readyLxSources = activeLxIds.mapNotNull { id ->
                    val meta = lxSources.firstOrNull { it.id == id } ?: return@mapNotNull null
                    val initRes = lxInitResults[id]
                    if (initRes?.ok == true) meta else null
                }
                if (readyLxSources.isNotEmpty()) {
                    Text("自定义解析源 (点击立即重新解析并清理旧缓存)", style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.SemiBold)
                    LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        item {
                            LiquidGlassChip(
                                selected = activeLxSourceId == null && !fromFavoriteCache,
                                onClick = { onSelectLxSource(null) },
                                label = "自动优先级"
                            )
                        }
                        items(readyLxSources, key = { it.id }) { src ->
                            LiquidGlassChip(
                                selected = activeLxSourceId == src.id,
                                onClick = { onSelectLxSource(src.id) },
                                label = src.name
                            )
                        }
                    }
                }
            }

            LiquidGlassDivider()

            Text("跨平台换源（有封面歌词优先 · 已过滤 <45s）", style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.SemiBold)
            Row(verticalAlignment = Alignment.CenterVertically) {
                LiquidGlassSearchBar(
                    query = searchQuery,
                    onQueryChange = onSearchQueryChange,
                    placeholder = "手动搜索替代版本…",
                    onSearch = onSearchSubmit,
                    modifier = Modifier.weight(1f)
                )
                Spacer(Modifier.width(8.dp))
                LiquidGlassButton(
                    onClick = onSearchSubmit,
                    accent = true,
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 10.dp)
                ) {
                    Icon(Icons.Rounded.Search, contentDescription = "搜索", modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(4.dp))
                    Text("检索")
                }
            }

            if (filteredUnrecognizedCount > 0) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(
                        Icons.Rounded.WarningAmber,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(14.dp)
                    )
                    Spacer(Modifier.width(4.dp))
                    Text(
                        text = "已自动过滤 $filteredUnrecognizedCount 个 <45s 无法识别的候选音源",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }

            when {
                isLoadingCandidates -> Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(220.dp),
                    contentAlignment = Alignment.Center
                ) {
                    CircularProgressIndicator()
                }

                candidates.isEmpty() -> Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(160.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        "未找到可用替代音源，可修改上方关键词重新检索",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                else -> LazyColumn(
                    modifier = Modifier.height(260.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    itemsIndexed(candidates, key = { idx, c -> "${c.track.trackKey()}_$idx" }) { _, candInfo ->
                        val cand = candInfo.track
                        val durLabel = if (cand.durationMs > 0UL) " · ${formatDurationMs(cand.durationMs.toLong())}" else ""
                        val itemHighlight = rememberInteractiveHighlightState()
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .liquidGlassSurface(shape = itemShape)
                                .interactiveHighlight(
                                    state = itemHighlight,
                                    shape = itemShape,
                                    enableJelly = false
                                )
                                .clip(itemShape)
                                .clickable { onSelectCandidate(cand) }
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            CoverArtwork(url = cand.coverUrl, size = 44.dp, cornerRadius = 8.dp)
                            Spacer(Modifier.width(10.dp))
                            Column(modifier = Modifier.weight(1f)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(
                                        cand.name,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        fontWeight = FontWeight.Medium,
                                        modifier = Modifier.weight(1f, fill = false)
                                    )
                                    if (candInfo.hasCover) {
                                        Spacer(Modifier.width(4.dp))
                                        Text(
                                            "封面",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.primary,
                                            modifier = Modifier
                                                .background(
                                                    MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.6f),
                                                    RoundedCornerShape(5.dp)
                                                )
                                                .padding(horizontal = 4.dp, vertical = 1.dp)
                                        )
                                    }
                                    if (candInfo.hasLyrics) {
                                        Spacer(Modifier.width(4.dp))
                                        Text(
                                            "歌词",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.secondary,
                                            modifier = Modifier
                                                .background(
                                                    MaterialTheme.colorScheme.secondaryContainer.copy(alpha = 0.7f),
                                                    RoundedCornerShape(5.dp)
                                                )
                                                .padding(horizontal = 4.dp, vertical = 1.dp)
                                        )
                                    }
                                }
                                Text(
                                    "${cand.artist} · ${sourceLabel(cand.source)}$durLabel",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                            Spacer(Modifier.width(8.dp))
                            LiquidGlassButton(
                                onClick = { onSelectCandidate(cand) },
                                accent = true,
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp)
                            ) {
                                Text(
                                    "切换播放",
                                    style = MaterialTheme.typography.labelMedium,
                                    fontWeight = FontWeight.SemiBold
                                )
                            }
                        }
                    }
                }
            }
            Spacer(Modifier.height(10.dp))
        }
    }
}
