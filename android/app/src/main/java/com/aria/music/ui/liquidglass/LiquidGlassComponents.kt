package com.aria.music.ui.liquidglass

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.aria.music.ui.theme.LocalAriaDarkTheme
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Ambient luminous mesh canvas providing subtle color depth for Liquid Glass refraction.
 * Pure vector/shader gradients rendered directly on a single Canvas pass with zero bitmaps or timers.
 */
@Composable
fun LiquidGlassAmbientBackground(
    accentColor: Color,
    modifier: Modifier = Modifier
) {
    val isDark = LocalAriaDarkTheme.current
    val baseColor = MaterialTheme.colorScheme.background
    val orb1 = if (isDark) accentColor.copy(alpha = 0.24f) else accentColor.copy(alpha = 0.16f)
    val orb2 = if (isDark) Color(0xFF38BDF8).copy(alpha = 0.16f) else Color(0xFF60A5FA).copy(alpha = 0.14f)
    val orb3 = if (isDark) Color(0xFFA855F7).copy(alpha = 0.15f) else Color(0xFFC084FC).copy(alpha = 0.12f)

    Canvas(
        modifier = modifier
            .fillMaxSize()
            .background(baseColor)
    ) {
        val w = size.width
        val h = size.height
        if (w <= 0f || h <= 0f) return@Canvas

        drawRect(
            brush = Brush.radialGradient(
                colors = listOf(orb1, Color.Transparent),
                center = Offset(w * 0.18f, h * 0.12f),
                radius = w * 0.85f
            )
        )
        drawRect(
            brush = Brush.radialGradient(
                colors = listOf(orb2, Color.Transparent),
                center = Offset(w * 0.88f, h * 0.36f),
                radius = w * 0.78f
            )
        )
        drawRect(
            brush = Brush.radialGradient(
                colors = listOf(orb3, Color.Transparent),
                center = Offset(w * 0.36f, h * 0.88f),
                radius = w * 0.90f
            )
        )
    }
}

@Immutable
data class LiquidTabItem(
    val id: String,
    val label: String,
    val icon: ImageVector
)

/**
 * Floating Apple/Kyant0 Liquid Glass bottom navigation pill with spring-sliding refractive lens
 * indicator and horizontal drag scrubbing across tabs.
 */
