package com.aria.music.ui.components

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import com.aria.music.ui.liquidglass.LocalLiquidBackdrop
import com.aria.music.ui.liquidglass.LocalLiquidContentPadding
import com.glassdesign.components.GlassDivider
import com.glassdesign.components.GlassTopVeil
import com.glassdesign.components.LocalGlassOverlayHost
import com.glassdesign.glass.CrystalLayerBackdrop
import com.glassdesign.glass.GlassSurfacePrimitive
import com.glassdesign.glass.LocalCrystalBackdrop
import com.glassdesign.glass.LocalInsideGlassSurface
import com.glassdesign.glass.SurfaceKind
import com.glassdesign.glass.glassCapsuleShape
import com.glassdesign.glass.glassShape
import com.glassdesign.glass.glassSurface
import com.glassdesign.glass.interactiveHighlight
import com.glassdesign.glass.rememberLiquidPressState
import com.glassdesign.icons.GlassIcon
import com.glassdesign.theme.GlassTheme
import com.glassdesign.theme.LocalGlassBackdrop
import com.glassdesign.tokens.GlassGeneratedTokens
import kotlin.math.roundToInt

data class AriaTopBarMenuItem<T>(
    val value: T,
    val label: String,
    val iconKey: String? = null,
    val platformSource: String? = null,
    val subtitle: String? = null,
)

/**
 * Unified SwiftUI 27 / macOS 27 Golden Gate floating top bar for Aria:
 * - **Center**: ONLY a clean, bold, centered page title (symmetrically padded).
 * - **Top-Left**: sleek icon-only Back / Forward history capsule (`< | >`).
 * - **Top-Right**: sleek icon-only switch/action capsule using [GlassSurfacePrimitive]
 *   AppleGlass-17 GPU shader with pure vertical top/bottom specular highlight.
 */
@Composable
fun AriaGlassTopBar(
    title: String,
    canGoBack: Boolean,
    canGoForward: Boolean,
    onBack: () -> Unit,
    onForward: () -> Unit,
    modifier: Modifier = Modifier,
    backdrop: CrystalLayerBackdrop? = LocalLiquidBackdrop.current,
    onBarHeightMeasured: ((Dp) -> Unit)? = null,
    trailing: (@Composable RowScope.() -> Unit)? = null,
) {
    val colors = GlassTheme.colors
    val density = LocalDensity.current
    val statusTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val startClearance = LocalLiquidContentPadding.current.calculateLeftPadding(LayoutDirection.Ltr)
    val resolvedBackdrop = backdrop ?: LocalCrystalBackdrop.current

    var measuredHeightPx by remember { mutableIntStateOf(0) }
    var leadingWidthPx by remember { mutableIntStateOf(0) }
    var trailingWidthPx by remember { mutableIntStateOf(0) }
    val leadingDp = with(density) { leadingWidthPx.toDp() }
    val trailingDp = with(density) { trailingWidthPx.toDp() }
    val symmetricClearance = maxOf(leadingDp, trailingDp).let { if (it > 0.dp) it + 10.dp else 0.dp }
    val veilHeight = if (measuredHeightPx > 0) {
        with(density) { measuredHeightPx.toDp() }
    } else {
        statusTop + GlassGeneratedTokens.Metrics.toolbarHeight + 10.dp
    }

    Box(modifier = modifier.fillMaxWidth()) {
        CompositionLocalProvider(
            LocalGlassBackdrop provides null,
            LocalCrystalBackdrop provides resolvedBackdrop,
        ) {
            GlassTopVeil(
                modifier = Modifier.align(Alignment.TopCenter),
                height = veilHeight,
            )
        }

        CompositionLocalProvider(
            LocalCrystalBackdrop provides resolvedBackdrop,
            LocalGlassBackdrop provides null,
            LocalLiquidBackdrop provides null,
            LocalInsideGlassSurface provides false,
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .onSizeChanged {
                        measuredHeightPx = it.height
                        onBarHeightMeasured?.invoke(with(density) { it.height.toDp() })
                    }
                    .statusBarsPadding()
                    .padding(start = startClearance)
                    .padding(horizontal = 14.dp, vertical = 6.dp)
                    .height(GlassGeneratedTokens.Metrics.toolbarHeight + 2.dp),
            ) {
                Box(
                    modifier = Modifier
                        .align(Alignment.CenterStart)
                        .onSizeChanged { leadingWidthPx = it.width },
                ) {
                    AriaHistoryCapsule(
                        canGoBack = canGoBack,
                        canGoForward = canGoForward,
                        onBack = onBack,
                        onForward = onForward,
                    )
                }

                Box(
                    modifier = Modifier
                        .align(Alignment.Center)
                        .padding(horizontal = symmetricClearance),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = title,
                        color = colors.textGlass1,
                        fontSize = GlassGeneratedTokens.Typography.fs17,
                        fontWeight = FontWeight.Bold,
                        letterSpacing = (-0.3).sp,
                        textAlign = TextAlign.Center,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                if (trailing != null) {
                    Row(
                        modifier = Modifier
                            .align(Alignment.CenterEnd)
                            .onSizeChanged { trailingWidthPx = it.width },
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        content = trailing,
                    )
                }
            }
        }
    }
}

