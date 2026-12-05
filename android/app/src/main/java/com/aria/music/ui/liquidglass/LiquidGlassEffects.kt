package com.aria.music.ui.liquidglass

import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.RuntimeShader
import android.graphics.Shader
import android.os.Build
import androidx.annotation.RequiresApi
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.asComposeRenderEffect
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.aria.music.ui.theme.LocalAriaDarkTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin

/**
 * Shared live backdrop layer inspired by Kyant0/AndroidLiquidGlass.
 * Captures the underlying scrollable scene once into a single GPU [GraphicsLayer],
 * so floating chrome (dock, mini-player, top pills) can refract and blur it without
 * duplicating layout passes or triggering recomposition while scrolling.
 */
@Stable
class LayerBackdrop internal constructor(
    val graphicsLayer: GraphicsLayer
) {
    internal var layerCoordinates: LayoutCoordinates? by mutableStateOf(null)
}

@Composable
fun rememberLayerBackdrop(): LayerBackdrop {
    val layer = rememberGraphicsLayer()
    return remember(layer) { LayerBackdrop(layer) }
}

val LocalLiquidBackdrop = compositionLocalOf<LayerBackdrop?> { null }
val LocalLiquidContentPadding = compositionLocalOf { PaddingValues(bottom = 104.dp) }

/**
 * Records this subtree into [backdrop] while also drawing it normally.
 * Attach this ONLY to the underlying content container (never an ancestor of the floating glass consumer).
 */
fun Modifier.layerBackdropSource(backdrop: LayerBackdrop): Modifier =
    this
        .onGloballyPositioned { coords ->
            if (coords.isAttached) {
                backdrop.layerCoordinates = coords
            }
        }
        .drawWithContent {
            val intSize = IntSize(
                width = size.width.roundToInt().coerceAtLeast(1),
                height = size.height.roundToInt().coerceAtLeast(1)
            )
            val density = this
            backdrop.graphicsLayer.record(intSize) {
                val prevDensity = drawContext.density
                drawContext.density = density
                try {
                    this@drawWithContent.drawContent()
                } finally {
                    drawContext.density = prevDensity
                }
            }
            drawLayer(backdrop.graphicsLayer)
        }

private const val ROUNDED_RECT_SDF_AGSL = """
float radiusAt(float2 centeredCoord, float4 radii) {
    if (centeredCoord.x >= 0.0) {
        if (centeredCoord.y <= 0.0) return radii.y;
        else return radii.z;
    } else {
        if (centeredCoord.y <= 0.0) return radii.x;
        else return radii.w;
    }
}

float sdRoundedRect(float2 coord, float2 halfSize, float radius) {
    float2 cornerCoord = abs(coord) - (halfSize - float2(radius));
    float outside = length(max(cornerCoord, 0.0)) - radius;
    float inside = min(max(cornerCoord.x, cornerCoord.y), 0.0);
    return outside + inside;
}

float2 gradSdRoundedRect(float2 coord, float2 halfSize, float radius) {
    float2 cornerCoord = abs(coord) - (halfSize - float2(radius));
    if (cornerCoord.x >= 0.0 || cornerCoord.y >= 0.0) {
        return sign(coord) * normalize(max(cornerCoord, 0.0));
    } else {
        float gradX = step(cornerCoord.y, cornerCoord.x);
        return sign(coord) * float2(gradX, 1.0 - gradX);
    }
}"""

