package com.aria.music.ui.liquidglass

import android.graphics.Paint as AndroidPaint
import android.graphics.RuntimeShader
import android.os.Build
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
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
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.ProvideTextStyle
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
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asAndroidPath
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.rememberGraphicsLayer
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
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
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
    modifier: Modifier = Modifier,
    secondaryTint: Color = Color.Unspecified,
    isPlaying: Boolean = false
) {
    val isDark = LocalAriaDarkTheme.current
    val baseColor = MaterialTheme.colorScheme.background
    val resolvedSecondary = if (secondaryTint != Color.Unspecified) {
        secondaryTint
    } else if (isDark) {
        Color(0xFF38BDF8)
    } else {
        Color(0xFF60A5FA)
    }

    val animAccent by animateColorAsState(
        targetValue = accentColor,
        animationSpec = tween(durationMillis = 550, easing = FastOutSlowInEasing),
        label = "ambientAccent"
    )
    val animSecondary by animateColorAsState(
        targetValue = resolvedSecondary,
        animationSpec = tween(durationMillis = 550, easing = FastOutSlowInEasing),
        label = "ambientSecondary"
    )
    val playingBoost by animateFloatAsState(
        targetValue = if (isPlaying) 1.24f else 1.0f,
        animationSpec = spring(dampingRatio = 0.85f, stiffness = Spring.StiffnessLow),
        label = "ambientPlayingBoost"
    )

    val orb1 = animAccent.copy(alpha = (if (isDark) 0.25f else 0.16f) * playingBoost)
    val orb2 = animSecondary.copy(alpha = (if (isDark) 0.18f else 0.14f) * playingBoost)
    val orb3 = (if (isDark) Color(0xFFA855F7) else Color(0xFFC084FC)).copy(
        alpha = (if (isDark) 0.16f else 0.12f) * playingBoost
    )
    val orb4 = lerp(animAccent, animSecondary, 0.45f).copy(
        alpha = (if (isDark) 0.13f else 0.10f) * playingBoost
    )

    Canvas(
        modifier = modifier
            .fillMaxSize()
            .background(baseColor)
    ) {
        val w = size.width
        val h = size.height
        if (w <= 0f || h <= 0f) return@Canvas

        // Orb 1: Primary luminous top-left elliptical wash
        withTransform({
            scale(scaleX = 1.15f, scaleY = 0.88f, pivot = Offset(w * 0.18f, h * 0.14f))
        }) {
            drawRect(
                brush = Brush.radialGradient(
                    colors = listOf(orb1, Color.Transparent),
                    center = Offset(w * 0.18f, h * 0.14f),
                    radius = w * 0.82f
                )
            )
        }
        // Orb 2: Secondary atmospheric upper-right sky/album tint
        withTransform({
            scale(scaleX = 0.92f, scaleY = 1.18f, pivot = Offset(w * 0.86f, h * 0.30f))
        }) {
            drawRect(
                brush = Brush.radialGradient(
                    colors = listOf(orb2, Color.Transparent),
                    center = Offset(w * 0.86f, h * 0.30f),
                    radius = w * 0.76f
                )
            )
        }
        // Orb 3: Deep lower-left violet/indigo anchor glow
        drawRect(
            brush = Brush.radialGradient(
                colors = listOf(orb3, Color.Transparent),
                center = Offset(w * 0.28f, h * 0.84f),
                radius = w * 0.88f
            )
        )
        // Orb 4: Soft lower-right harmonic bridge orb
        withTransform({
            scale(scaleX = 1.2f, scaleY = 0.85f, pivot = Offset(w * 0.78f, h * 0.76f))
        }) {
            drawRect(
                brush = Brush.radialGradient(
                    colors = listOf(orb4, Color.Transparent),
                    center = Offset(w * 0.78f, h * 0.76f),
                    radius = w * 0.72f
                )
            )
        }
    }
}

@Immutable
data class LiquidTabItem(
    val id: String,
    val label: String,
    val icon: ImageVector
)

/**
 * Shared crystal lens pill renderer used by [LiquidGlassBottomTabs] and [LiquidGlassSegmentedControl].
 */