@Composable
fun LiquidGlassBottomTabs(
    tabs: List<LiquidTabItem>,
    selectedIndex: Int,
    onSelect: (Int) -> Unit,
    backdrop: LayerBackdrop?,
    modifier: Modifier = Modifier
) {
    val count = tabs.size.coerceAtLeast(1)
    val isDark = LocalAriaDarkTheme.current
    val accent = MaterialTheme.colorScheme.primary
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val currentOnSelect by rememberUpdatedState(onSelect)

    val pillPosition = remember { Animatable(selectedIndex.toFloat()) }
    var isDragging by remember { mutableStateOf(false) }
    var dragVelocityBoost by remember { mutableFloatStateOf(0f) }

    LaunchedEffect(selectedIndex) {
        if (!isDragging) {
            pillPosition.animateTo(
                targetValue = selectedIndex.toFloat(),
                animationSpec = spring(dampingRatio = 0.74f, stiffness = Spring.StiffnessMediumLow)
            )
        }
    }

    val indicatorScaleX by animateFloatAsState(
        targetValue = if (isDragging) 1.09f else 1f,
        animationSpec = spring(dampingRatio = 0.7f, stiffness = Spring.StiffnessMedium),
        label = "tabPillScaleX"
    )
    val indicatorScaleY by animateFloatAsState(
        targetValue = if (isDragging) 1.07f else 1f,
        animationSpec = spring(dampingRatio = 0.7f, stiffness = Spring.StiffnessMedium),
        label = "tabPillScaleY"
    )

    val pillGlassFill = if (isDark) {
        accent.copy(alpha = 0.24f)
    } else {
        accent.copy(alpha = 0.16f)
    }
    val pillInnerBorder = if (isDark) {
        Color.White.copy(alpha = 0.32f)
    } else {
        Color.White.copy(alpha = 0.88f)
    }

    BoxWithConstraints(
        modifier = modifier
            .fillMaxWidth()
            .height(64.dp)
            .liquidGlass(
                backdrop = backdrop,
                shape = CircleShape,
                blurRadius = 18.dp,
                refractionHeight = 16.dp,
                refractionAmount = 22.dp,
                drawShadow = true
            )
            .padding(4.dp)
    ) {
        val density = LocalDensity.current
        val totalWidthPx = with(density) { maxWidth.toPx().coerceAtLeast(1f) }
        val slotWidthDp = maxWidth / count
        val slotWidthPx = totalWidthPx / count

        // Drag across tabs to scrub seamlessly like Kyant0 LiquidBottomTabs
        val dragModifier = Modifier.pointerInput(count, slotWidthPx) {
            detectHorizontalDragGestures(
                onDragStart = { offset ->
                    isDragging = true
                    dragVelocityBoost = 0f
                    val idx = (offset.x / slotWidthPx).coerceIn(0f, (count - 1).toFloat())
                    scope.launch { pillPosition.snapTo(idx) }
                },
                onDragEnd = {
                    val target = pillPosition.value.roundToInt().coerceIn(0, count - 1)
                    isDragging = false
                    dragVelocityBoost = 0f
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    currentOnSelect(target)
                    scope.launch {
                        pillPosition.animateTo(
                            target.toFloat(),
                            spring(dampingRatio = 0.72f, stiffness = Spring.StiffnessMedium)
                        )
                    }
                },
                onDragCancel = {
                    isDragging = false
                    dragVelocityBoost = 0f
                    scope.launch {
                        pillPosition.animateTo(selectedIndex.toFloat())
                    }
                },
                onHorizontalDrag = { _, dragAmount ->
                    dragVelocityBoost = dragAmount
                    val next = (pillPosition.value + dragAmount / slotWidthPx).coerceIn(0f, (count - 1).toFloat())
                    scope.launch { pillPosition.snapTo(next) }
                }
            )
        }

        Box(modifier = Modifier.fillMaxSize().then(dragModifier)) {
            // Sliding lens indicator capsule
            Box(
                modifier = Modifier
                    .width(slotWidthDp)
                    .fillMaxHeight()
                    .offset {
                        IntOffset((pillPosition.value * slotWidthPx).roundToInt(), 0)
                    }
                    .graphicsLayer {
                        val stretch = (abs(dragVelocityBoost) * 0.002f).coerceAtMost(0.08f)
                        scaleX = indicatorScaleX + stretch
                        scaleY = indicatorScaleY - stretch * 0.4f
                    }
                    .liquidGlassSurface(
                        shape = CircleShape,
                        tint = pillGlassFill,
                        highlightAlpha = 1.2f,
                        borderWidth = 1.dp
                    )
                    .padding(1.dp)
            )

            // Tab icons + labels
            Row(
                modifier = Modifier.fillMaxSize(),
                verticalAlignment = Alignment.CenterVertically
            ) {
                val activeFrac = pillPosition.value
                tabs.forEachIndexed { idx, item ->
                    val isSelected = selectedIndex == idx
                    val proximity = (1f - abs(activeFrac - idx)).coerceIn(0f, 1f)
                    val tint by animateColorAsState(
                        targetValue = if (isSelected || proximity > 0.55f) {
                            accent
                        } else {
                            MaterialTheme.colorScheme.onSurface.copy(alpha = 0.68f)
                        },
                        label = "tabTint_$idx"
                    )
                    val iconScale = 1f + proximity * 0.08f

                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxHeight()
                            .clip(CircleShape)
                            .clickable(
                                interactionSource = remember { MutableInteractionSource() },
                                indication = null,
                                role = Role.Tab,
                                onClick = {
                                    if (selectedIndex != idx) {
                                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    }
                                    onSelect(idx)
                                }
                            ),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center
                    ) {
                        Icon(
                            imageVector = item.icon,
                            contentDescription = item.label,
                            tint = tint,
                            modifier = Modifier
                                .size(22.dp)
                                .graphicsLayer {
                                    scaleX = iconScale
                                    scaleY = iconScale
                                }
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            text = item.label,
                            fontSize = 10.sp,
                            fontWeight = if (isSelected) FontWeight.Bold else FontWeight.Medium,
                            color = tint,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
            }
        }
    }
}

/**
 * Clean inset top page header blending into edge-to-edge scrolling without rigid Material AppBar boxes.
 */
@Composable
fun LiquidGlassTopHeader(
    title: String,
    subtitle: String? = null,
    modifier: Modifier = Modifier,
    trailing: @Composable RowScope.() -> Unit = {}
) {
    Row(
        modifier = modifier
            .fillMaxWidth()
            .statusBarsPadding()
            .padding(start = 20.dp, end = 16.dp, top = 14.dp, bottom = 8.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.Bold,
                letterSpacing = (-0.5).sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            if (!subtitle.isNullOrBlank()) {
                Spacer(Modifier.height(2.dp))
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }
        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
            content = trailing
        )
    }
}

/**
 * Frosted inset grouped section container replacing rigid Material Card blocks.
 */
@Composable
fun LiquidGlassSection(
    modifier: Modifier = Modifier,
    title: String? = null,
    subtitle: String? = null,
    cornerRadius: Dp = 22.dp,
    contentPadding: PaddingValues = PaddingValues(16.dp),
    content: @Composable ColumnScope.() -> Unit
) {
    Column(
        modifier = modifier
            .fillMaxWidth()
            .liquidGlassSurface(shape = RoundedCornerShape(cornerRadius))
            .padding(contentPadding),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        if (!title.isNullOrBlank()) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold
                )
                if (!subtitle.isNullOrBlank()) {
                    Text(
                        text = subtitle,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        }
        content()
    }
}

@Composable
fun LiquidGlassDivider(modifier: Modifier = Modifier) {
    val isDark = LocalAriaDarkTheme.current
    HorizontalDivider(
        modifier = modifier,
        thickness = 0.6.dp,
        color = if (isDark) Color.White.copy(alpha = 0.08f) else Color(0xFF0F172A).copy(alpha = 0.07f)
    )
}

/**
 * Interactive Liquid Glass pill button with tactile spring scale (replacing flat Material Button).
 */
@Composable
fun LiquidGlassButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    accent: Boolean = false,
    tint: Color = Color.Unspecified,
    contentPadding: PaddingValues = PaddingValues(horizontal = 16.dp, vertical = 10.dp),
    content: @Composable RowScope.() -> Unit
) {
    val isDark = LocalAriaDarkTheme.current
    val scope = rememberCoroutineScope()
    val pressState = remember(scope) { LiquidInteractiveState(scope) }
    val primary = MaterialTheme.colorScheme.primary

    val fillTint = when {
        tint != Color.Unspecified -> tint
        accent && enabled -> primary.copy(alpha = if (isDark) 0.78f else 0.90f)
        accent && !enabled -> primary.copy(alpha = 0.30f)
        isDark -> Color.White.copy(alpha = if (enabled) 0.11f else 0.05f)
        else -> Color.White.copy(alpha = if (enabled) 0.80f else 0.45f)
    }

    val contentColor = when {
        accent -> Color.White.copy(alpha = if (enabled) 1f else 0.65f)
        else -> MaterialTheme.colorScheme.onSurface.copy(alpha = if (enabled) 1f else 0.45f)
    }

    Row(
        modifier = modifier
            .defaultMinSize(minHeight = 38.dp)
            .then(if (enabled) Modifier.liquidPressEffect(pressState) else Modifier)
            .clip(CircleShape)
            .liquidGlassSurface(
                shape = CircleShape,
                tint = fillTint,
                highlightAlpha = if (accent) 1.15f else 1.0f
            )
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(contentPadding),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically
    ) {
        androidx.compose.material3.ProvideTextStyle(
            MaterialTheme.typography.labelLarge.copy(
                fontWeight = FontWeight.SemiBold,
                color = contentColor
            )
        ) {
            androidx.compose.runtime.CompositionLocalProvider(
                androidx.compose.material3.LocalContentColor provides contentColor
            ) {
                content()
            }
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
    tint: Color = Color.Unspecified
) {
    val isDark = LocalAriaDarkTheme.current
    val scope = rememberCoroutineScope()
    val pressState = remember(scope) { LiquidInteractiveState(scope) }
    val accent = MaterialTheme.colorScheme.primary
    val fill = when {
        highlighted -> accent.copy(alpha = if (isDark) 0.28f else 0.16f)
        isDark -> Color.White.copy(alpha = 0.10f)
        else -> Color.White.copy(alpha = 0.72f)
    }
    val iconColor = when {
        tint != Color.Unspecified -> tint
        highlighted -> accent
        else -> MaterialTheme.colorScheme.onSurface
    }

    Box(
        modifier = modifier
            .size(size)
            .liquidPressEffect(pressState)
            .clip(CircleShape)
            .liquidGlassSurface(shape = CircleShape, tint = fill)
            .clickable(role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = iconColor,
            modifier = Modifier.size(iconSize)
        )
    }
}

/**
 * Sleek pill filter chip inspired by Kyant0 / iOS 26 glass capsules (replacing blocky MD3 FilterChip).
 */
@Composable
fun LiquidGlassChip(
    selected: Boolean,
    onClick: () -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    leadingIcon: ImageVector? = null,
    selectedTint: Color = MaterialTheme.colorScheme.primary
) {
    val isDark = LocalAriaDarkTheme.current
    val scope = rememberCoroutineScope()
    val pressState = remember(scope) { LiquidInteractiveState(scope) }

    val fill by animateColorAsState(
        targetValue = when {
            selected -> selectedTint.copy(alpha = if (isDark) 0.30f else 0.18f)
            isDark -> Color.White.copy(alpha = 0.08f)
            else -> Color.White.copy(alpha = 0.70f)
        },
        label = "chipFill"
    )
    val textColor by animateColorAsState(
        targetValue = if (selected) selectedTint else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.85f),
        label = "chipText"
    )

    Row(
        modifier = modifier
            .liquidPressEffect(pressState)
            .clip(CircleShape)
            .liquidGlassSurface(
                shape = CircleShape,
                tint = fill,
                highlightAlpha = if (selected) 1.2f else 0.9f
            )
            .clickable(role = Role.Tab, onClick = onClick)
            .padding(horizontal = 13.dp, vertical = 7.dp),
        horizontalArrangement = Arrangement.spacedBy(5.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        if (leadingIcon != null) {
            Icon(
                imageVector = leadingIcon,
                contentDescription = null,
                tint = textColor,
                modifier = Modifier.size(14.dp)
            )
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            color = textColor,
            maxLines = 1
        )
    }
}

/**
 * Tactile capsule toggle inspired by Kyant0/AndroidLiquidGlass LiquidToggle.
 */
@Composable
fun LiquidGlassSwitch(
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true
) {
    val isDark = LocalAriaDarkTheme.current
    val haptics = LocalHapticFeedback.current
    val accent = MaterialTheme.colorScheme.primary
    val trackWidth = 52.dp
    val trackHeight = 30.dp
    val thumbSize = 24.dp

    val trackColor by animateColorAsState(
        targetValue = when {
            checked -> accent.copy(alpha = if (enabled) 0.88f else 0.40f)
            isDark -> Color.White.copy(alpha = 0.16f)
            else -> Color(0xFF0F172A).copy(alpha = 0.14f)
        },
        label = "switchTrack"
    )
    val thumbOffset by animateDpAsState(
        targetValue = if (checked) (trackWidth - thumbSize - 3.dp) else 3.dp,
        animationSpec = spring(dampingRatio = 0.68f, stiffness = Spring.StiffnessMedium),
        label = "switchThumb"
    )

    Box(
        modifier = modifier
            .size(width = trackWidth, height = trackHeight)
            .clip(CircleShape)
            .liquidGlassSurface(
                shape = CircleShape,
                tint = trackColor,
                highlightAlpha = if (checked) 1.15f else 0.85f
            )
            .clickable(enabled = enabled, role = Role.Switch) {
                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                onCheckedChange(!checked)
            },
        contentAlignment = Alignment.CenterStart
    ) {
        Box(
            modifier = Modifier
                .offset(x = thumbOffset)
                .size(thumbSize)
                .liquidGlassSurface(
                    shape = CircleShape,
                    tint = Color.White.copy(alpha = 0.94f),
                    highlightAlpha = 1.4f,
                    borderWidth = 0.8.dp
                )
        )
    }
}

/**
 * Continuous refractive-pill Slider inspired by Kyant0/AndroidLiquidGlass LiquidSlider
 * (replaces blocky MD3 track/thumb with sleek glass capsule track + glowing lens thumb).
 */
@Composable
fun LiquidGlassSlider(
    value: Float,
    onValueChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    valueRange: ClosedFloatingPointRange<Float> = 0f..1f,
    enabled: Boolean = true,
    onValueChangeFinished: (() -> Unit)? = null,
    activeColor: Color = MaterialTheme.colorScheme.primary
) {
    val isDark = LocalAriaDarkTheme.current
    val currentOnChange by rememberUpdatedState(onValueChange)
    val currentOnFinished by rememberUpdatedState(onValueChangeFinished)
    var isDragging by remember { mutableStateOf(false) }

    val span = (valueRange.endInclusive - valueRange.start).takeIf { it > 0f } ?: 1f
    val fraction = ((value - valueRange.start) / span).coerceIn(0f, 1f)

    val thumbScale by animateFloatAsState(
        targetValue = if (isDragging) 1.26f else 1f,
        animationSpec = spring(dampingRatio = 0.68f, stiffness = Spring.StiffnessMedium),
        label = "sliderThumbScale"
    )

    BoxWithConstraints(
        modifier = modifier
            .fillMaxWidth()
            .height(30.dp)
            .pointerInput(enabled, valueRange) {
                if (!enabled) return@pointerInput
                detectTapGestures { pos ->
                    val w = size.width.toFloat().coerceAtLeast(1f)
                    val frac = (pos.x / w).coerceIn(0f, 1f)
                    currentOnChange(valueRange.start + frac * span)
                    currentOnFinished?.invoke()
                }
            }
            .pointerInput(enabled, valueRange) {
                if (!enabled) return@pointerInput
                detectHorizontalDragGestures(
                    onDragStart = { pos ->
                        isDragging = true
                        val w = size.width.toFloat().coerceAtLeast(1f)
                        val frac = (pos.x / w).coerceIn(0f, 1f)
                        currentOnChange(valueRange.start + frac * span)
                    },
                    onDragEnd = {
                        isDragging = false
                        currentOnFinished?.invoke()
                    },
                    onDragCancel = {
                        isDragging = false
                        currentOnFinished?.invoke()
                    },
                    onHorizontalDrag = { change, _ ->
                        change.consume()
                        val w = size.width.toFloat().coerceAtLeast(1f)
                        val frac = (change.position.x / w).coerceIn(0f, 1f)
                        currentOnChange(valueRange.start + frac * span)
                    }
                )
            },
        contentAlignment = Alignment.CenterStart
    ) {
        val density = LocalDensity.current
        val trackHeight = 6.dp
        val thumbSize = 18.dp
        val maxW = with(density) { (maxWidth - thumbSize).toPx().coerceAtLeast(0f) }

        // Background glass track
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(trackHeight)
                .clip(CircleShape)
                .background(
                    if (isDark) Color.White.copy(alpha = 0.14f) else Color(0xFF0F172A).copy(alpha = 0.12f)
                )
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(fraction)
                    .fillMaxHeight()
                    .clip(CircleShape)
                    .background(
                        Brush.horizontalGradient(
                            colors = listOf(activeColor.copy(alpha = 0.85f), activeColor)
                        )
                    )
            )
        }

        // Floating glass lens thumb
        Box(
            modifier = Modifier
                .offset { IntOffset((fraction * maxW).roundToInt(), 0) }
                .size(thumbSize)
                .graphicsLayer {
                    scaleX = thumbScale
                    scaleY = thumbScale
                }
                .liquidGlassSurface(
                    shape = CircleShape,
                    tint = Color.White.copy(alpha = if (enabled) 0.94f else 0.55f),
                    highlightAlpha = 1.4f,
                    borderWidth = 1.dp
                )
        )
    }
}

/**
 * Floating capsule glass search bar replacing clunky MD3 OutlinedTextField search inputs.
 */
@Composable
fun LiquidGlassSearchBar(
    query: String,
    onQueryChange: (String) -> Unit,
    placeholder: String,
    modifier: Modifier = Modifier,
    onSearch: () -> Unit = {},
    trailing: @Composable RowScope.() -> Unit = {}
) {
    val isDark = LocalAriaDarkTheme.current
    val fill = if (isDark) Color(0xFF191E2D).copy(alpha = 0.68f) else Color.White.copy(alpha = 0.80f)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .height(48.dp)
            .liquidGlassSurface(shape = CircleShape, tint = fill)
            .padding(start = 16.dp, end = 8.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(
            imageVector = Icons.Rounded.Search,
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.size(20.dp)
        )
        Spacer(Modifier.width(10.dp))
        Box(
            modifier = Modifier.weight(1f),
            contentAlignment = Alignment.CenterStart
        ) {
            if (query.isEmpty()) {
                Text(
                    text = placeholder,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.75f),
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            BasicTextField(
                value = query,
                onValueChange = onQueryChange,
                singleLine = true,
                textStyle = TextStyle(
                    color = MaterialTheme.colorScheme.onSurface,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.Normal
                ),
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { onSearch() }),
                modifier = Modifier.fillMaxWidth()
            )
        }
        if (query.isNotEmpty()) {
            IconButton(
                onClick = { onQueryChange("") },
                modifier = Modifier.size(32.dp)
            ) {
                Icon(
                    imageVector = Icons.Rounded.Close,
                    contentDescription = "清空",
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(18.dp)
                )
            }
        }
        trailing()
    }
}

/**
 * Clean translucent glass input field replacing boxy MD3 OutlinedTextField in forms/sheets.
 */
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
    keyboardActions: KeyboardActions = KeyboardActions.Default
) {
    val isDark = LocalAriaDarkTheme.current
    val fill = if (isDark) Color(0xFF141824).copy(alpha = 0.72f) else Color(0xFFF8FAFF).copy(alpha = 0.82f)

    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(5.dp)) {
        if (!label.isNullOrBlank()) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                fontWeight = FontWeight.Medium
            )
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .defaultMinSize(minHeight = 44.dp)
                .liquidGlassSurface(shape = RoundedCornerShape(14.dp), tint = fill)
                .padding(horizontal = 14.dp, vertical = 11.dp),
            contentAlignment = Alignment.CenterStart
        ) {
            if (value.isEmpty() && placeholder.isNotEmpty()) {
                Text(
                    text = placeholder,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.65f)
                )
            }
            BasicTextField(
                value = value,
                onValueChange = onValueChange,
                singleLine = singleLine,
                visualTransformation = visualTransformation,
                keyboardOptions = keyboardOptions,
                keyboardActions = keyboardActions,
                cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                textStyle = TextStyle(
                    color = MaterialTheme.colorScheme.onSurface,
                    fontSize = 14.sp
                ),
                modifier = Modifier.fillMaxWidth()
            )
        }
    }
}

/**
 * Translucent Liquid Glass bottom sheet replacing opaque MD3 sheet chrome.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LiquidGlassBottomSheet(
    onDismissRequest: () -> Unit,
    content: @Composable ColumnScope.() -> Unit
) {
    val isDark = LocalAriaDarkTheme.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val sheetContainerColor = if (isDark) Color(0xFF131724).copy(alpha = 0.90f) else Color(0xFFF9FBFF).copy(alpha = 0.92f)

    ModalBottomSheet(
        onDismissRequest = onDismissRequest,
        sheetState = sheetState,
        shape = RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp),
        containerColor = sheetContainerColor,
        scrimColor = Color.Black.copy(alpha = 0.45f),
        dragHandle = {
            Box(
                modifier = Modifier
                    .padding(top = 12.dp, bottom = 6.dp)
                    .size(width = 40.dp, height = 4.dp)
                    .clip(CircleShape)
                    .background(
                        if (isDark) Color.White.copy(alpha = 0.28f) else Color(0xFF0F172A).copy(alpha = 0.20f)
                    )
            )
        }
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .imePadding(),
            content = content
        )
    }
}
