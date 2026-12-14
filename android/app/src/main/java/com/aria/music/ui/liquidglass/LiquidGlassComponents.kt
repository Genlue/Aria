package com.aria.music.ui.liquidglass

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowBackIosNew
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import android.os.Build
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.sp
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.glassdesign.components.GlassCard
import com.glassdesign.components.GlassDivider
import com.glassdesign.components.GlassFloatingCapsule
import com.glassdesign.components.GlassProgress
import com.glassdesign.components.GlassSegmented
import com.glassdesign.components.GlassSegmentedOption
import com.glassdesign.components.GlassSlider
import com.glassdesign.components.GlassSwitch
import com.glassdesign.components.GlassTopVeil
import com.glassdesign.glass.GlassCrystalTabItem
import com.glassdesign.glass.GlassLiquidBottomTabs
import com.glassdesign.glass.GlassWallpaperBackground
import com.glassdesign.glass.LocalCrystalBackdrop
import com.glassdesign.glass.glassCapsuleShape
import com.glassdesign.glass.glassShape
import com.glassdesign.glass.restrainedLiquidGlass
import com.glassdesign.theme.GlassTheme
import com.glassdesign.theme.LocalGlassBackdrop
import com.glassdesign.theme.ResolvedGlassTier
import com.glassdesign.tokens.GlassGeneratedTokens
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop as rememberStageBackdrop
import com.kyant.backdrop.shadow.Shadow

/**
 * GlassDesign v0.15.7 Android component layer for Aria.
 *
 * Strictly enforces `docs/09-AI审美与布局规范.md`:
 * - Restrained neutral canvas via [GlassWallpaperBackground] (no flashy rainbow gradients)
 * - Independent uniform frosted [GlassTopVeil] + floating [GlassFloatingCapsule] chrome
 * - Solid [GlassCard] for content sections (no glass-on-glass stacking)
 * - Unified continuous squircle radii from [GlassGeneratedTokens.Radii]
 * - Zero Material rectangular press ripples (via `GlassTheme` `NoOpIndication`)
 */

data class LiquidTabItem(
    val id: String,
    val label: String,
    val icon: ImageVector,
)

private fun tabIconKeyFor(id: String): String = when (id) {
    "discover" -> GlassGeneratedTokens.IconKey.COMPASS
    "search" -> GlassGeneratedTokens.IconKey.SEARCH
    "library" -> GlassGeneratedTokens.IconKey.ALBUM
    "sources" -> GlassGeneratedTokens.IconKey.PUZZLE
    "settings" -> GlassGeneratedTokens.IconKey.SETTINGS
    else -> GlassGeneratedTokens.IconKey.COMPASS
}

@Composable
fun LiquidGlassAmbientBackground(
    accentColor: Color,
    modifier: Modifier = Modifier,
    secondaryTint: Color = Color.Unspecified,
    isPlaying: Boolean = false,
) {
    GlassWallpaperBackground(
        colors = GlassTheme.colors,
        showAmbientOrbs = true,
        modifier = modifier.fillMaxSize(),
    )
}

/**
 * Edge-to-edge page backdrop stage: renders [GlassWallpaperBackground] underneath the page's
 * scrollable content inside [layerBackdropSource] so [GlassTopVeil] and floating capsules
 * always sample real canvas + scrolling content instead of transparent black.
 */
@Composable
fun LiquidGlassPageStage(
    backdrop: LayerBackdrop,
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    Box(
        modifier = modifier
            .fillMaxSize()
            .layerBackdropSource(backdrop),
    ) {
        GlassWallpaperBackground(
            colors = GlassTheme.colors,
            showAmbientOrbs = true,
            modifier = Modifier.fillMaxSize(),
        )
        content()
    }
}

