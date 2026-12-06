package com.aria.music.ui.liquidglass

import android.graphics.Paint as AndroidPaint
import android.graphics.RuntimeShader
import android.os.Build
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
import androidx.compose.foundation.interaction.collectIsPressedAsState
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CornerSize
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
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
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
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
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
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.aria.music.ui.theme.LocalAriaDarkTheme
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.min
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
 * LiquidTab-parity floating Liquid Glass bottom navigation pill:
 * - Continuous squircle capsule (`BottomBarSquircleShape`) with soft drop shadow
 * - Backdrop -> 1.5x Vibrancy -> 2.5dp GPU Gaussian Blur -> 24dp/24dp AGSL edge lens refraction
 * - Gravity-rotated specular rim highlight (`rememberDeviceTilt`)
 * - CombinedBackdrop (`rootBackdrop` + magnified `tabsBackdrop`) sliding crystal indicator pill
 *   with press/drag lift, 7-band chromatic dispersion, and dual-peak bloom rim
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
    val unselectedColor = MaterialTheme.colorScheme.onSurface.copy(alpha = if (isDark) 0.72f else 0.68f)
    val haptics = LocalHapticFeedback.current
    val currentOnSelect by rememberUpdatedState(onSelect)
    val density = LocalDensity.current

    val barHeightDp = 58.dp
    val indicatorHeightDp = 50.dp
    val barShape = remember { BottomBarSquircleShape(CornerSize(29.dp), smoothing = 0.6f) }

    val configuredFill = if (isDark) Color(0xFF211F26) else Color.White
    val configuredAlpha = if (backdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) 0.40f else 0.80f

    val tabsBackdrop = rememberLayerBackdrop()
    val combinedBackdrop = remember(backdrop, tabsBackdrop) {
        if (backdrop != null) CombinedLayerBackdrop(backdrop, tabsBackdrop) else tabsBackdrop
    }

    var slotWidthPx by remember { mutableFloatStateOf(0f) }
    var dragIndex by remember { mutableFloatStateOf(selectedIndex.toFloat()) }
    var dragging by remember { mutableStateOf(false) }
    var pressedIndex by remember { mutableStateOf<Int?>(null) }

    LaunchedEffect(selectedIndex) {
        if (!dragging) dragIndex = selectedIndex.toFloat()
    }

    val pressProgress by animateFloatAsState(
        targetValue = if (dragging || pressedIndex != null) 1f else 0f,
        animationSpec = spring(dampingRatio = 0.72f, stiffness = 380f),
        label = "liquidTabPress"
    )
    val settledIndex by animateFloatAsState(
        targetValue = if (dragging) dragIndex else (pressedIndex ?: selectedIndex).toFloat(),
        animationSpec = spring(dampingRatio = 0.78f, stiffness = 520f),
        label = "liquidTabSelection"
    )

    val tilt by rememberDeviceTilt(enabled = true)
    val pillLightDir = computeGravityLightDirection(tilt, extraDegrees = 90f)

    val pillGlassLayer = rememberGraphicsLayer()
    var pillCoords by remember { mutableStateOf<LayoutCoordinates?>(null) }
    val pillLensCache33 = remember {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            LiquidLensEffectCache(useDispersion = true)
        } else null
    }
    val pillBloomShader = remember {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            runCatching { RuntimeShader(BLOOM_STROKE_DUAL_AGSL) }.getOrNull()
        } else null
    }
    val pillBloomPaint = remember {
        AndroidPaint(AndroidPaint.ANTI_ALIAS_FLAG).apply {
            style = AndroidPaint.Style.STROKE
        }
    }

    Box(
        modifier = modifier
            .widthIn(max = 380.dp)
            .fillMaxWidth()
            .height(barHeightDp),
        contentAlignment = Alignment.CenterStart
    ) {
        // Outer Liquid Glass capsule (Backdrop -> 1.5x saturation -> 2.5dp blur -> 24dp lens -> 40% tint -> gravity rim)
        Row(
            modifier = Modifier
                .fillMaxSize()
                .onGloballyPositioned {
                    val innerPx = (it.size.width - with(density) { 8.dp.roundToPx() }).coerceAtLeast(1)
                    slotWidthPx = innerPx / count.toFloat()
                }
                .shadow(
                    elevation = 10.dp,
                    shape = barShape,
                    clip = false,
                    ambientColor = Color.Black.copy(alpha = if (isDark) 0.16f else 0.18f),
                    spotColor = Color.Black.copy(alpha = if (isDark) 0.22f else 0.22f)
                )
                .liquidGlass(
                    backdrop = backdrop,
                    shape = barShape,
                    blurRadius = 2.5.dp,
                    refractionHeight = 24.dp,
                    refractionAmount = 24.dp,
                    tint = configuredFill.copy(alpha = configuredAlpha),
                    vibrancySaturation = 1.5f,
                    highlightAlpha = if (isDark) 0.95f else 1f,
                    drawShadow = false
                )
                .pointerInput(count, slotWidthPx) {
                    if (slotWidthPx <= 0f) return@pointerInput
                    detectHorizontalDragGestures(
                        onDragStart = { offset ->
                            dragging = true
                            val padPx = with(density) { 4.dp.toPx() }
                            dragIndex = ((offset.x - padPx) / slotWidthPx).coerceIn(0f, (count - 1).toFloat())
                        },
                        onDragCancel = {
                            dragging = false
                            dragIndex = selectedIndex.toFloat()
                        },
                        onDragEnd = {
                            val target = dragIndex.roundToInt().coerceIn(0, count - 1)
                            dragging = false
                            dragIndex = target.toFloat()
                            if (target != selectedIndex) {
                                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            }
                            currentOnSelect(target)
                        }
                    ) { change, dragAmount ->
                        change.consume()
                        dragIndex = (dragIndex + dragAmount / slotWidthPx).coerceIn(0f, (count - 1).toFloat())
                    }
                }
                .padding(4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            LiquidTabRowContent(
                tabs = tabs,
                selectedIndex = selectedIndex,
                activeFrac = settledIndex,
                selectedColor = accent,
                unselectedColor = unselectedColor,
                onSelected = { idx ->
                    if (selectedIndex != idx) {
                        haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    }
                    currentOnSelect(idx)
                },
                onPressedChange = { idx, pressed ->
                    if (pressed) pressedIndex = idx
                    else if (pressedIndex == idx) pressedIndex = null
                },
                interactive = true,
                tabScale = 1f
            )
        }

        // Invisible magnified tab layer sampled by the lifted crystal lens pill (LiquidTab CombinedBackdrop pattern).
        // Uses recordBackdropOnly (no .alpha(0f), no on-screen drawLayer) and subscribes to animation states so
        // holding/dragging always re-records fresh magnified icons & labels into tabsBackdrop.
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(indicatorHeightDp)
                .recordBackdropOnly(tabsBackdrop) {
                    @Suppress("UNUSED_EXPRESSION")
                    pressProgress
                    @Suppress("UNUSED_EXPRESSION")
                    settledIndex
                    @Suppress("UNUSED_EXPRESSION")
                    dragIndex
                    @Suppress("UNUSED_EXPRESSION")
                    selectedIndex
                    @Suppress("UNUSED_EXPRESSION")
                    tabs
                    @Suppress("UNUSED_EXPRESSION")
                    accent
                }
                .padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            LiquidTabRowContent(
                tabs = tabs,
                selectedIndex = -1,
                activeFrac = settledIndex,
                selectedColor = accent,
                unselectedColor = accent,
                onSelected = {},
                onPressedChange = { _, _ -> },
                interactive = false,
                tabScale = 1f + 0.18f * pressProgress
            )
        }

        // Sliding refractive & dispersive crystal indicator pill
        if (slotWidthPx > 0f) {
            val refractionHMax = with(density) { 10.dp.toPx() }
            val refractionAmtMax = with(density) { 14.dp.toPx() }
            val strokePx = with(density) { 1.dp.toPx() }

            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(4.dp)
                    .onGloballyPositioned { coords ->
                        if (coords.isAttached) pillCoords = coords
                    }
                    .drawWithContent {
                        if (size.width <= 1f || size.height <= 1f || slotWidthPx <= 1f) return@drawWithContent
                        val curIndex = settledIndex
                        val curPress = pressProgress
                        @Suppress("UNUSED_EXPRESSION")
                        dragIndex
                        @Suppress("UNUSED_EXPRESSION")
                        selectedIndex
                        @Suppress("UNUSED_EXPRESSION")
                        tabs

                        val pillBaseW = slotWidthPx
                        val pillBaseH = size.height
                        val scaleX = 1f + 0.22f * curPress
                        val scaleY = 1f + 0.34f * curPress
                        val drawW = pillBaseW * scaleX
                        val drawH = pillBaseH * scaleY
                        val pillX = curIndex * slotWidthPx
                        val dx = pillX + (pillBaseW - drawW) * 0.5f
                        val dy = (pillBaseH - drawH) * 0.5f
                        val cornerR = min(drawW, drawH) * 0.5f
                        val pillCenter = Offset(pillX + pillBaseW * 0.5f, pillBaseH * 0.5f)

                        val pillPath = Path().apply {
                            addBottomBarSquircle(
                                width = drawW,
                                height = drawH,
                                radius = cornerR,
                                smoothing = 0.6f,
                                offsetX = dx,
                                offsetY = dy
                            )
                        }

                        // When lifted (press/drag), refract & disperse BOTH the page backdrop and magnified tabsBackdrop
                        val dst = pillCoords
                        if (curPress > 0.01f && dst != null && dst.isAttached && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                            val rH = refractionHMax * curPress
                            val rAmt = refractionAmtMax * curPress
                            val pad = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) rAmt else 0f
                            val paddedIntSize = IntSize(
                                width = (drawW + pad * 2f).roundToInt().coerceAtLeast(1),
                                height = (drawH + pad * 2f).roundToInt().coerceAtLeast(1)
                            )
                            val drawDensity = this
                            pillGlassLayer.record(paddedIntSize) {
                                val prevDensity = drawContext.density
                                drawContext.density = drawDensity
                                try {
                                    translate(-dx, -dy) {
                                        with(combinedBackdrop) {
                                            drawSourceAt(dst, pad)
                                        }
                                    }
                                } finally {
                                    drawContext.density = prevDensity
                                }
                            }
                            pillGlassLayer.renderEffect = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && pillLensCache33 != null) {
                                pillLensCache33.obtain(
                                    width = drawW,
                                    height = drawH,
                                    paddingPx = pad,
                                    blurPx = 0f,
                                    cornerPx = cornerR,
                                    refractionHeightPx = rH,
                                    refractionAmountPx = rAmt,
                                    depthEffect = 1f,
                                    chromaticAberration = 0.5f,
                                    saturation = 1.15f
                                )
                            } else {
                                null
                            }
                            clipPath(pillPath) {
                                translate(dx - pad, dy - pad) {
                                    drawLayer(pillGlassLayer)
                                }
                            }
                        }

                        // Resting subtle pill fill -> crystal clear glass on lift
                        clipPath(pillPath) {
                            val restColor = if (isDark) Color.White.copy(alpha = 0.11f) else Color.Black.copy(alpha = 0.08f)
                            drawRect(restColor.copy(alpha = restColor.alpha * (1f - curPress)))
                            if (curPress > 0.005f) {
                                drawRect(Color.Black.copy(alpha = 0.03f * curPress))
                            }
                        }

                        // Dual-peak gravity-rotated specular bloom stroke when lifted
                        if (curPress > 0.01f) {
                            val rimAlpha = curPress * (if (isDark) 0.54f else 0.96f)
                            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && pillBloomShader != null) {
                                pillBloomShader.setFloatUniform("halfView", pillCenter.x, pillCenter.y)
                                pillBloomShader.setFloatUniform("highlightAlpha", rimAlpha)
                                pillBloomShader.setColorUniform("strokeColor", android.graphics.Color.WHITE)
                                pillBloomShader.setFloatUniform("strokeAlphaMul", 0.12f)
                                pillBloomShader.setFloatUniform("lightDir1", pillLightDir.x, pillLightDir.y, -0.05f)
                                pillBloomShader.setColorUniform("lightColor1", android.graphics.Color.WHITE)
                                pillBloomShader.setFloatUniform("lightIntensity1", 1f)
                                pillBloomShader.setFloatUniform("lightDir2", 0f, 1f, -0.5f)
                                pillBloomShader.setColorUniform("lightColor2", android.graphics.Color.WHITE)
                                pillBloomShader.setFloatUniform("lightIntensity2", 0.4f)
                                pillBloomPaint.strokeWidth = strokePx
                                pillBloomPaint.shader = pillBloomShader
                                drawIntoCanvas { canvas ->
                                    canvas.nativeCanvas.drawPath(pillPath.asAndroidPath(), pillBloomPaint)
                                }
                            } else {
                                val reach = maxOf(drawW, drawH) * 0.6f
                                drawPath(
                                    path = pillPath,
                                    brush = Brush.linearGradient(
                                        colors = listOf(
                                            Color.Transparent,
                                            Color.White.copy(alpha = 0.18f * rimAlpha),
                                            Color.White.copy(alpha = 0.85f * rimAlpha),
                                            Color.White.copy(alpha = 0.18f * rimAlpha),
                                            Color.Transparent
                                        ),
                                        start = pillCenter - Offset(pillLightDir.x * reach, pillLightDir.y * reach),
                                        end = pillCenter + Offset(pillLightDir.x * reach, pillLightDir.y * reach)
                                    ),
                                    style = Stroke(width = strokePx)
                                )
                            }
                        }
                    }
            )
        }
    }
}