@Composable
fun AriaHistoryCapsule(
    canGoBack: Boolean,
    canGoForward: Boolean,
    onBack: () -> Unit,
    onForward: () -> Unit,
    modifier: Modifier = Modifier,
    height: Dp = 40.dp,
) {
    val colors = GlassTheme.colors
    GlassSurfacePrimitive(
        kind = SurfaceKind.Capsule,
        shape = glassCapsuleShape(),
        interactive = true,
        contentAlignment = Alignment.Center,
        modifier = modifier.height(height),
    ) {
        Row(
            modifier = Modifier
                .fillMaxHeight()
                .padding(horizontal = 3.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            HistoryArrowButton(
                iconKey = GlassGeneratedTokens.IconKey.CHEVRON_LEFT,
                contentDescription = "后退",
                enabled = canGoBack,
                onClick = onBack,
                tint = colors.textGlass1,
            )
            Box(
                modifier = Modifier
                    .width(0.6.dp)
                    .height(16.dp)
                    .background(if (colors.isDark) Color.White.copy(alpha = 0.16f) else Color.Black.copy(alpha = 0.12f)),
            )
            HistoryArrowButton(
                iconKey = GlassGeneratedTokens.IconKey.CHEVRON_RIGHT,
                contentDescription = "前进",
                enabled = canGoForward,
                onClick = onForward,
                tint = colors.textGlass1,
            )
        }
    }
}

@Composable
private fun HistoryArrowButton(
    iconKey: String,
    contentDescription: String,
    enabled: Boolean,
    onClick: () -> Unit,
    tint: Color,
) {
    Box(
        modifier = Modifier
            .width(34.dp)
            .fillMaxHeight()
            .alpha(if (enabled) 1f else 0.36f)
            .semantics { this.contentDescription = contentDescription }
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        GlassIcon(
            key = iconKey,
            size = 16.dp,
            tint = tint,
        )
    }
}

/**
 * Compact icon-only top-right switch capsule (monochrome high-contrast icon inside the capsule!)
 * opening an **in-window GPU-blurred** `SurfaceKind.Menu` glass popover registered in
 * [LocalGlassOverlayHost] so it samples the live `CrystalLayerBackdrop` with smooth blur,
 * high-floor readability curve, and pure vertical top/bottom specular highlight.
 */
@Composable
fun <T> AriaSwitchMenuCapsule(
    items: List<AriaTopBarMenuItem<T>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    height: Dp = 40.dp,
    showLabel: Boolean = false,
) {
    val colors = GlassTheme.colors
    val overlayHost = LocalGlassOverlayHost.current
    val overlayKey = remember { Any() }
    val density = LocalDensity.current

    var expanded by remember { mutableStateOf(false) }
    var triggerBounds by remember { mutableStateOf<Rect?>(null) }
    val current = items.firstOrNull { it.value == selected } ?: items.firstOrNull()
    val menuRadius = 17.dp
    val menuPad = 6.dp
    val itemRadius = menuRadius - menuPad // Exact concentric formula: 17dp - 6dp = 11dp
    val menuShape = remember { RoundedCornerShape(menuRadius) }
    val itemShape = remember { RoundedCornerShape(itemRadius) }

    BackHandler(enabled = expanded) {
        expanded = false
    }

    DisposableEffect(overlayHost, expanded, triggerBounds, selected, items, colors.isDark) {
        if (overlayHost != null && expanded) {
            val anchor = triggerBounds
            overlayHost.put(overlayKey) {
                val popProgress by animateFloatAsState(
                    targetValue = 1f,
                    animationSpec = spring(dampingRatio = 0.78f, stiffness = 460f),
                    label = "topBarPopoverReveal",
                )
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .zIndex(900f)
                        .clickable(
                            interactionSource = remember { MutableInteractionSource() },
                            indication = null,
                            onClick = { expanded = false },
                        ),
                ) {
                    val topOffsetPx = if (anchor != null) {
                        (anchor.bottom + with(density) { 6.dp.toPx() }).roundToInt()
                    } else {
                        with(density) { 92.dp.toPx() }.roundToInt()
                    }
                    val endPad = 14.dp

                    // Compact iOS 27 GPU-blurred `SurfaceKind.Menu` popover:
                    // Outer radius 17dp, padding 6dp, inner selected row radius 11dp (exact concentric).
                    Box(
                        modifier = Modifier
                            .align(Alignment.TopEnd)
                            .offset { IntOffset(x = 0, y = topOffsetPx) }
                            .padding(end = endPad)
                            .graphicsLayer {
                                alpha = popProgress
                                val s = 0.92f + 0.08f * popProgress
                                scaleX = s
                                scaleY = s
                                transformOrigin = TransformOrigin(1f, 0f)
                            }
                            .width(IntrinsicSize.Max)
                            .widthIn(min = 128.dp, max = 164.dp)
                            .glassSurface(
                                surface = SurfaceKind.Menu,
                                shape = menuShape,
                                cornerRadius = menuRadius,
                                tint = colors.surfaceElevated.copy(alpha = if (colors.isDark) 0.78f else 0.84f),
                                elevationShadow = true,
                            )
                            .clip(menuShape)
                            .clickable(
                                interactionSource = remember { MutableInteractionSource() },
                                indication = null,
                                onClick = {},
                            )
                            .padding(menuPad),
                    ) {
                        CompositionLocalProvider(LocalInsideGlassSurface provides true) {
                            Column(
                                modifier = Modifier.fillMaxWidth(),
                                verticalArrangement = Arrangement.spacedBy(2.dp),
                            ) {
                                items.forEachIndexed { idx, item ->
                                    val isSelected = item.value == selected
                                    val pressState = rememberLiquidPressState()
                                    Row(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .heightIn(min = 36.dp)
                                            .clip(itemShape)
                                            .background(
                                                if (isSelected) {
                                                    if (colors.isDark) Color.White.copy(alpha = 0.14f)
                                                    else Color.Black.copy(alpha = 0.06f)
                                                } else {
                                                    Color.Transparent
                                                },
                                                itemShape,
                                            )
                                            .interactiveHighlight(
                                                state = pressState,
                                                shape = itemShape,
                                                enableJelly = false,
                                            )
                                            .clickable(
                                                interactionSource = remember { MutableInteractionSource() },
                                                indication = null,
                                                role = Role.Button,
                                                onClick = {
                                                    expanded = false
                                                    onSelect(item.value)
                                                },
                                            )
                                            .padding(horizontal = 10.dp, vertical = 7.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        when {
                                            item.platformSource != null -> PlatformIcon(
                                                source = item.platformSource,
                                                size = 16.dp,
                                                tint = colors.textPrimary,
                                                branded = item.platformSource != "all",
                                            )
                                            item.iconKey != null -> GlassIcon(
                                                key = item.iconKey,
                                                size = 16.dp,
                                                tint = if (isSelected) colors.textPrimary else colors.textSecondary,
                                            )
                                            else -> Spacer(Modifier.width(16.dp))
                                        }
                                        Spacer(Modifier.width(9.dp))
                                        Text(
                                            text = item.label,
                                            color = colors.textPrimary,
                                            fontSize = 13.5.sp,
                                            fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Medium,
                                            maxLines = 1,
                                            softWrap = false,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Spacer(Modifier.weight(1f).widthIn(min = 12.dp))
                                        if (isSelected) {
                                            GlassIcon(
                                                key = GlassGeneratedTokens.IconKey.CHECK,
                                                size = 14.dp,
                                                tint = colors.accent,
                                            )
                                        } else {
                                            Spacer(Modifier.width(14.dp))
                                        }
                                    }
                                    if (idx == 0 && items.firstOrNull()?.platformSource == "all" && items.size > 1) {
                                        GlassDivider(modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            overlayHost?.remove(overlayKey)
        }
        onDispose {
            overlayHost?.remove(overlayKey)
        }
    }

    Box(
        modifier = modifier.onGloballyPositioned { coords ->
            if (coords.isAttached) triggerBounds = coords.boundsInRoot()
        },
    ) {
        GlassSurfacePrimitive(
            kind = SurfaceKind.Capsule,
            shape = glassCapsuleShape(),
            interactive = true,
            contentAlignment = Alignment.Center,
            modifier = Modifier.height(height),
        ) {
            Row(
                modifier = Modifier
                    .fillMaxHeight()
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        role = Role.Button,
                        onClick = { expanded = !expanded },
                    )
                    .padding(horizontal = if (showLabel) 11.dp else 11.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                when {
                    current?.platformSource != null -> PlatformIcon(
                        source = current.platformSource,
                        size = 16.dp,
                        tint = colors.textGlass1,
                        branded = false,
                    )
                    current?.iconKey != null -> GlassIcon(
                        key = current.iconKey,
                        size = 16.dp,
                        tint = colors.textGlass1,
                    )
                }
                if (showLabel && current != null) {
                    Text(
                        text = current.label,
                        color = colors.textGlass1,
                        fontSize = GlassGeneratedTokens.Typography.fs12,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                GlassIcon(
                    key = GlassGeneratedTokens.IconKey.CHEVRON_DOWN,
                    size = 11.dp,
                    tint = colors.textGlass2,
                )
            }
        }
    }
}

@Composable
fun AriaPlatformSwitchCapsule(
    selectedSource: String,
    onSelect: (String) -> Unit,
    modifier: Modifier = Modifier,
    includeAll: Boolean = false,
    showLabel: Boolean = false,
) {
    val items = remember(includeAll) {
        buildList {
            if (includeAll) {
                add(AriaTopBarMenuItem(value = "all", label = "全平台", platformSource = "all"))
            }
            add(AriaTopBarMenuItem(value = "wy", label = "网易云", platformSource = "wy"))
            add(AriaTopBarMenuItem(value = "tx", label = "QQ音乐", platformSource = "tx"))
            add(AriaTopBarMenuItem(value = "kg", label = "酷狗", platformSource = "kg"))
            add(AriaTopBarMenuItem(value = "kw", label = "酷我", platformSource = "kw"))
        }
    }
    AriaSwitchMenuCapsule(
        items = items,
        selected = selectedSource,
        onSelect = onSelect,
        modifier = modifier,
        showLabel = showLabel,
    )
}

@Composable
fun AriaTopBarIconCapsule(
    iconKey: String,
    contentDescription: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    highlighted: Boolean = false,
    size: Dp = 40.dp,
) {
    val colors = GlassTheme.colors
    GlassSurfacePrimitive(
        kind = SurfaceKind.Capsule,
        shape = glassCapsuleShape(),
        interactive = true,
        contentAlignment = Alignment.Center,
        modifier = modifier.size(size),
    ) {
        Box(
            modifier = Modifier
                .size(size)
                .semantics { this.contentDescription = contentDescription }
                .clickable(
                    interactionSource = remember { MutableInteractionSource() },
                    indication = null,
                    role = Role.Button,
                    onClick = onClick,
                ),
            contentAlignment = Alignment.Center,
        ) {
            GlassIcon(
                key = iconKey,
                size = 16.dp,
                tint = if (highlighted) colors.accent else colors.textGlass1,
            )
        }
    }
}