@Composable
fun LiquidGlassBottomTabs(
    tabs: List<LiquidTabItem>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    backdrop: LayerBackdrop?,
    modifier: Modifier = Modifier,
) {
    val crystalTabs = remember(tabs) {
        tabs.map { tab ->
            GlassCrystalTabItem(
                id = tab.id,
                label = tab.label,
                iconKey = tabIconKeyFor(tab.id),
            )
        }
    }
    GlassLiquidBottomTabs(
        tabs = crystalTabs,
        selectedIndex = selectedIndex,
        onSelect = onSelect,
        modifier = modifier,
        backdrop = backdrop ?: LocalCrystalBackdrop.current,
        applyNavBarInsets = false,
    )
}

@Composable
fun <T> LiquidGlassSegmentedControl(
    items: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    backdrop: LiquidBackdrop? = LocalCrystalBackdrop.current ?: LocalLiquidBackdrop.current,
    height: Dp = 38.dp,
) {
    if (items.isEmpty()) return
    val options = remember(items) {
        items.mapIndexed { idx, (_, label) ->
            GlassSegmentedOption(value = idx.toString(), label = label)
        }
    }
    val selectedIdx = items.indexOfFirst { it.first == selected }.coerceAtLeast(0)
    val resolvedLayerBackdrop = (backdrop as? LayerBackdrop) ?: LocalCrystalBackdrop.current
    CompositionLocalProvider(LocalCrystalBackdrop provides resolvedLayerBackdrop) {
        GlassSegmented(
            options = options,
            value = selectedIdx.toString(),
            onValueChange = { key ->
                key.toIntOrNull()?.let { idx ->
                    items.getOrNull(idx)?.let { onSelect(it.first) }
                }
            },
            modifier = modifier,
            compact = height <= 36.dp,
        )
    }
}

@Composable
fun LiquidGlassTopHeader(
    title: String,
    subtitle: String? = null,
    modifier: Modifier = Modifier,
    trailing: @Composable RowScope.() -> Unit = {},
) {
    val colors = GlassTheme.colors
    Row(
        modifier = modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .padding(horizontal = GlassGeneratedTokens.Spacing.s7, vertical = GlassGeneratedTokens.Spacing.s5),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GlassGeneratedTokens.Spacing.s4),
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                text = title,
                color = colors.textPrimary,
                fontSize = GlassGeneratedTokens.Typography.fs22,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            if (!subtitle.isNullOrBlank()) {
                Text(
                    text = subtitle,
                    color = colors.textSecondary,
                    fontSize = GlassGeneratedTokens.Typography.fs12,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(GlassGeneratedTokens.Spacing.s3),
            content = trailing,
        )
    }
}