private const val REFRACTION_AGSL = """
uniform shader content;
uniform float2 size;
uniform float4 cornerRadii;
uniform float refractionHeight;
uniform float refractionAmount;
uniform float depthEffect;

$ROUNDED_RECT_SDF_AGSL

float circleMap(float x) {
    return 1.0 - sqrt(max(0.0, 1.0 - x * x));
}

half4 main(float2 coord) {
    float2 halfSize = max(size * 0.5, float2(1.0));
    float2 centeredCoord = coord - halfSize;
    float radius = min(radiusAt(centeredCoord, cornerRadii), min(halfSize.x, halfSize.y));

    float sd = sdRoundedRect(centeredCoord, halfSize, radius);
    if (-sd >= refractionHeight) {
        return content.eval(coord);
    }
    sd = min(sd, 0.0);

    float d = circleMap(clamp(1.0 - (-sd / max(refractionHeight, 1.0)), 0.0, 1.0)) * refractionAmount;
    float gradRadius = min(radius * 1.45, min(halfSize.x, halfSize.y));
    float2 safeCentered = length(centeredCoord) > 0.001 ? normalize(centeredCoord) : float2(0.0);
    float2 gradDir = gradSdRoundedRect(centeredCoord, halfSize, gradRadius) + depthEffect * safeCentered;
    float gradLen = length(gradDir);
    float2 grad = gradLen > 0.001 ? (gradDir / gradLen) : float2(0.0);

    float2 refractedCoord = clamp(coord + d * grad, float2(0.0), max(size - float2(1.0), float2(0.0)));
    return content.eval(refractedCoord);
}"""

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private class RefractionEffectCache {
    private val shader = RuntimeShader(REFRACTION_AGSL)
    private var lastW = -1f
    private var lastH = -1f
    private var lastBlur = -1f
    private var lastCorner = -1f
    private var lastRefractionH = -1f
    private var lastRefractionAmt = -1f
    private var lastSaturation = -1f
    private var cached: androidx.compose.ui.graphics.RenderEffect? = null

    fun obtain(
        width: Float,
        height: Float,
        blurPx: Float,
        cornerPx: Float,
        refractionHeightPx: Float,
        refractionAmountPx: Float,
        saturation: Float
    ): androidx.compose.ui.graphics.RenderEffect {
        val current = cached
        if (current != null &&
            lastW == width &&
            lastH == height &&
            lastBlur == blurPx &&
            lastCorner == cornerPx &&
            lastRefractionH == refractionHeightPx &&
            lastRefractionAmt == refractionAmountPx &&
            lastSaturation == saturation
        ) {
            return current
        }

        lastW = width
        lastH = height
        lastBlur = blurPx
        lastCorner = cornerPx
        lastRefractionH = refractionHeightPx
        lastRefractionAmt = refractionAmountPx
        lastSaturation = saturation

        val safeBlur = blurPx.coerceAtLeast(1f)
        val blurEffect = android.graphics.RenderEffect.createBlurEffect(
            safeBlur,
            safeBlur,
            Shader.TileMode.CLAMP
        )

        val cm = ColorMatrix().apply { setSaturation(saturation) }
        val vibrancyEffect = android.graphics.RenderEffect.createColorFilterEffect(
            ColorMatrixColorFilter(cm),
            blurEffect
        )

        val clampedRadius = min(cornerPx, min(width, height) * 0.5f)
        shader.setFloatUniform("size", width, height)
        shader.setFloatUniform("cornerRadii", clampedRadius, clampedRadius, clampedRadius, clampedRadius)
        shader.setFloatUniform("refractionHeight", refractionHeightPx.coerceAtLeast(1f))
        shader.setFloatUniform("refractionAmount", refractionAmountPx)
        shader.setFloatUniform("depthEffect", 0.22f)

        val refractionEffect = android.graphics.RenderEffect.createRuntimeShaderEffect(shader, "content")
        val chained = android.graphics.RenderEffect.createChainEffect(refractionEffect, vibrancyEffect)
        return chained.asComposeRenderEffect().also { cached = it }
    }
}

@RequiresApi(Build.VERSION_CODES.S)
private class BlurEffectCache {
    private var lastBlur = -1f
    private var lastSaturation = -1f
    private var cached: androidx.compose.ui.graphics.RenderEffect? = null

    fun obtain(blurPx: Float, saturation: Float): androidx.compose.ui.graphics.RenderEffect {
        val current = cached
        if (current != null && lastBlur == blurPx && lastSaturation == saturation) {
            return current
        }
        lastBlur = blurPx
        lastSaturation = saturation
        val safeBlur = blurPx.coerceAtLeast(1f)
        val blurEffect = android.graphics.RenderEffect.createBlurEffect(
            safeBlur,
            safeBlur,
            Shader.TileMode.CLAMP
        )
        val cm = ColorMatrix().apply { setSaturation(saturation) }
        val filtered = android.graphics.RenderEffect.createColorFilterEffect(
            ColorMatrixColorFilter(cm),
            blurEffect
        )
        return filtered.asComposeRenderEffect().also { cached = it }
    }
}

internal fun resolveShapeCornerPx(shape: Shape, size: Size): Float = when (shape) {
    CircleShape -> min(size.width, size.height) * 0.5f
    RectangleShape -> 0f
    is RoundedCornerShape -> shape.topStart.toPx(size, androidx.compose.ui.unit.Density(1f))
    else -> 24f
}

internal fun buildOutlinePath(outline: Outline): Path = Path().apply {
    when (outline) {
        is Outline.Rectangle -> addRect(outline.rect)
        is Outline.Rounded -> addRoundRect(outline.roundRect)
        is Outline.Generic -> addPath(outline.path)
    }
}

/**
 * Real optical Liquid Glass surface for floating UI overlays (navigation dock, mini-player pill,
 * floating toolbars/buttons).
 *
 * - API 33+: Samples [backdrop], blurs + boosts vibrancy, runs AGSL rounded-rect SDF edge refraction,
 *   and draws angled optical specular highlights.
 * - API 31-32: Hardware RenderEffect blur + vibrancy + directional glass rim highlight.
 * - API 26-30: Low-overhead translucent frosted glass + directional specular rim fallback.
 */