private fun DrawScope.drawCrystalLensPill(
    dx: Float,
    dy: Float,
    drawW: Float,
    drawH: Float,
    curPress: Float,
    isDark: Boolean,
    pillLightDir: Offset,
    pillCoords: LayoutCoordinates?,
    combinedBackdrop: LiquidBackdrop?,
    pillGlassLayer: GraphicsLayer,
    pillLensCache33: LiquidLensEffectCache?,
    pillBloomShader: RuntimeShader?,
    pillBloomPaint: AndroidPaint,
    refractionHMax: Float,
    refractionAmtMax: Float,
    chromaticAberration: Float,
    restPillColor: Color
) {
    val cornerR = min(drawW, drawH) * 0.5f
    val pillCenter = Offset(dx + drawW * 0.5f, dy + drawH * 0.5f)
    val strokePx = 1.dp.toPx()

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

    if (curPress > 0.01f && combinedBackdrop != null && pillCoords != null && pillCoords.isAttached &&
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    ) {
        val rH = refractionHMax * curPress
        val rAmt = refractionAmtMax * curPress
        val pad = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            rAmt * (1f + chromaticAberration.coerceAtLeast(0f))
        } else {
            0f
        }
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
                        drawSourceAt(pillCoords, pad)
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
                chromaticAberration = chromaticAberration,
                saturation = 1.18f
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

    clipPath(pillPath) {
        drawRect(restPillColor.copy(alpha = restPillColor.alpha * (1f - curPress)))
        if (curPress > 0.005f) {
            drawRect(Color.Black.copy(alpha = 0.03f * curPress))
            // Soft top inner catchlight on lifted crystal lens
            drawRect(
                Brush.verticalGradient(
                    colors = listOf(
                        Color.White.copy(alpha = (if (isDark) 0.16f else 0.34f) * curPress),
                        Color.Transparent
                    ),
                    startY = dy,
                    endY = dy + drawH * 0.55f
                )
            )
        }
    }

    if (curPress > 0.01f) {
        val rimAlpha = curPress * (if (isDark) 0.62f else 0.96f)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && pillBloomShader != null) {
            pillBloomShader.setFloatUniform("halfView", pillCenter.x, pillCenter.y)
            pillBloomShader.setFloatUniform("highlightAlpha", rimAlpha)
            pillBloomShader.setColorUniform("strokeColor", android.graphics.Color.WHITE)
            pillBloomShader.setFloatUniform("strokeAlphaMul", 0.14f)
            pillBloomShader.setFloatUniform("lightDir1", pillLightDir.x, pillLightDir.y, -0.05f)
            pillBloomShader.setColorUniform("lightColor1", android.graphics.Color.WHITE)
            pillBloomShader.setFloatUniform("lightIntensity1", 1f)
            pillBloomShader.setFloatUniform("lightDir2", 0f, 1f, -0.5f)
            pillBloomShader.setColorUniform("lightColor2", android.graphics.Color.WHITE)
            pillBloomShader.setFloatUniform("lightIntensity2", 0.45f)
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
    } else {
        // Subtle resting edge catchlight on selected indicator
        drawPath(
            path = pillPath,
            brush = Brush.verticalGradient(
                colors = listOf(
                    Color.White.copy(alpha = if (isDark) 0.14f else 0.55f),
                    Color.Transparent
                ),
                startY = dy,
                endY = dy + drawH
            ),
            style = Stroke(width = 0.75.dp.toPx())
        )
    }
}

/**
 * LiquidTab-parity floating Liquid Glass bottom navigation pill:
 * - Continuous squircle capsule (`BottomBarSquircleShape`) with soft drop shadow
 * - Backdrop -> 1.5x Vibrancy -> 2.5dp GPU Gaussian Blur -> 24dp/24dp AGSL edge lens refraction
 * - Gravity-rotated specular rim highlight (`rememberDeviceTilt`)
 * - Touch-point `InteractiveHighlight` additive bloom + velocity-driven damped jelly deformation
 * - CombinedBackdrop (`rootBackdrop` + magnified `tabsBackdrop`) sliding crystal indicator pill
 *   with press/drag lift, 7-band chromatic dispersion (0.65f), and dual-peak bloom rim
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
    val scope = rememberCoroutineScope()

    val barHeightDp = 58.dp
    val indicatorHeightDp = 50.dp
    val barShape = remember { BottomBarSquircleShape(CornerSize(29.dp), smoothing = 0.6f) }

    val configuredFill = if (isDark) Color(0xFF1F212B) else Color.White
    val configuredAlpha = if (backdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) 0.42f else 0.82f

    val tabsBackdrop = rememberLayerBackdrop()
    val combinedBackdrop = remember(backdrop, tabsBackdrop) {
        if (backdrop != null) CombinedLayerBackdrop(backdrop, tabsBackdrop) else tabsBackdrop
    }
    val barHighlightState = rememberInteractiveHighlightState()

    var slotWidthPx by remember { mutableFloatStateOf(0f) }
    var dragIndex by remember { mutableFloatStateOf(selectedIndex.toFloat()) }
    var dragging by remember { mutableStateOf(false) }
    var pressedIndex by remember { mutableStateOf<Int?>(null) }
    val dragVelocity = remember { Animatable(0f) }

    LaunchedEffect(selectedIndex) {
        if (!dragging) dragIndex = selectedIndex.toFloat()
    }

    val pressProgress by animateFloatAsState(
        targetValue = if (dragging || pressedIndex != null) 1f else 0f,
        animationSpec = spring(dampingRatio = 0.68f, stiffness = 380f),
        label = "liquidTabPress"
    )
    val settledIndex by animateFloatAsState(
        targetValue = if (dragging) dragIndex else (pressedIndex ?: selectedIndex).toFloat(),
        animationSpec = spring(dampingRatio = 0.62f, stiffness = 460f),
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
                    ambientColor = Color.Black.copy(alpha = if (isDark) 0.18f else 0.16f),
                    spotColor = Color.Black.copy(alpha = if (isDark) 0.24f else 0.20f)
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
                    drawShadow = false,
                    depthEffect = 0.2f,
                    innerGlowAlpha = 1f
                )
                .interactiveHighlight(
                    state = barHighlightState,
                    shape = barShape,
                    enableJelly = false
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
                            scope.launch {
                                dragVelocity.animateTo(
                                    0f,
                                    spring(dampingRatio = 0.62f, stiffness = 420f)
                                )
                            }
                        },
                        onDragEnd = {
                            val target = dragIndex.roundToInt().coerceIn(0, count - 1)
                            dragging = false
                            dragIndex = target.toFloat()
                            scope.launch {
                                dragVelocity.animateTo(
                                    0f,
                                    spring(dampingRatio = 0.62f, stiffness = 420f)
                                )
                            }
                            if (target != selectedIndex) {
                                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            }
                            currentOnSelect(target)
                        }
                    ) { change, dragAmount ->
                        change.consume()
                        dragIndex = (dragIndex + dragAmount / slotWidthPx).coerceIn(0f, (count - 1).toFloat())
                        val normVel = (dragAmount / slotWidthPx).coerceIn(-0.45f, 0.45f)
                        scope.launch {
                            dragVelocity.snapTo(normVel)
                        }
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

        // Invisible magnified tab layer sampled by the lifted crystal lens pill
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

        // Sliding refractive & dispersive crystal indicator pill with damped jelly stretch
        if (slotWidthPx > 0f) {
            val refractionHMax = with(density) { 10.dp.toPx() }
            val refractionAmtMax = with(density) { 14.dp.toPx() }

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
                        val jellyStretch = abs(dragVelocity.value)
                        @Suppress("UNUSED_EXPRESSION")
                        dragIndex
                        @Suppress("UNUSED_EXPRESSION")
                        selectedIndex
                        @Suppress("UNUSED_EXPRESSION")
                        tabs

                        val pillBaseW = slotWidthPx
                        val pillBaseH = size.height
                        val scaleX = 1f + 0.22f * curPress + jellyStretch * 0.24f
                        val scaleY = (1f + 0.34f * curPress - jellyStretch * 0.12f).coerceAtLeast(0.85f)
                        val drawW = pillBaseW * scaleX
                        val drawH = pillBaseH * scaleY
                        val pillX = curIndex * slotWidthPx
                        val dx = pillX + (pillBaseW - drawW) * 0.5f
                        val dy = (pillBaseH - drawH) * 0.5f

                        drawCrystalLensPill(
                            dx = dx,
                            dy = dy,
                            drawW = drawW,
                            drawH = drawH,
                            curPress = curPress,
                            isDark = isDark,
                            pillLightDir = pillLightDir,
                            pillCoords = pillCoords,
                            combinedBackdrop = combinedBackdrop,
                            pillGlassLayer = pillGlassLayer,
                            pillLensCache33 = pillLensCache33,
                            pillBloomShader = pillBloomShader,
                            pillBloomPaint = pillBloomPaint,
                            refractionHMax = refractionHMax,
                            refractionAmtMax = refractionAmtMax,
                            chromaticAberration = 0.65f,
                            restPillColor = if (isDark) Color.White.copy(alpha = 0.12f) else Color.Black.copy(alpha = 0.08f)
                        )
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
 * iOS 27 Liquid Glass segmented control with continuous squircle capsule, sliding lifted glass
 * lens pill indicator, horizontal drag support, optional backdrop refraction, and InteractiveHighlight.
 */