@Composable
fun LiquidGlassFloatingTopBar(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    onBack: (() -> Unit)? = null,
    backdrop: LayerBackdrop? = LocalLiquidBackdrop.current,
    wrapTrailingInCapsule: Boolean = false,
    centerTitle: Boolean = true,
    trailing: (@Composable RowScope.() -> Unit)? = null,
    bottomContent: (@Composable ColumnScope.() -> Unit)? = null,
) {
    val colors = GlassTheme.colors
    val density = LocalDensity.current
    val statusTop = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val startClearance = LocalLiquidContentPadding.current.calculateLeftPadding(androidx.compose.ui.unit.LayoutDirection.Ltr)
    val resolvedBackdrop = backdrop ?: LocalCrystalBackdrop.current
    val useLiveStageBackdrop = resolvedBackdrop != null && GlassTheme.resolvedTier != ResolvedGlassTier.SolidFallback
    // Record the blurred + misted GlassTopVeil output into a dedicated Backdrop so floating top-bar
    // capsules sample the veiled layer instead of punching an X-ray hole through the progressive blur.
    val veiledTopBackdrop = rememberStageBackdrop()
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
        // Unbounded progressive top veil strictly underneath floating capsules & controls.
        CompositionLocalProvider(
            LocalGlassBackdrop provides null,
            LocalCrystalBackdrop provides resolvedBackdrop,
        ) {
            GlassTopVeil(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .then(if (useLiveStageBackdrop) Modifier.layerBackdrop(veiledTopBackdrop) else Modifier),
                height = veilHeight,
            )
        }
        // Floating top capsules sample veiledTopBackdrop via GlassTheme.backdrop (restrainedLiquidGlass)
        // and never bypass GlassTopVeil through legacy LocalCrystalBackdrop / LocalLiquidBackdrop.
        CompositionLocalProvider(
            LocalGlassBackdrop provides if (useLiveStageBackdrop) veiledTopBackdrop else null,
            LocalLiquidBackdrop provides null,
            LocalCrystalBackdrop provides null,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .onSizeChanged { measuredHeightPx = it.height }
                    .statusBarsPadding()
                    .padding(start = startClearance)
                    .padding(bottom = if (bottomContent != null) 10.dp else 6.dp),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(GlassGeneratedTokens.Metrics.toolbarHeight + 4.dp)
                        .padding(horizontal = GlassGeneratedTokens.Spacing.s7),
                ) {
                    if (onBack != null) {
                        Box(
                            modifier = Modifier
                                .align(Alignment.CenterStart)
                                .onSizeChanged { leadingWidthPx = it.width },
                        ) {
                            GlassFloatingCapsule(circle = true) {
                                Box(
                                    modifier = Modifier
                                        .fillMaxSize()
                                        .clip(CircleShape)
                                        .clickable(
                                            interactionSource = remember { MutableInteractionSource() },
                                            indication = null,
                                            role = Role.Button,
                                            onClick = onBack,
                                        ),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    Icon(
                                        imageVector = Icons.Rounded.ArrowBackIosNew,
                                        contentDescription = "返回",
                                        tint = colors.textGlass1,
                                        modifier = Modifier.size(16.dp),
                                    )
                                }
                            }
                        }
                    }
                    Column(
                        modifier = Modifier
                            .align(if (centerTitle) Alignment.Center else Alignment.CenterStart)
                            .padding(
                                start = if (centerTitle) symmetricClearance else if (leadingDp > 0.dp) leadingDp + 12.dp else 0.dp,
                                end = if (centerTitle) symmetricClearance else if (trailingDp > 0.dp) trailingDp + 12.dp else 0.dp,
                            ),
                        horizontalAlignment = if (centerTitle) Alignment.CenterHorizontally else Alignment.Start,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Text(
                            text = title,
                            color = colors.textGlass1,
                            fontSize = if (centerTitle) GlassGeneratedTokens.Typography.fs17 else if (onBack != null) GlassGeneratedTokens.Typography.fs17 else GlassGeneratedTokens.Typography.fs22,
                            fontWeight = FontWeight.Bold,
                            letterSpacing = (-0.3).sp,
                            textAlign = if (centerTitle) TextAlign.Center else TextAlign.Start,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (!subtitle.isNullOrBlank()) {
                            Text(
                                text = subtitle,
                                color = colors.textGlass3,
                                fontSize = GlassGeneratedTokens.Typography.fs11,
                                textAlign = if (centerTitle) TextAlign.Center else TextAlign.Start,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                        }
                    }
                    if (trailing != null) {
                        Box(
                            modifier = Modifier
                                .align(Alignment.CenterEnd)
                                .onSizeChanged { trailingWidthPx = it.width },
                        ) {
                            if (wrapTrailingInCapsule) {
                                GlassFloatingCapsule(circle = false, content = trailing)
                            } else {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(GlassGeneratedTokens.Spacing.s3),
                                    content = trailing,
                                )
                            }
                        }
                    }
                }
                if (bottomContent != null) {
                    Column(
                        modifier = Modifier.fillMaxWidth(),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                        content = bottomContent,
                    )
                }
            }
        }
    }
}