fun Modifier.liquidGlass(
    backdrop: LayerBackdrop? = null,
    shape: Shape = RoundedCornerShape(24.dp),
    blurRadius: Dp = 16.dp,
    refractionHeight: Dp = 14.dp,
    refractionAmount: Dp = 18.dp,
    tint: Color = Color.Unspecified,
    vibrancySaturation: Float = 1.28f,
    highlightAlpha: Float = 1f,
    drawShadow: Boolean = true
): Modifier = composed {
    val activeBackdrop = backdrop ?: LocalLiquidBackdrop.current
    val isDark = LocalAriaDarkTheme.current
    val density = LocalDensity.current

    val blurPx = with(density) { blurRadius.toPx() }
    val refractionHPx = with(density) { refractionHeight.toPx() }
    val refractionAmtPx = with(density) { -kotlin.math.abs(refractionAmount.toPx()) }

    val glassLayer = if (activeBackdrop != null) rememberGraphicsLayer() else null
    var selfCoords by remember { mutableStateOf<LayoutCoordinates?>(null) }

    val effectCache33 = remember {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) RefractionEffectCache() else null
    }
    val effectCache31 = remember {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) BlurEffectCache() else null
    }

    val surfaceTint = when {
        tint != Color.Unspecified -> tint
        isDark -> Color(0xFF141824).copy(alpha = if (activeBackdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) 0.44f else 0.78f)
        else -> Color(0xFFFDFEFF).copy(alpha = if (activeBackdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) 0.56f else 0.84f)
    }

    val topSheenColor = if (isDark) Color.White.copy(alpha = 0.28f * highlightAlpha) else Color.White.copy(alpha = 0.78f * highlightAlpha)
    val midSheenColor = if (isDark) Color.White.copy(alpha = 0.06f * highlightAlpha) else Color.White.copy(alpha = 0.22f * highlightAlpha)
    val bottomRimColor = if (isDark) Color.White.copy(alpha = 0.11f * highlightAlpha) else Color(0xFF0F172A).copy(alpha = 0.08f * highlightAlpha)

    val shadowModifier = if (drawShadow) {
        val shadowTint = if (isDark) Color.Black else Color(0xFF1E293B)
        Modifier.shadow(
            elevation = 16.dp,
            shape = shape,
            clip = false,
            ambientColor = shadowTint.copy(alpha = if (isDark) 0.55f else 0.20f),
            spotColor = shadowTint.copy(alpha = if (isDark) 0.70f else 0.25f)
        )
    } else {
        Modifier
    }

    this
        .then(shadowModifier)
        .onGloballyPositioned { coords ->
            if (coords.isAttached) selfCoords = coords
        }
        .drawWithContent {
            if (size.width <= 1f || size.height <= 1f) {
                drawContent()
                return@drawWithContent
            }

            val outline = shape.createOutline(size, layoutDirection, this)
            val outlinePath = buildOutlinePath(outline)

            // 1. Live blurred & refracted backdrop layer
            if (activeBackdrop != null && glassLayer != null) {
                val srcCoords = activeBackdrop.layerCoordinates
                val dstCoords = selfCoords
                if (srcCoords != null && dstCoords != null && srcCoords.isAttached && dstCoords.isAttached) {
                    val offset = try {
                        srcCoords.localPositionOf(dstCoords, Offset.Zero)
                    } catch (_: Exception) {
                        Offset.Zero
                    }
                    val intSize = IntSize(
                        width = size.width.roundToInt().coerceAtLeast(1),
                        height = size.height.roundToInt().coerceAtLeast(1)
                    )
                    val cornerPx = when (outline) {
                        is Outline.Rounded -> outline.roundRect.topLeftCornerRadius.x
                        else -> resolveShapeCornerPx(shape, size)
                    }

                    val drawDensity = this
                    glassLayer.record(intSize) {
                        val prevDensity = drawContext.density
                        drawContext.density = drawDensity
                        try {
                            translate(-offset.x, -offset.y) {
                                drawLayer(activeBackdrop.graphicsLayer)
                            }
                        } finally {
                            drawContext.density = prevDensity
                        }
                    }

                    glassLayer.renderEffect = when {
                        Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU && effectCache33 != null -> {
                            effectCache33.obtain(
                                width = size.width,
                                height = size.height,
                                blurPx = blurPx,
                                cornerPx = cornerPx,
                                refractionHeightPx = refractionHPx,
                                refractionAmountPx = refractionAmtPx,
                                saturation = vibrancySaturation
                            )
                        }
                        Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && effectCache31 != null -> {
                            effectCache31.obtain(
                                blurPx = blurPx,
                                saturation = vibrancySaturation
                            )
                        }
                        else -> null
                    }

                    clipPath(outlinePath) {
                        drawLayer(glassLayer)
                    }
                }
            }

            // 2. Translucent tinted glass fill + soft internal gradient depth
            clipPath(outlinePath) {
                drawRect(surfaceTint)
                val innerGloss = Brush.verticalGradient(
                    colors = listOf(
                        if (isDark) Color.White.copy(alpha = 0.09f * highlightAlpha) else Color.White.copy(alpha = 0.32f * highlightAlpha),
                        Color.Transparent,
                        if (isDark) Color.Black.copy(alpha = 0.14f) else Color.Black.copy(alpha = 0.02f)
                    ),
                    startY = 0f,
                    endY = size.height
                )
                drawRect(innerGloss)
            }

            // 3. Directional specular rim stroke (~45deg light source like Liquid Glass Ambient Highlight)
            val rimBrush = Brush.linearGradient(
                colors = listOf(
                    topSheenColor,
                    midSheenColor,
                    bottomRimColor,
                    topSheenColor.copy(alpha = topSheenColor.alpha * 0.55f)
                ),
                start = Offset.Zero,
                end = Offset(size.width, size.height)
            )
            drawOutline(
                outline = outline,
                brush = rimBrush,
                style = Stroke(width = 1.dp.toPx())
            )

            // 4. Crisp foreground content
            drawContent()
        }
}