@Composable
private fun RowScope.LiquidTabRowContent(
    tabs: List<LiquidTabItem>,
    selectedIndex: Int,
    activeFrac: Float,
    selectedColor: Color,
    unselectedColor: Color,
    onSelected: (Int) -> Unit,
    onPressedChange: (Int, Boolean) -> Unit,
    interactive: Boolean,
    tabScale: Float
) {
    tabs.forEachIndexed { idx, item ->
        val isSelected = selectedIndex == idx
        val interactionSource = remember(item.id) { MutableInteractionSource() }
        val pressed by interactionSource.collectIsPressedAsState()
        LaunchedEffect(interactive, pressed) {
            if (interactive) onPressedChange(idx, pressed)
        }
        val proximity = if (selectedIndex >= 0) (1f - abs(activeFrac - idx)).coerceIn(0f, 1f) else 1f
        val tint by animateColorAsState(
            targetValue = if (selectedIndex < 0 || isSelected || proximity > 0.55f) selectedColor else unselectedColor,
            label = "tabTint_$idx"
        )

        Column(
            modifier = Modifier
                .weight(1f)
                .fillMaxHeight()
                .graphicsLayer {
                    scaleX = tabScale
                    scaleY = tabScale
                }
                .then(
                    if (interactive) {
                        Modifier.clickable(
                            interactionSource = interactionSource,
                            indication = null,
                            role = Role.Tab,
                            onClick = { onSelected(idx) }
                        )
                    } else {
                        Modifier
                    }
                ),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(1.dp, Alignment.CenterVertically)
        ) {
            Icon(
                imageVector = item.icon,
                contentDescription = if (interactive) item.label else null,
                tint = tint,
                modifier = Modifier.size(21.dp)
            )
            Text(
                text = item.label,
                fontSize = 10.sp,
                fontWeight = if (isSelected || selectedIndex < 0) FontWeight.SemiBold else FontWeight.Medium,
                color = tint,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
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
                color = MaterialTheme.colorScheme.onSurface,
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
                    fontWeight = FontWeight.SemiBold,
                    color = MaterialTheme.colorScheme.onSurface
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
        contentColor = MaterialTheme.colorScheme.onSurface,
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
        CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.onSurface) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .navigationBarsPadding()
                    .imePadding(),
                content = content
            )
        }
    }
}