@Composable
fun <T> LiquidGlassSegmentedControl(
    items: List<Pair<T, String>>,
    selected: T,
    onSelect: (T) -> Unit,
    modifier: Modifier = Modifier,
    backdrop: LiquidBackdrop? = LocalLiquidBackdrop.current,
    height: Dp = 38.dp
) {
    if (items.isEmpty()) return

    val count = items.size
    val selectedIndex = items.indexOfFirst { it.first == selected }.coerceAtLeast(0)
    val isDark = LocalAriaDarkTheme.current
    val haptics = LocalHapticFeedback.current
    val currentOnSelect by rememberUpdatedState(onSelect)
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()

    val outerShape = remember(height) { BottomBarSquircleShape(CornerSize(height / 2), smoothing = 0.6f) }
    val outerFill = if (isDark) Color(0xFF1A1E2B).copy(alpha = 0.56f) else Color(0xFFE6ECF7).copy(alpha = 0.72f)
    val selectedTextColor = MaterialTheme.colorScheme.onSurface
    val unselectedTextColor = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.82f)

    val segmentsBackdrop = rememberLayerBackdrop()
    val combinedBackdrop = remember(backdrop, segmentsBackdrop) {
        if (backdrop != null) CombinedLayerBackdrop(backdrop, segmentsBackdrop) else segmentsBackdrop
    }
    val highlightState = rememberInteractiveHighlightState()

    var slotWidthPx by remember { mutableFloatStateOf(0f) }
    var dragIndex by remember { mutableFloatStateOf(selectedIndex.toFloat()) }
    var dragging by remember { mutableStateOf(false) }
    var pressedIndex by remember { mutableStateOf<Int?>(null) }
    val dragVelocity = remember { Animatable(0f) }

    LaunchedEffect(selectedIndex) {
        if (!dragging) dragIndex = selectedIndex.toFloat()
    }

    val pressProgress by animateFloatAsState(
        targetValue = if (dragging || pressedIndex != null) 1f else 0f,
        animationSpec = spring(dampingRatio = 0.66f, stiffness = 420f),
        label = "segmentPress"
    )
    val settledIndex by animateFloatAsState(
        targetValue = if (dragging) dragIndex else (pressedIndex ?: selectedIndex).toFloat(),
        animationSpec = spring(dampingRatio = 0.64f, stiffness = 480f),
        label = "segmentSelection"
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

    val barModifier = if (backdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        Modifier.liquidGlass(
            backdrop = backdrop,
            shape = outerShape,
            blurRadius = 4.dp,
            refractionHeight = 12.dp,
            refractionAmount = 14.dp,
            tint = outerFill,
            highlightAlpha = if (isDark) 0.85f else 1f,
            drawShadow = false,
            depthEffect = 0.12f
        )
    } else {
        Modifier.liquidGlassSurface(
            shape = outerShape,
            tint = outerFill,
            highlightAlpha = if (isDark) 0.85f else 1f
        )
    }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(height),
        contentAlignment = Alignment.CenterStart
    ) {
        // Outer glass track
        Box(
            modifier = Modifier
                .fillMaxSize()
                .onGloballyPositioned {
                    val innerPx = (it.size.width - with(density) { 6.dp.roundToPx() }).coerceAtLeast(1)
                    slotWidthPx = innerPx / count.toFloat()
                }
                .then(barModifier)
                .interactiveHighlight(
                    state = highlightState,
                    shape = outerShape,
                    enableJelly = false
                )
                .pointerInput(count, slotWidthPx, items) {
                    if (slotWidthPx <= 0f) return@pointerInput
                    detectHorizontalDragGestures(
                        onDragStart = { offset ->
                            dragging = true
                            val padPx = with(density) { 3.dp.toPx() }
                            dragIndex = ((offset.x - padPx) / slotWidthPx).coerceIn(0f, (count - 1).toFloat())
                        },
                        onDragCancel = {
                            dragging = false
                            dragIndex = selectedIndex.toFloat()
                            scope.launch {
                                dragVelocity.animateTo(0f, spring(dampingRatio = 0.62f, stiffness = 420f))
                            }
                        },
                        onDragEnd = {
                            val target = dragIndex.roundToInt().coerceIn(0, count - 1)
                            dragging = false
                            dragIndex = target.toFloat()
                            scope.launch {
                                dragVelocity.animateTo(0f, spring(dampingRatio = 0.62f, stiffness = 420f))
                            }
                            if (target != selectedIndex) {
                                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                currentOnSelect(items[target].first)
                            }
                        }
                    ) { change, dragAmount ->
                        change.consume()
                        dragIndex = (dragIndex + dragAmount / slotWidthPx).coerceIn(0f, (count - 1).toFloat())
                        val normVel = (dragAmount / slotWidthPx).coerceIn(-0.45f, 0.45f)
                        scope.launch { dragVelocity.snapTo(normVel) }
                    }
                }
        )

        // Magnified label backdrop layer for crystal lens refraction
        Row(
            modifier = Modifier
                .fillMaxSize()
                .recordBackdropOnly(segmentsBackdrop) {
                    @Suppress("UNUSED_EXPRESSION")
                    pressProgress
                    @Suppress("UNUSED_EXPRESSION")
                    settledIndex
                    @Suppress("UNUSED_EXPRESSION")
                    selectedIndex
                    @Suppress("UNUSED_EXPRESSION")
                    items
                }
                .padding(3.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            items.forEachIndexed { idx, (_, label) ->
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .graphicsLayer {
                            val s = 1f + 0.12f * pressProgress
                            scaleX = s
                            scaleY = s
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = label,
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = FontWeight.SemiBold,
                        color = selectedTextColor,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(horizontal = 8.dp)
                    )
                }
            }
        }

        // Sliding lifted crystal lens pill indicator (drawn behind labels so labels stay crisp)
        if (slotWidthPx > 0f) {
            val refractionHMax = with(density) { 8.dp.toPx() }
            val refractionAmtMax = with(density) { 12.dp.toPx() }

            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(3.dp)
                    .onGloballyPositioned { coords ->
                        if (coords.isAttached) pillCoords = coords
                    }
                    .drawWithContent {
                        if (size.width <= 1f || size.height <= 1f || slotWidthPx <= 1f) return@drawWithContent
                        val curIndex = settledIndex
                        val curPress = pressProgress
                        val jellyStretch = abs(dragVelocity.value)

                        val pillBaseW = slotWidthPx
                        val pillBaseH = size.height
                        val scaleX = 1f + 0.10f * curPress + jellyStretch * 0.18f
                        val scaleY = (1f + 0.14f * curPress - jellyStretch * 0.08f).coerceAtLeast(0.88f)
                        val drawW = pillBaseW * scaleX
                        val drawH = pillBaseH * scaleY
                        val pillX = curIndex * slotWidthPx
                        val dx = pillX + (pillBaseW - drawW) * 0.5f
                        val dy = (pillBaseH - drawH) * 0.5f

                        drawCrystalLensPill(
                            dx = dx,
                            dy = dy,
                            drawW = drawW,
                            drawH = drawH,
                            curPress = curPress,
                            isDark = isDark,
                            pillLightDir = pillLightDir,
                            pillCoords = pillCoords,
                            combinedBackdrop = combinedBackdrop,
                            pillGlassLayer = pillGlassLayer,
                            pillLensCache33 = pillLensCache33,
                            pillBloomShader = pillBloomShader,
                            pillBloomPaint = pillBloomPaint,
                            refractionHMax = refractionHMax,
                            refractionAmtMax = refractionAmtMax,
                            chromaticAberration = 0.5f,
                            restPillColor = if (isDark) {
                                Color.White.copy(alpha = 0.17f)
                            } else {
                                Color.White.copy(alpha = 0.90f)
                            }
                        )
                    }
            )
        }

        // Interactive segment labels
        Row(
            modifier = Modifier
                .fillMaxSize()
                .padding(3.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            items.forEachIndexed { idx, (value, label) ->
                val isSelected = idx == selectedIndex
                val interactionSource = remember(idx, label) { MutableInteractionSource() }
                val pressed by interactionSource.collectIsPressedAsState()
                LaunchedEffect(pressed) {
                    if (pressed) pressedIndex = idx
                    else if (pressedIndex == idx) pressedIndex = null
                }
                val proximity = (1f - abs(settledIndex - idx)).coerceIn(0f, 1f)
                val labelColor by animateColorAsState(
                    targetValue = if (isSelected || proximity > 0.55f) selectedTextColor else unselectedTextColor,
                    label = "segColor_$idx"
                )
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .clickable(
                            interactionSource = interactionSource,
                            indication = null,
                            role = Role.Tab,
                            onClick = {
                                if (!isSelected) {
                                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    currentOnSelect(value)
                                }
                            }
                        ),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = label,
                        style = MaterialTheme.typography.labelLarge,
                        fontWeight = if (isSelected || proximity > 0.55f) FontWeight.SemiBold else FontWeight.Medium,
                        color = labelColor,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.padding(horizontal = 8.dp)
                    )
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
 * iOS 27 floating frosted glass navigation bar designed to float cleanly over edge-to-edge
 * scrolling LazyColumn content, with backdrop refraction, soft bottom fade/hairline, optional
 * leading Back glass pill, title/subtitle, and trailing glass action pills.
 */
@Composable
fun LiquidGlassFloatingTopBar(
    title: String,
    modifier: Modifier = Modifier,
    subtitle: String? = null,
    onBack: (() -> Unit)? = null,
    backdrop: LayerBackdrop? = LocalLiquidBackdrop.current,
    trailing: @Composable RowScope.() -> Unit = {}
) {
    val isDark = LocalAriaDarkTheme.current
    val fillTint = if (isDark) {
        Color(0xFF0E121D).copy(alpha = if (backdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) 0.56f else 0.88f)
    } else {
        Color(0xFFF4F7FD).copy(alpha = if (backdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) 0.58f else 0.90f)
    }
    val hairlineColor = if (isDark) Color.White.copy(alpha = 0.09f) else Color(0xFF0F172A).copy(alpha = 0.08f)

    Column(modifier = modifier.fillMaxWidth()) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .liquidGlass(
                    backdrop = backdrop,
                    shape = RectangleShape,
                    blurRadius = 18.dp,
                    refractionHeight = 8.dp,
                    refractionAmount = 10.dp,
                    tint = fillTint,
                    vibrancySaturation = 1.45f,
                    highlightAlpha = 0.35f,
                    drawShadow = false,
                    innerGlowAlpha = 0.45f
                )
                .statusBarsPadding()
                .padding(horizontal = 16.dp, vertical = 10.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                if (onBack != null) {
                    LiquidGlassIconButton(
                        onClick = onBack,
                        icon = Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = "返回",
                        size = 38.dp,
                        iconSize = 20.dp
                    )
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = title,
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold,
                        letterSpacing = (-0.4).sp,
                        color = MaterialTheme.colorScheme.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    if (!subtitle.isNullOrBlank()) {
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
        // Soft bottom edge hairline + feather fade over scrolling content
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(0.6.dp)
                .background(hairlineColor)
        )
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(10.dp)
                .background(
                    Brush.verticalGradient(
                        colors = listOf(
                            fillTint.copy(alpha = fillTint.alpha * 0.35f),
                            Color.Transparent
                        )
                    )
                )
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
 * Interactive Liquid Glass pill button with tactile spring scale, finger-tracked specular bloom,
 * and damped jelly physics (replacing flat Material Button).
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
    val pillShape = remember { BottomBarSquircleShape(CornerSize(22.dp), smoothing = 0.6f) }

    val fillTint = when {
        tint != Color.Unspecified -> tint
        accent && enabled -> primary.copy(alpha = if (isDark) 0.80f else 0.92f)
        accent && !enabled -> primary.copy(alpha = 0.30f)
        isDark -> Color.White.copy(alpha = if (enabled) 0.11f else 0.05f)
        else -> Color.White.copy(alpha = if (enabled) 0.82f else 0.45f)
    }

    val contentColor = when {
        accent -> Color.White.copy(alpha = if (enabled) 1f else 0.65f)
        else -> MaterialTheme.colorScheme.onSurface.copy(alpha = if (enabled) 1f else 0.45f)
    }

    Row(
        modifier = modifier
            .defaultMinSize(minHeight = 38.dp)
            .then(
                if (enabled) {
                    Modifier.liquidPressEffect(
                        state = pressState,
                        shape = pillShape,
                        highlightColor = if (accent) Color.White else Color.Unspecified
                    )
                } else {
                    Modifier
                }
            )
            .clip(pillShape)
            .liquidGlassSurface(
                shape = pillShape,
                tint = fillTint,
                highlightAlpha = if (accent) 1.22f else 1.0f
            )
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(contentPadding),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically
    ) {
        ProvideTextStyle(
            MaterialTheme.typography.labelLarge.copy(
                fontWeight = FontWeight.SemiBold,
                color = contentColor
            )
        ) {
            CompositionLocalProvider(LocalContentColor provides contentColor) {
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
        else -> Color.White.copy(alpha = 0.76f)
    }
    val iconColor = when {
        tint != Color.Unspecified -> tint
        highlighted -> accent
        else -> MaterialTheme.colorScheme.onSurface
    }

    Box(
        modifier = modifier
            .size(size)
            .liquidPressEffect(
                state = pressState,
                shape = CircleShape,
                highlightColor = if (highlighted) accent else Color.Unspecified
            )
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
 * Sleek pill filter chip inspired by Kyant0 / iOS 27 glass capsules with InteractiveHighlight bloom.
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
    val chipShape = remember { BottomBarSquircleShape(CornerSize(18.dp), smoothing = 0.6f) }

    val fill by animateColorAsState(
        targetValue = when {
            selected -> selectedTint.copy(alpha = if (isDark) 0.30f else 0.18f)
            isDark -> Color.White.copy(alpha = 0.08f)
            else -> Color.White.copy(alpha = 0.72f)
        },
        label = "chipFill"
    )
    val textColor by animateColorAsState(
        targetValue = if (selected) selectedTint else MaterialTheme.colorScheme.onSurface.copy(alpha = 0.85f),
        label = "chipText"
    )

    Row(
        modifier = modifier
            .liquidPressEffect(
                state = pressState,
                shape = chipShape,
                highlightColor = if (selected) selectedTint else Color.Unspecified
            )
            .clip(chipShape)
            .liquidGlassSurface(
                shape = chipShape,
                tint = fill,
                highlightAlpha = if (selected) 1.24f else 0.92f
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
 * Supports both tap and horizontal drag with continuous fraction tracking and morphing lens thumb.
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
    val density = LocalDensity.current
    val accent = MaterialTheme.colorScheme.primary
    val currentChecked by rememberUpdatedState(checked)
    val currentOnChange by rememberUpdatedState(onCheckedChange)

    val trackWidth = 52.dp
    val trackHeight = 30.dp
    val thumbSize = 24.dp
    val trackPadding = 3.dp
    val travelPx = with(density) { (trackWidth - thumbSize - trackPadding * 2).toPx().coerceAtLeast(1f) }

    var isPressed by remember { mutableStateOf(false) }
    var isDragging by remember { mutableStateOf(false) }
    var dragFraction by remember { mutableFloatStateOf(if (checked) 1f else 0f) }

    LaunchedEffect(checked) {
        if (!isDragging) {
            dragFraction = if (checked) 1f else 0f
        }
    }

    val animatedFraction by animateFloatAsState(
        targetValue = if (isDragging) dragFraction else if (checked) 1f else 0f,
        animationSpec = spring(dampingRatio = 0.66f, stiffness = Spring.StiffnessMedium),
        label = "switchFraction"
    )
    val lensProgress by animateFloatAsState(
        targetValue = if (enabled && (isPressed || isDragging)) 1f else 0f,
        animationSpec = spring(dampingRatio = 0.58f, stiffness = 420f),
        label = "switchLens"
    )

    val offTrackColor = if (isDark) Color.White.copy(alpha = 0.16f) else Color(0xFF0F172A).copy(alpha = 0.14f)
    val onTrackColor = accent.copy(alpha = if (enabled) 0.90f else 0.40f)
    val trackColor = lerp(offTrackColor, onTrackColor, animatedFraction)

    val thumbScaleX = 1f + 0.24f * lensProgress
    val thumbScaleY = 1f + 0.12f * lensProgress
    val thumbTint = lerp(
        Color.White.copy(alpha = if (enabled) 0.96f else 0.65f),
        Color.White.copy(alpha = if (enabled) 0.62f else 0.45f),
        lensProgress
    )

    Box(
        modifier = modifier
            .size(width = trackWidth, height = trackHeight)
            .clip(CircleShape)
            .liquidGlassSurface(
                shape = CircleShape,
                tint = trackColor,
                highlightAlpha = 0.85f + 0.35f * animatedFraction
            )
            .pointerInput(enabled, travelPx) {
                if (!enabled) return@pointerInput
                val touchSlop = viewConfiguration.touchSlop
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val startChecked = currentChecked
                    val startFraction = if (startChecked) 1f else 0f
                    var totalDx = 0f
                    var dragged = false
                    isPressed = true
                    dragFraction = startFraction
                    try {
                        while (true) {
                            val event = awaitPointerEvent()
                            val change = event.changes.firstOrNull { it.id == down.id }
                                ?: event.changes.firstOrNull()
                                ?: break
                            if (!change.pressed) {
                                break
                            }
                            val dx = change.position.x - change.previousPosition.x
                            totalDx += dx
                            if (!dragged && abs(totalDx) > touchSlop) {
                                dragged = true
                                isDragging = true
                            }
                            if (dragged) {
                                change.consume()
                                dragFraction = (startFraction + totalDx / travelPx).coerceIn(0f, 1f)
                            }
                        }
                        if (dragged) {
                            val next = dragFraction >= 0.5f
                            if (next != startChecked) {
                                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                currentOnChange(next)
                            }
                        } else {
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            currentOnChange(!startChecked)
                        }
                    } finally {
                        isPressed = false
                        isDragging = false
                    }
                }
            },
        contentAlignment = Alignment.CenterStart
    ) {
        Box(
            modifier = Modifier
                .padding(horizontal = trackPadding)
                .offset { IntOffset((animatedFraction * travelPx).roundToInt(), 0) }
                .size(thumbSize)
                .graphicsLayer {
                    scaleX = thumbScaleX
                    scaleY = thumbScaleY
                }
                .shadow(
                    elevation = (2f + 4f * lensProgress).dp,
                    shape = CircleShape,
                    clip = false,
                    ambientColor = Color.Black.copy(alpha = 0.18f),
                    spotColor = Color.Black.copy(alpha = 0.24f)
                )
                .liquidGlassSurface(
                    shape = CircleShape,
                    tint = thumbTint,
                    highlightAlpha = 1.35f + 0.45f * lensProgress,
                    borderWidth = (0.8f + 0.35f * lensProgress).dp
                )
        )
    }
}

/**
 * Continuous refractive-pill Slider inspired by Kyant0/AndroidLiquidGlass LiquidSlider
 * (sleek 7dp bevel glass track + morphing capsule pearl -> translucent glass lens pill thumb).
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

    val thumbWidth by animateDpAsState(
        targetValue = if (isDragging) 28.dp else 20.dp,
        animationSpec = spring(dampingRatio = 0.62f, stiffness = 420f),
        label = "sliderThumbW"
    )
    val thumbHeight by animateDpAsState(
        targetValue = if (isDragging) 22.dp else 16.dp,
        animationSpec = spring(dampingRatio = 0.62f, stiffness = 420f),
        label = "sliderThumbH"
    )
    val dragProgress by animateFloatAsState(
        targetValue = if (isDragging) 1f else 0f,
        animationSpec = spring(dampingRatio = 0.68f, stiffness = 400f),
        label = "sliderDragProg"
    )

    BoxWithConstraints(
        modifier = modifier
            .fillMaxWidth()
            .height(32.dp)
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
        val trackHeight = 7.dp
        val maxW = with(density) { (maxWidth - thumbWidth).toPx().coerceAtLeast(0f) }

        // Background glass track with subtle inner bevel
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(trackHeight)
                .clip(CircleShape)
                .liquidGlassSurface(
                    shape = CircleShape,
                    tint = if (isDark) Color.White.copy(alpha = 0.13f) else Color(0xFF0F172A).copy(alpha = 0.11f),
                    highlightAlpha = 0.7f,
                    borderWidth = 0.65.dp,
                    innerGlow = false
                )
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(fraction)
                    .fillMaxHeight()
                    .clip(CircleShape)
                    .background(
                        Brush.horizontalGradient(
                            colors = listOf(
                                activeColor.copy(alpha = 0.78f),
                                lerp(activeColor, Color.White, 0.12f)
                            )
                        )
                    )
            )
        }

        // Morphing capsule pearl -> translucent glass lens pill thumb
        val thumbTint = lerp(
            Color.White.copy(alpha = if (enabled) 0.96f else 0.55f),
            lerp(Color.White, activeColor, 0.14f).copy(alpha = if (enabled) 0.68f else 0.45f),
            dragProgress
        )
        Box(
            modifier = Modifier
                .offset { IntOffset((fraction * maxW).roundToInt(), 0) }
                .size(width = thumbWidth, height = thumbHeight)
                .shadow(
                    elevation = (3f + 5f * dragProgress).dp,
                    shape = CircleShape,
                    clip = false,
                    ambientColor = Color.Black.copy(alpha = 0.20f),
                    spotColor = Color.Black.copy(alpha = 0.26f)
                )
                .liquidGlassSurface(
                    shape = CircleShape,
                    tint = thumbTint,
                    highlightAlpha = 1.4f + 0.35f * dragProgress,
                    borderWidth = (0.95f + 0.3f * dragProgress).dp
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
 * Frosted Liquid Glass modal dialog replacing Material3 AlertDialog.
 */
@Composable
fun LiquidGlassDialog(
    onDismissRequest: () -> Unit,
    title: String,
    message: String,
    confirmLabel: String = "确认",
    dismissLabel: String = "取消",
    destructive: Boolean = false,
    onConfirm: () -> Unit
) {
    val isDark = LocalAriaDarkTheme.current
    val backdrop = LocalLiquidBackdrop.current
    val dialogShape = remember { BottomBarSquircleShape(CornerSize(28.dp), smoothing = 0.6f) }
    val fillTint = if (isDark) {
        Color(0xFF171B28).copy(alpha = if (backdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) 0.74f else 0.94f)
    } else {
        Color(0xFFF9FBFF).copy(alpha = if (backdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) 0.78f else 0.96f)
    }

    Dialog(
        onDismissRequest = onDismissRequest,
        properties = DialogProperties(usePlatformDefaultWidth = false)
    ) {
        Box(
            modifier = Modifier
                .padding(horizontal = 28.dp)
                .widthIn(max = 360.dp)
                .fillMaxWidth()
                .liquidGlass(
                    backdrop = backdrop,
                    shape = dialogShape,
                    blurRadius = 22.dp,
                    refractionHeight = 16.dp,
                    refractionAmount = 16.dp,
                    tint = fillTint,
                    depthEffect = 0.35f,
                    chromaticAberration = 0.25f
                )
                .padding(horizontal = 22.dp, vertical = 20.dp)
        ) {
            Column(
                modifier = Modifier.fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.Bold,
                    color = MaterialTheme.colorScheme.onSurface
                )
                Text(
                    text = message,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
                Spacer(Modifier.height(4.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    LiquidGlassButton(
                        onClick = onDismissRequest,
                        modifier = Modifier.weight(1f)
                    ) {
                        Text(dismissLabel)
                    }
                    LiquidGlassButton(
                        onClick = {
                            onConfirm()
                            onDismissRequest()
                        },
                        accent = !destructive,
                        tint = if (destructive) {
                            Color(0xFFFF453A).copy(alpha = if (isDark) 0.86f else 0.92f)
                        } else {
                            Color.Unspecified
                        },
                        modifier = Modifier.weight(1f)
                    ) {
                        Text(
                            text = confirmLabel,
                            color = Color.White
                        )
                    }
                }
            }
        }
    }
}

/**
 * Frosted glass capsule progress bar supporting both determinate progress and smooth indeterminate shimmer.
 */
@Composable
fun LiquidGlassProgressBar(
    progress: Float? = null,
    modifier: Modifier = Modifier,
    accentColor: Color = MaterialTheme.colorScheme.primary
) {
    val isDark = LocalAriaDarkTheme.current
    val trackTint = if (isDark) Color.White.copy(alpha = 0.13f) else Color(0xFF0F172A).copy(alpha = 0.10f)

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(6.dp)
            .clip(CircleShape)
            .liquidGlassSurface(
                shape = CircleShape,
                tint = trackTint,
                highlightAlpha = 0.85f,
                borderWidth = 0.65.dp,
                innerGlow = false
            )
    ) {
        if (progress != null) {
            val animProgress by animateFloatAsState(
                targetValue = progress.coerceIn(0f, 1f),
                animationSpec = spring(dampingRatio = 0.88f, stiffness = Spring.StiffnessMediumLow),
                label = "glassProgress"
            )
            Box(
                modifier = Modifier
                    .fillMaxWidth(animProgress)
                    .fillMaxHeight()
                    .clip(CircleShape)
                    .background(
                        Brush.horizontalGradient(
                            colors = listOf(
                                accentColor.copy(alpha = 0.78f),
                                lerp(accentColor, Color.White, 0.16f)
                            )
                        )
                    )
            )
        } else {
            val transition = rememberInfiniteTransition(label = "glassProgressIndeterminate")
            val phase by transition.animateFloat(
                initialValue = -0.35f,
                targetValue = 1.35f,
                animationSpec = infiniteRepeatable(
                    animation = tween(durationMillis = 1250, easing = LinearEasing),
                    repeatMode = RepeatMode.Restart
                ),
                label = "glassProgressPhase"
            )
            Canvas(modifier = Modifier.fillMaxSize()) {
                val w = size.width
                val h = size.height
                if (w <= 0f || h <= 0f) return@Canvas
                val segW = w * 0.38f
                val centerX = phase * w
                drawRect(
                    brush = Brush.horizontalGradient(
                        colors = listOf(
                            Color.Transparent,
                            accentColor.copy(alpha = 0.85f),
                            lerp(accentColor, Color.White, 0.25f),
                            accentColor.copy(alpha = 0.85f),
                            Color.Transparent
                        ),
                        startX = centerX - segW * 0.5f,
                        endX = centerX + segW * 0.5f
                    )
                )
            }
        }
    }
}

/**
 * iOS 26/27 Settings squircle icon badge with luminous gradient fill and crisp white icon.
 */
@Composable
fun LiquidGlassBadgeIcon(
    icon: ImageVector,
    tint: Color,
    modifier: Modifier = Modifier,
    size: Dp = 30.dp
) {
    val badgeShape = remember(size) {
        val corner = if (size == 30.dp) 9.dp else (size * 0.30f)
        BottomBarSquircleShape(CornerSize(corner), smoothing = 0.6f)
    }
    val topColor = lerp(tint, Color.White, 0.22f)
    val bottomColor = lerp(tint, Color.Black, 0.14f)

    Box(
        modifier = modifier
            .size(size)
            .clip(badgeShape)
            .background(
                Brush.verticalGradient(
                    colors = listOf(topColor, tint, bottomColor)
                )
            )
            .drawWithContent {
                drawContent()
                val outline = badgeShape.createOutline(this.size, layoutDirection, this)
                val path = buildOutlinePath(outline)
                clipPath(path) {
                    drawRect(
                        Brush.verticalGradient(
                            colors = listOf(
                                Color.White.copy(alpha = 0.28f),
                                Color.Transparent
                            ),
                            startY = 0f,
                            endY = this.size.height * 0.5f
                        )
                    )
                }
                drawPath(
                    path = path,
                    brush = Brush.verticalGradient(
                        colors = listOf(
                            Color.White.copy(alpha = 0.45f),
                            Color.White.copy(alpha = 0.08f)
                        )
                    ),
                    style = Stroke(width = 0.75.dp.toPx())
                )
            },
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = Color.White,
            modifier = Modifier.size(size * 0.58f)
        )
    }
}

/**
 * Continuous top-only squircle shape for iOS 27 ModalBottomSheet surfaces.
 */
private class TopSquircleShape(
    private val cornerRadius: Dp,
    private val smoothing: Float = 0.6f
) : Shape {
    override fun createOutline(
        size: Size,
        layoutDirection: LayoutDirection,
        density: Density
    ): Outline {
        val w = size.width
        val h = size.height
        val r = with(density) { cornerRadius.toPx() }
        val strength = smoothing.coerceIn(0f, 1f)
        val extent = (r * (1f + 0.2f * strength))
            .coerceAtLeast(0f)
            .coerceAtMost(min(w, h) * 0.5f)
        if (extent <= 0f) {
            return Outline.Rectangle(androidx.compose.ui.geometry.Rect(0f, 0f, w, h))
        }
        val control = extent * (0.448f - 0.182f * strength)
        val path = Path().apply {
            moveTo(extent, 0f)
            lineTo(w - extent, 0f)
            cubicTo(w - control, 0f, w, control, w, extent)
            lineTo(w, h)
            lineTo(0f, h)
            lineTo(0f, extent)
            cubicTo(0f, control, control, 0f, extent, 0f)
            close()
        }
        return Outline.Generic(path)
    }
}

/**
 * Translucent Liquid Glass bottom sheet replacing opaque MD3 sheet chrome.
 * Uses continuous squircle top corners (28dp), top inner glass highlight rim, and crisp drag pill.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LiquidGlassBottomSheet(
    onDismissRequest: () -> Unit,
    content: @Composable ColumnScope.() -> Unit
) {
    val isDark = LocalAriaDarkTheme.current
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val sheetShape = remember { TopSquircleShape(cornerRadius = 28.dp, smoothing = 0.6f) }
    val sheetContainerColor = if (isDark) {
        Color(0xFF111522).copy(alpha = 0.92f)
    } else {
        Color(0xFFF9FBFF).copy(alpha = 0.94f)
    }

    ModalBottomSheet(
        onDismissRequest = onDismissRequest,
        sheetState = sheetState,
        shape = sheetShape,
        containerColor = sheetContainerColor,
        contentColor = MaterialTheme.colorScheme.onSurface,
        scrimColor = Color.Black.copy(alpha = 0.46f),
        dragHandle = {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .drawWithContent {
                        // Top inner glass highlight rim across sheet top contour
                        drawRect(
                            brush = Brush.verticalGradient(
                                colors = listOf(
                                    Color.White.copy(alpha = if (isDark) 0.14f else 0.72f),
                                    Color.Transparent
                                ),
                                startY = 0f,
                                endY = 2.dp.toPx()
                            )
                        )
                        drawContent()
                    },
                contentAlignment = Alignment.Center
            ) {
                Box(
                    modifier = Modifier
                        .padding(top = 12.dp, bottom = 6.dp)
                        .size(width = 40.dp, height = 4.dp)
                        .clip(CircleShape)
                        .background(
                            if (isDark) Color.White.copy(alpha = 0.30f) else Color(0xFF0F172A).copy(alpha = 0.22f)
                        )
                )
            }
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