/**
 * Lightweight zero-offscreen-blur frosted glass card modifier designed specifically for high-FPS
 * scrolling items in LazyColumn / LazyRow (track rows, album cards, settings groups, playlist items).
 * Zero per-item RenderEffect/RuntimeShader cost while maintaining coherent Liquid Glass visual language.
 */
fun Modifier.liquidGlassSurface(
    shape: Shape = RoundedCornerShape(20.dp),
    tint: Color = Color.Unspecified,
    highlightAlpha: Float = 1f,
    borderWidth: Dp = 0.85.dp
): Modifier = composed {
    val isDark = LocalAriaDarkTheme.current
    val fill = when {
        tint != Color.Unspecified -> tint
        isDark -> Color(0xFF191D2A).copy(alpha = 0.62f)
        else -> Color(0xFFFFFFFF).copy(alpha = 0.72f)
    }
    val topSpecular = if (isDark) Color.White.copy(alpha = 0.17f * highlightAlpha) else Color.White.copy(alpha = 0.82f * highlightAlpha)
    val midSpecular = if (isDark) Color.White.copy(alpha = 0.05f * highlightAlpha) else Color.White.copy(alpha = 0.25f * highlightAlpha)
    val bottomSpecular = if (isDark) Color.White.copy(alpha = 0.07f * highlightAlpha) else Color(0xFF0F172A).copy(alpha = 0.07f * highlightAlpha)

    this.drawWithContent {
        if (size.width > 1f && size.height > 1f) {
            val outline = shape.createOutline(size, layoutDirection, this)
            val path = buildOutlinePath(outline)
            clipPath(path) {
                drawRect(fill)
                drawRect(
                    Brush.verticalGradient(
                        colors = listOf(
                            if (isDark) Color.White.copy(alpha = 0.05f * highlightAlpha) else Color.White.copy(alpha = 0.28f * highlightAlpha),
                            Color.Transparent
                        ),
                        startY = 0f,
                        endY = size.height * 0.55f
                    )
                )
            }
            drawOutline(
                outline = outline,
                brush = Brush.linearGradient(
                    colors = listOf(topSpecular, midSpecular, bottomSpecular),
                    start = Offset.Zero,
                    end = Offset(size.width, size.height)
                ),
                style = Stroke(width = borderWidth.toPx())
            )
        }
        drawContent()
    }
}

/**
 * Tactile spring press scale + soft glass bloom inspired by Kyant0/AndroidLiquidGlass InteractiveHighlight.
 */
@Stable
class LiquidInteractiveState internal constructor(
    private val scope: CoroutineScope
) {
    val scale = Animatable(1f)
    var pressed by mutableStateOf(false)
        internal set

    fun onPress() {
        pressed = true
        scope.launch {
            scale.animateTo(
                targetValue = 0.965f,
                animationSpec = spring(dampingRatio = 0.72f, stiffness = Spring.StiffnessMedium)
            )
        }
    }

    fun onRelease() {
        pressed = false
        scope.launch {
            scale.animateTo(
                targetValue = 1f,
                animationSpec = spring(dampingRatio = 0.6f, stiffness = Spring.StiffnessMediumLow)
            )
        }
    }
}

fun Modifier.liquidPressEffect(state: LiquidInteractiveState): Modifier =
    this
        .graphicsLayer {
            val s = state.scale.value
            scaleX = s
            scaleY = s
        }
        .pointerInput(state) {
            awaitEachGesture {
                awaitFirstDown(requireUnconsumed = false)
                state.onPress()
                waitForUpOrCancellation()
                state.onRelease()
            }
        }