@Composable
fun LiquidGlassBadge(
    text: String,
    modifier: Modifier = Modifier,
    accent: Boolean = false,
    tint: Color = Color.Unspecified,
    showDot: Boolean = false,
) {
    val colors = GlassTheme.colors
    val badgeColor = when {
        tint != Color.Unspecified -> tint
        accent -> colors.accent
        else -> colors.textSecondary
    }
    val bgColor = when {
        tint != Color.Unspecified -> tint.copy(alpha = if (colors.isDark) 0.22f else 0.13f)
        accent -> colors.accentSoft
        else -> colors.surfaceControl
    }
    val shape = if (showDot || accent) glassCapsuleShape() else glassShape(GlassGeneratedTokens.Radii.xs)
    Row(
        modifier = modifier
            .clip(shape)
            .background(bgColor, shape)
            .padding(horizontal = if (showDot) 9.dp else 7.dp, vertical = 3.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
    ) {
        if (showDot) {
            Box(
                modifier = Modifier
                    .size(5.dp)
                    .clip(CircleShape)
                    .background(badgeColor),
            )
        }
        Text(
            text = text,
            color = badgeColor,
            fontSize = GlassGeneratedTokens.Typography.fs11,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
        )
    }
}

@Composable
fun LiquidGlassSection(
    modifier: Modifier = Modifier,
    title: String? = null,
    subtitle: String? = null,
    cornerRadius: Dp = GlassGeneratedTokens.Radii.lg,
    contentPadding: PaddingValues = PaddingValues(GlassGeneratedTokens.Spacing.s7),
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = GlassTheme.colors
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(GlassGeneratedTokens.Spacing.s3),
    ) {
        if (!title.isNullOrBlank() || !subtitle.isNullOrBlank()) {
            Column(
                modifier = Modifier.padding(horizontal = GlassGeneratedTokens.Spacing.s2),
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                if (!title.isNullOrBlank()) {
                    Text(
                        text = title,
                        color = colors.textPrimary,
                        fontSize = GlassGeneratedTokens.Typography.fs15,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
                if (!subtitle.isNullOrBlank()) {
                    Text(
                        text = subtitle,
                        color = colors.textSecondary,
                        fontSize = GlassGeneratedTokens.Typography.fs12,
                    )
                }
            }
        }
        GlassCard(
            contentPadding = contentPadding,
            content = content,
        )
    }
}

@Composable
fun LiquidGlassDivider(modifier: Modifier = Modifier) {
    GlassDivider(modifier = modifier)
}

@Composable
fun LiquidGlassButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    accent: Boolean = false,
    tint: Color = Color.Unspecified,
    contentPadding: PaddingValues = PaddingValues(horizontal = 16.dp, vertical = 10.dp),
    content: @Composable RowScope.() -> Unit,
) {
    val colors = GlassTheme.colors
    val stageBackdrop = GlassTheme.backdrop
    val resolvedTier = GlassTheme.resolvedTier
    val intensity = GlassTheme.optics.glassIntensity.coerceIn(0.2f, 1.4f)
    val shape = remember { BottomBarSquircleShape(CornerSize(50), smoothing = 0.6f) }
    val pressState = rememberInteractiveHighlightState()
    val isTinted = accent || tint != Color.Unspecified
    val resolvedBg = when {
        tint != Color.Unspecified -> tint
        accent -> colors.accent
        else -> colors.surfaceControl
    }
    val resolvedFg = when {
        tint != Color.Unspecified -> Color.White
        accent -> colors.textOnAccent
        else -> colors.textPrimary
    }
    val surfaceModifier = if (!isTinted && stageBackdrop != null && resolvedTier != ResolvedGlassTier.SolidFallback) {
        Modifier.restrainedLiquidGlass(
            backdrop = stageBackdrop,
            shape = { shape },
            tint = colors.glassRgb.copy(alpha = if (colors.isDark) 0.44f else 0.52f),
            blurRadius = 6.dp,
            refractionHeight = 12.dp,
            refractionAmount = 16.dp,
            intensity = intensity,
            fullRefraction = resolvedTier == ResolvedGlassTier.FullRefraction,
            isDark = colors.isDark,
            shadow = Shadow(
                radius = 12.dp,
                offset = DpOffset(0.dp, 3.dp),
                color = Color.Black.copy(alpha = if (colors.isDark) 0.26f else 0.11f),
                alpha = 0.58f,
            ),
        )
    } else {
        Modifier
            .clip(shape)
            .liquidGlassSurface(
                shape = shape,
                tint = resolvedBg,
                highlightAlpha = if (colors.isDark) {
                    if (isTinted) 1.0f else 0.85f
                } else {
                    if (isTinted) 0.72f else 0.65f
                },
            )
    }
    Row(
        modifier = modifier
            .defaultMinSize(minHeight = 40.dp)
            .alpha(if (enabled) 1f else 0.45f)
            .interactiveHighlight(
                state = pressState,
                shape = shape,
                highlightColor = if (isTinted) Color.White else Color.Unspecified,
                enabled = enabled,
            )
            .then(surfaceModifier)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                enabled = enabled,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(contentPadding),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GlassGeneratedTokens.Spacing.s3, Alignment.CenterHorizontally),
    ) {
        CompositionLocalProvider(LocalContentColor provides resolvedFg) {
            content()
        }
    }
}

@Composable
fun LiquidGlassIconButton(
    onClick: () -> Unit,
    icon: ImageVector,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    size: Dp = 38.dp,
    iconSize: Dp = 20.dp,
    highlighted: Boolean = false,
    tint: Color = Color.Unspecified,
) {
    val colors = GlassTheme.colors
    val stageBackdrop = GlassTheme.backdrop
    val resolvedTier = GlassTheme.resolvedTier
    val intensity = GlassTheme.optics.glassIntensity.coerceIn(0.2f, 1.4f)
    val pressState = rememberInteractiveHighlightState()
    val bg = if (highlighted) colors.accentSoft else colors.surfaceControl
    val fg = when {
        tint != Color.Unspecified -> tint
        highlighted -> colors.accent
        else -> colors.textPrimary
    }
    val surfaceModifier = if (stageBackdrop != null && resolvedTier != ResolvedGlassTier.SolidFallback) {
        val glassTint = if (highlighted) {
            colors.accent.copy(alpha = if (colors.isDark) 0.28f else 0.16f)
        } else {
            colors.glassRgb.copy(alpha = if (colors.isDark) 0.44f else 0.52f)
        }
        Modifier.restrainedLiquidGlass(
            backdrop = stageBackdrop,
            shape = { CircleShape },
            tint = glassTint,
            blurRadius = 6.dp,
            refractionHeight = 12.dp,
            refractionAmount = 16.dp,
            intensity = intensity,
            fullRefraction = resolvedTier == ResolvedGlassTier.FullRefraction,
            isDark = colors.isDark,
            shadow = Shadow(
                radius = 12.dp,
                offset = DpOffset(0.dp, 3.dp),
                color = Color.Black.copy(alpha = if (colors.isDark) 0.26f else 0.11f),
                alpha = 0.58f,
            ),
        )
    } else {
        Modifier
            .clip(CircleShape)
            .liquidGlassSurface(
                shape = CircleShape,
                tint = bg,
                highlightAlpha = if (colors.isDark) {
                    if (highlighted) 1.0f else 0.82f
                } else {
                    if (highlighted) 0.72f else 0.62f
                },
            )
    }
    Box(
        modifier = modifier
            .size(size)
            .interactiveHighlight(
                state = pressState,
                shape = CircleShape,
                highlightColor = if (highlighted) colors.accent else Color.Unspecified,
            )
            .then(surfaceModifier)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Button,
                onClick = onClick,
            ),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = fg,
            modifier = Modifier.size(iconSize),
        )
    }
}

@Composable
fun LiquidGlassChip(
    selected: Boolean,
    onClick: () -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    leadingIcon: ImageVector? = null,
    selectedTint: Color = MaterialTheme.colorScheme.primary,
    backdrop: LiquidBackdrop? = null,
) {
    val colors = GlassTheme.colors
    val stageBackdrop = GlassTheme.backdrop
    val resolvedTier = GlassTheme.resolvedTier
    val intensity = GlassTheme.optics.glassIntensity.coerceIn(0.2f, 1.4f)
    val shape = remember { BottomBarSquircleShape(CornerSize(50), smoothing = 0.6f) }
    val pressState = rememberInteractiveHighlightState()
    val fg = if (selected) selectedTint else colors.textPrimary
    val surfaceModifier = if (stageBackdrop != null && resolvedTier != ResolvedGlassTier.SolidFallback) {
        val glassTint = if (selected) {
            selectedTint.copy(alpha = if (colors.isDark) 0.30f else 0.18f)
        } else {
            colors.glassRgb.copy(alpha = if (colors.isDark) 0.42f else 0.52f)
        }
        Modifier.restrainedLiquidGlass(
            backdrop = stageBackdrop,
            shape = { shape },
            tint = glassTint,
            blurRadius = 6.dp,
            refractionHeight = 10.dp,
            refractionAmount = 14.dp,
            intensity = intensity,
            fullRefraction = resolvedTier == ResolvedGlassTier.FullRefraction,
            isDark = colors.isDark,
            shadow = Shadow(
                radius = 10.dp,
                offset = DpOffset(0.dp, 2.dp),
                color = Color.Black.copy(alpha = if (colors.isDark) 0.24f else 0.10f),
                alpha = 0.55f,
            ),
        )
    } else if (backdrop != null) {
        val glassTint = if (selected) {
            selectedTint.copy(alpha = if (colors.isDark) 0.28f else 0.18f)
        } else {
            colors.glassRgb.copy(alpha = if (colors.isDark) 0.36f else 0.44f)
        }
        Modifier.liquidGlass(
            backdrop = backdrop,
            shape = shape,
            blurRadius = 6.dp,
            refractionHeight = 12.dp,
            refractionAmount = 14.dp,
            tint = glassTint,
            vibrancySaturation = 1.25f,
            highlightAlpha = if (colors.isDark) (if (selected) 0.95f else 0.78f) else 0.65f,
            drawShadow = true,
            depthEffect = 0.12f,
            chromaticAberration = 0f,
            innerGlowAlpha = 0.40f,
        )
    } else {
        val bg = if (selected) selectedTint.copy(alpha = if (colors.isDark) 0.24f else 0.14f) else colors.surfaceControl
        Modifier
            .clip(shape)
            .liquidGlassSurface(
                shape = shape,
                tint = bg,
                highlightAlpha = if (colors.isDark) (if (selected) 0.95f else 0.80f) else 0.62f,
            )
    }

    Row(
        modifier = modifier
            .defaultMinSize(minHeight = 36.dp)
            .interactiveHighlight(
                state = pressState,
                shape = shape,
                highlightColor = if (selected) selectedTint else Color.Unspecified,
            )
            .then(surfaceModifier)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Button,
                onClick = onClick,
            )
            .padding(horizontal = 12.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GlassGeneratedTokens.Spacing.s2),
    ) {
        if (leadingIcon != null) {
            Icon(
                imageVector = leadingIcon,
                contentDescription = null,
                tint = fg,
                modifier = Modifier.size(15.dp),
            )
        }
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
fun LiquidGlassSwitch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
) {
    GlassSwitch(
        checked = checked,
        onCheckedChange = onCheckedChange,
        modifier = modifier,
        disabled = !enabled,
    )
}

@Composable
fun LiquidGlassSlider(
    value: Float,
    onValueChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    valueRange: ClosedFloatingPointRange<Float> = 0f..1f,
    enabled: Boolean = true,
    onValueChangeFinished: (() -> Unit)? = null,
    activeColor: Color = MaterialTheme.colorScheme.primary,
) {
    val span = (valueRange.endInclusive - valueRange.start).coerceAtLeast(1e-5f)
    val step = (span / 200f).toDouble().coerceAtLeast(0.001)
    GlassSlider(
        value = value.toDouble(),
        onValueChange = { next ->
            if (enabled) {
                onValueChange(next.toFloat().coerceIn(valueRange.start, valueRange.endInclusive))
                onValueChangeFinished?.invoke()
            }
        },
        modifier = modifier.alpha(if (enabled) 1f else 0.45f),
        min = valueRange.start.toDouble(),
        max = valueRange.endInclusive.toDouble(),
        step = step,
    )
}

@Composable
fun LiquidGlassSearchBar(
    query: String,
    onQueryChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    onSearch: () -> Unit = {},
    backdrop: LiquidBackdrop? = LocalCrystalBackdrop.current ?: LocalLiquidBackdrop.current,
    trailing: @Composable RowScope.() -> Unit = {},
) {
    val colors = GlassTheme.colors
    val stageBackdrop = GlassTheme.backdrop
    val resolvedTier = GlassTheme.resolvedTier
    val intensity = GlassTheme.optics.glassIntensity.coerceIn(0.2f, 1.4f)
    val shape = glassCapsuleShape()
    val barSurfaceModifier = if (stageBackdrop != null && resolvedTier != ResolvedGlassTier.SolidFallback) {
        Modifier.restrainedLiquidGlass(
            backdrop = stageBackdrop,
            shape = { shape },
            tint = colors.glassRgb.copy(alpha = if (colors.isDark) 0.42f else 0.50f),
            blurRadius = 6.dp,
            refractionHeight = 12.dp,
            refractionAmount = 16.dp,
            intensity = intensity,
            fullRefraction = resolvedTier == ResolvedGlassTier.FullRefraction,
            isDark = colors.isDark,
            shadow = Shadow(
                radius = 12.dp,
                offset = DpOffset(0.dp, 3.dp),
                color = Color.Black.copy(alpha = if (colors.isDark) 0.28f else 0.10f),
                alpha = 0.55f,
            ),
        )
    } else if (backdrop != null) {
        Modifier.liquidGlass(
            backdrop = backdrop,
            shape = shape,
            blurRadius = 6.dp,
            refractionHeight = 12.dp,
            refractionAmount = 16.dp,
            tint = colors.glassRgb.copy(alpha = if (colors.isDark) 0.40f else 0.48f),
            vibrancySaturation = 1.25f,
            highlightAlpha = if (colors.isDark) 0.78f else 0.62f,
            drawShadow = true,
            depthEffect = 0.12f,
            chromaticAberration = 0f,
            innerGlowAlpha = 0.40f,
        )
    } else {
        Modifier
            .clip(shape)
            .liquidGlassSurface(
                shape = shape,
                tint = colors.surfaceWell,
                highlightAlpha = if (colors.isDark) 0.78f else 0.60f,
            )
    }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .defaultMinSize(minHeight = 42.dp)
            .then(barSurfaceModifier)
            .padding(horizontal = 14.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GlassGeneratedTokens.Spacing.s3),
    ) {
        Icon(
            imageVector = Icons.Rounded.Search,
            contentDescription = null,
            tint = colors.textTertiary,
            modifier = Modifier.size(18.dp),
        )
        Box(modifier = Modifier.weight(1f)) {
            if (query.isEmpty()) {
                Text(
                    text = placeholder,
                    color = colors.textQuaternary,
                    fontSize = GlassGeneratedTokens.Typography.fs13,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            BasicTextField(
                value = query,
                onValueChange = onQueryChange,
                singleLine = true,
                textStyle = TextStyle(
                    color = colors.textPrimary,
                    fontSize = GlassGeneratedTokens.Typography.fs13,
                ),
                cursorBrush = SolidColor(colors.accent),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { onSearch() }),
                modifier = Modifier.fillMaxWidth(),
            )
        }
        if (query.isNotEmpty()) {
            Box(
                modifier = Modifier
                    .size(26.dp)
                    .clip(CircleShape)
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        onClick = { onQueryChange("") },
                    ),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = "清除",
                    tint = colors.textTertiary,
                    modifier = Modifier.size(15.dp),
                )
            }
        }
        trailing()
    }
}

@Composable
fun LiquidGlassTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String? = null,
    placeholder: String = "",
    modifier: Modifier = Modifier,
    singleLine: Boolean = true,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
) {
    val colors = GlassTheme.colors
    val shape = glassShape(GlassGeneratedTokens.Radii.sm)
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(GlassGeneratedTokens.Spacing.s2),
    ) {
        if (!label.isNullOrBlank()) {
            Text(
                text = label,
                color = colors.textSecondary,
                fontSize = GlassGeneratedTokens.Typography.fs12,
                fontWeight = FontWeight.Medium,
            )
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = GlassGeneratedTokens.Metrics.minTouchTarget)
                .clip(shape)
                .background(colors.surfaceWell, shape)
                .border(0.8.dp, colors.line, shape)
                .padding(horizontal = GlassGeneratedTokens.Spacing.s6, vertical = GlassGeneratedTokens.Spacing.s4),
            contentAlignment = Alignment.CenterStart,
        ) {
            if (value.isEmpty() && placeholder.isNotEmpty()) {
                Text(
                    text = placeholder,
                    color = colors.textQuaternary,
                    fontSize = GlassGeneratedTokens.Typography.fs13,
                )
            }
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                singleLine = singleLine,
                visualTransformation = visualTransformation,
                keyboardOptions = keyboardOptions,
                keyboardActions = keyboardActions,
                textStyle = TextStyle(
                    color = colors.textPrimary,
                    fontSize = GlassGeneratedTokens.Typography.fs13,
                ),
                cursorBrush = SolidColor(colors.accent),
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
fun LiquidGlassDialog(
    onDismissRequest: () -> Unit,
    title: String,
    message: String,
    confirmLabel: String = "确认",
    dismissLabel: String = "取消",
    destructive: Boolean = false,
    onConfirm: () -> Unit,
) {
    val colors = GlassTheme.colors
    val shape = glassShape(GlassGeneratedTokens.Radii.xl)
    Dialog(
        onDismissRequest = onDismissRequest,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth(0.88f)
                .clip(shape)
                .background(colors.surfaceElevated, shape)
                .border(0.5.dp, colors.lineStrong, shape)
                .padding(GlassGeneratedTokens.Spacing.s8),
            verticalArrangement = Arrangement.spacedBy(GlassGeneratedTokens.Spacing.s5),
        ) {
            Text(
                text = title,
                color = colors.textPrimary,
                fontSize = GlassGeneratedTokens.Typography.fs17,
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                text = message,
                color = colors.textSecondary,
                fontSize = GlassGeneratedTokens.Typography.fs13,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(GlassGeneratedTokens.Spacing.s3, Alignment.End),
            ) {
                LiquidGlassButton(onClick = onDismissRequest) {
                    Text(dismissLabel, fontSize = GlassGeneratedTokens.Typography.fs13, fontWeight = FontWeight.Medium)
                }
                LiquidGlassButton(
                    onClick = {
                        onConfirm()
                        onDismissRequest()
                    },
                    accent = !destructive,
                    tint = if (destructive) colors.danger else Color.Unspecified,
                ) {
                    Text(confirmLabel, fontSize = GlassGeneratedTokens.Typography.fs13, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

@Composable
fun LiquidGlassProgressBar(
    progress: Float? = null,
    modifier: Modifier = Modifier,
    accentColor: Color = MaterialTheme.colorScheme.primary,
) {
    if (progress != null) {
        GlassProgress(
            value = (progress.coerceIn(0f, 1f) * 100f),
            modifier = modifier,
        )
    } else {
        LinearProgressIndicator(
            modifier = modifier
                .fillMaxWidth()
                .height(6.dp)
                .clip(glassCapsuleShape()),
            color = accentColor,
            trackColor = GlassTheme.colors.surfaceControlActive,
        )
    }
}

@Composable
fun LiquidGlassBadgeIcon(
    icon: ImageVector,
    tint: Color,
    modifier: Modifier = Modifier,
    size: Dp = 30.dp,
) {
    val shape = glassShape(GlassGeneratedTokens.Radii.xs)
    Box(
        modifier = modifier
            .size(size)
            .clip(shape)
            .background(tint.copy(alpha = 0.14f), shape),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(size * 0.56f),
        )
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LiquidGlassBottomSheet(
    onDismissRequest: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    val colors = GlassTheme.colors
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    ModalBottomSheet(
        onDismissRequest = onDismissRequest,
        sheetState = sheetState,
        containerColor = colors.surfaceElevated,
        contentColor = colors.textPrimary,
        shape = glassShape(GlassGeneratedTokens.Radii.xl),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding(),
            content = content,
        )
    }
}
