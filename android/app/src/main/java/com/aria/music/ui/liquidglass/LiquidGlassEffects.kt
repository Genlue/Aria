package com.aria.music.ui.liquidglass

import android.content.Context
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.RenderEffect
import android.graphics.RuntimeShader
import android.graphics.Shader
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import android.os.Build
import android.util.LruCache
import androidx.annotation.RequiresApi
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CornerBasedShape
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.asComposeRenderEffect
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.aria.music.ui.theme.LocalAriaDarkTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * Shared backdrop contract allowing single-layer ([LayerBackdrop]) and multi-layer
 * ([CombinedLayerBackdrop]) sampling for LiquidTab-style optical glass refraction.
 */
interface LiquidBackdrop {
    fun DrawScope.drawSourceAt(dstCoords: LayoutCoordinates, paddingPx: Float)
}

/**
 * Captures the underlying scrollable scene once into a single GPU [GraphicsLayer],
 * so floating chrome (dock, mini-player, top pills) can refract and blur it without
 * duplicating layout passes or triggering recomposition while scrolling.
 */
@Stable
class LayerBackdrop internal constructor(
    val graphicsLayer: GraphicsLayer
) : LiquidBackdrop {
    internal var layerCoordinates: LayoutCoordinates? by mutableStateOf(null)
    internal var isRecording: Boolean = false

    override fun DrawScope.drawSourceAt(dstCoords: LayoutCoordinates, paddingPx: Float) {
        if (isRecording) return
        val srcCoords = layerCoordinates ?: return
        if (!srcCoords.isAttached || !dstCoords.isAttached) return
        val offset = try {
            srcCoords.localPositionOf(dstCoords, Offset.Zero)
        } catch (_: Exception) {
            Offset.Zero
        }
        translate(-offset.x + paddingPx, -offset.y + paddingPx) {
            drawLayer(graphicsLayer)
        }
    }
}

/**
 * Composites two [LiquidBackdrop] layers in order (e.g. underlying page + magnified tab artwork)
 * so the sliding crystal indicator lens refracts and disperses both simultaneously, matching LiquidTab.
 */
@Stable
class CombinedLayerBackdrop(
    private val first: LiquidBackdrop,
    private val second: LiquidBackdrop
) : LiquidBackdrop {
    override fun DrawScope.drawSourceAt(dstCoords: LayoutCoordinates, paddingPx: Float) {
        with(first) { drawSourceAt(dstCoords, paddingPx) }
        with(second) { drawSourceAt(dstCoords, paddingPx) }
    }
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
            backdrop.isRecording = true
            try {
                backdrop.graphicsLayer.record(intSize) {
                    val prevDensity = drawContext.density
                    drawContext.density = density
                    try {
                        this@drawWithContent.drawContent()
                    } finally {
                        drawContext.density = prevDensity
                    }
                }
            } finally {
                backdrop.isRecording = false
            }
            drawLayer(backdrop.graphicsLayer)
        }

/**
 * Records this subtree into [backdrop] without drawing it to screen, avoiding `.alpha(0f)`
 * hardware layer culling while letting [onRecordRead] subscribe to animation states.
 */
fun Modifier.recordBackdropOnly(
    backdrop: LayerBackdrop,
    onRecordRead: androidx.compose.ui.graphics.drawscope.DrawScope.() -> Unit = {}
): Modifier =
    this
        .onGloballyPositioned { coords ->
            if (coords.isAttached) {
                backdrop.layerCoordinates = coords
            }
        }
        .drawWithContent {
            onRecordRead()
            val intSize = IntSize(
                width = size.width.roundToInt().coerceAtLeast(1),
                height = size.height.roundToInt().coerceAtLeast(1)
            )
            val density = this
            backdrop.isRecording = true
            try {
                backdrop.graphicsLayer.record(intSize) {
                    val prevDensity = drawContext.density
                    drawContext.density = density
                    try {
                        this@drawWithContent.drawContent()
                    } finally {
                        drawContext.density = prevDensity
                    }
                }
            } finally {
                backdrop.isRecording = false
            }
        }

/**
 * Continuous MIUIX/LiquidTab squircle path matching `BottomBarSquircleShape` in LiquidTab.
 */
fun Path.addBottomBarSquircle(
    width: Float,
    height: Float,
    radius: Float,
    smoothing: Float = 0.6f,
    offsetX: Float = 0f,
    offsetY: Float = 0f
) {
    val strength = smoothing.coerceIn(0f, 1f)
    val extent = (radius * (1f + 0.2f * strength))
        .coerceAtLeast(0f)
        .coerceAtMost(min(width, height) * 0.5f)
    if (extent <= 0f) {
        addRect(Rect(offsetX, offsetY, offsetX + width, offsetY + height))
        return
    }
    val controlRatio = 0.448f - 0.182f * strength
    val control = extent * controlRatio
    moveTo(offsetX + extent, offsetY)
    lineTo(offsetX + width - extent, offsetY)
    cubicTo(
        offsetX + width - control, offsetY,
        offsetX + width, offsetY + control,
        offsetX + width, offsetY + extent
    )
    lineTo(offsetX + width, offsetY + height - extent)
    cubicTo(
        offsetX + width, offsetY + height - control,
        offsetX + width - control, offsetY + height,
        offsetX + width - extent, offsetY + height
    )
    lineTo(offsetX + extent, offsetY + height)
    cubicTo(
        offsetX + control, offsetY + height,
        offsetX, offsetY + height - control,
        offsetX, offsetY + height - extent
    )
    lineTo(offsetX, offsetY + extent)
    cubicTo(
        offsetX, offsetY + control,
        offsetX + control, offsetY,
        offsetX + extent, offsetY
    )
    close()
}

class BottomBarSquircleShape(
    corner: CornerSize,
    private val smoothing: Float = 0.6f
) : CornerBasedShape(
    topStart = corner,
    topEnd = corner,
    bottomEnd = corner,
    bottomStart = corner
) {
    override fun createOutline(
        size: Size,
        topStart: Float,
        topEnd: Float,
        bottomEnd: Float,
        bottomStart: Float,
        layoutDirection: LayoutDirection
    ): Outline = Outline.Generic(
        Path().apply {
            addBottomBarSquircle(
                width = size.width,
                height = size.height,
                radius = minOf(topStart, topEnd, bottomEnd, bottomStart),
                smoothing = smoothing
            )
        }
    )

    override fun copy(
        topStart: CornerSize,
        topEnd: CornerSize,
        bottomEnd: CornerSize,
        bottomStart: CornerSize
    ): CornerBasedShape = BottomBarSquircleShape(topStart, smoothing)

    override fun equals(other: Any?): Boolean =
        other is BottomBarSquircleShape &&
            topStart == other.topStart &&
            smoothing == other.smoothing

    override fun hashCode(): Int = 31 * topStart.hashCode() + smoothing.hashCode()
}

@Immutable
data class DeviceTiltState(
    val gravityX: Float = 0f,
    val gravityY: Float = -1f
)

private const val GRAVITY_DIR_THRESHOLD_SQ = 0.01f

/**
 * Tracks device gravity vector for dynamic LiquidTab-style specular rim rotation.
 */
@Composable
fun rememberDeviceTilt(enabled: Boolean = true): State<DeviceTiltState> {
    val context = LocalContext.current
    val state = remember { mutableStateOf(DeviceTiltState()) }

    DisposableEffect(context, enabled) {
        if (!enabled) {
            onDispose { }
        } else {
            val sm = context.getSystemService(Context.SENSOR_SERVICE) as? SensorManager
            val gravitySensor = sm?.getDefaultSensor(Sensor.TYPE_GRAVITY)
            val accelSensor = if (gravitySensor == null) sm?.getDefaultSensor(Sensor.TYPE_ACCELEROMETER) else null
            val activeSensor = gravitySensor ?: accelSensor
            if (sm == null || activeSensor == null) {
                onDispose { }
            } else {
                var fx = 0f
                var fy = 0f
                var initialized = false
                val listener = object : SensorEventListener {
                    override fun onSensorChanged(event: SensorEvent) {
                        val rawX = -event.values[0] / 9.81f
                        val rawY = event.values[1] / 9.81f
                        if (activeSensor.type == Sensor.TYPE_GRAVITY) {
                            fx = rawX
                            fy = rawY
                        } else {
                            if (!initialized) {
                                fx = rawX
                                fy = rawY
                                initialized = true
                            } else {
                                fx = fx * 0.82f + rawX * 0.18f
                                fy = fy * 0.82f + rawY * 0.18f
                            }
                        }
                        val next = DeviceTiltState(fx.coerceIn(-1.5f, 1.5f), fy.coerceIn(-1.5f, 1.5f))
                        if (kotlin.math.abs(next.gravityX - state.value.gravityX) > 0.012f ||
                            kotlin.math.abs(next.gravityY - state.value.gravityY) > 0.012f
                        ) {
                            state.value = next
                        }
                    }

                    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit
                }
                sm.registerListener(listener, activeSensor, SensorManager.SENSOR_DELAY_UI)
                onDispose {
                    sm.unregisterListener(listener)
                }
            }
        }
    }
    return state
}

internal fun computeGravityLightDirection(
    tilt: DeviceTiltState,
    extraDegrees: Float = 0f
): Offset {
    val gx = tilt.gravityX
    val gy = tilt.gravityY
    val gMagSq = gx * gx + gy * gy
    val (lx0, ly0) = if (gMagSq > GRAVITY_DIR_THRESHOLD_SQ) {
        val invMag = 1f / sqrt(gMagSq)
        (gx * invMag) to (gy * invMag)
    } else {
        0f to -1f
    }
    val rad = extraDegrees * PI / 180.0
    val c = cos(rad).toFloat()
    val s = sin(rad).toFloat()
    return Offset(
        x = c * lx0 - s * ly0,
        y = s * lx0 + c * ly0
    )
}

/**
 * Shared GPU vibrancy + blur material matching LiquidTab's `NativeBackdropBlur`.
 */
@RequiresApi(Build.VERSION_CODES.S)
internal object NativeBackdropBlur {
    private data class Key(val radiusTenths: Int, val satHundredths: Int)
    private val effects = LruCache<Key, RenderEffect>(24)

    @Synchronized
    fun effect(radiusPx: Float, saturation: Float = 1.5f): RenderEffect {
        val safeRadius = if (radiusPx.isFinite()) radiusPx.coerceAtLeast(0f) else 0f
        val safeSat = if (saturation.isFinite()) saturation.coerceIn(0f, 3f) else 1.5f
        val key = Key((safeRadius * 10f).roundToInt(), (safeSat * 100f).roundToInt())
        effects.get(key)?.let { return it }

        val color = RenderEffect.createColorFilterEffect(
            ColorMatrixColorFilter(ColorMatrix().apply { setSaturation(safeSat) })
        )
        val result = if (safeRadius > 0.25f) {
            RenderEffect.createBlurEffect(
                safeRadius,
                safeRadius,
                color,
                Shader.TileMode.CLAMP
            )
        } else {
            color
        }
        effects.put(key, result)
        return result
    }

    fun padding(radiusPx: Float, minimumPx: Float): Float =
        max(minimumPx, ceil(radiusPx.coerceAtLeast(0f) * 3f))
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
        float2 m = max(cornerCoord, 0.0);
        float len = length(m);
        return len > 0.0001 ? sign(coord) * (m / len) : float2(0.0);
    } else {
        float gradX = step(cornerCoord.y, cornerCoord.x);
        return sign(coord) * float2(gradX, 1.0 - gradX);
    }
}

float circleMap(float x) {
    return 1.0 - sqrt(max(0.0, 1.0 - x * x));
}
"""

private const val LENS_AGSL = """
uniform shader content;
uniform float2 size;
uniform float2 offset;
uniform float4 cornerRadii;
uniform float refractionHeight;
uniform float refractionAmount;
uniform float depthEffect;

$ROUNDED_RECT_SDF_AGSL

half4 main(float2 coord) {
    float2 halfSize = max(size * 0.5, float2(1.0));
    float2 centeredCoord = (coord + offset) - halfSize;
    float radius = min(radiusAt(centeredCoord, cornerRadii), min(halfSize.x, halfSize.y));
    float sd = sdRoundedRect(centeredCoord, halfSize, radius);
    if (-sd >= refractionHeight) return content.eval(coord);
    sd = min(sd, 0.0);
    float d = circleMap(clamp(1.0 - (-sd / max(refractionHeight, 1.0)), 0.0, 1.0)) * refractionAmount;
    float gradRadius = min(radius * 1.5, min(halfSize.x, halfSize.y));
    float2 safeCentered = length(centeredCoord) > 0.001 ? normalize(centeredCoord) : float2(0.0);
    float2 gradDir = gradSdRoundedRect(centeredCoord, halfSize, gradRadius) + depthEffect * safeCentered;
    float gradLen = length(gradDir);
    float2 grad = gradLen > 0.001 ? (gradDir / gradLen) : float2(0.0);
    return content.eval(coord + d * grad);
}
"""

private const val DISPERSION_LENS_AGSL = """
uniform shader content;
uniform float2 size;
uniform float2 offset;
uniform float4 cornerRadii;
uniform float refractionHeight;
uniform float refractionAmount;
uniform float depthEffect;
uniform float chromaticAberration;

$ROUNDED_RECT_SDF_AGSL

half4 main(float2 coord) {
    float2 halfSize = max(size * 0.5, float2(1.0));
    float2 centeredCoord = (coord + offset) - halfSize;
    float radius = min(radiusAt(centeredCoord, cornerRadii), min(halfSize.x, halfSize.y));
    float sd = sdRoundedRect(centeredCoord, halfSize, radius);
    if (-sd >= refractionHeight) return content.eval(coord);
    sd = min(sd, 0.0);
    float d = circleMap(clamp(1.0 - (-sd / max(refractionHeight, 1.0)), 0.0, 1.0)) * refractionAmount;
    float gradRadius = min(radius * 1.5, min(halfSize.x, halfSize.y));
    float2 safeCentered = length(centeredCoord) > 0.001 ? normalize(centeredCoord) : float2(0.0);
    float2 gradDir = gradSdRoundedRect(centeredCoord, halfSize, gradRadius) + depthEffect * safeCentered;
    float gradLen = length(gradDir);
    float2 grad = gradLen > 0.001 ? (gradDir / gradLen) : float2(0.0);
    float2 refractedCoord = coord + d * grad;
    float dispersionIntensity = chromaticAberration * ((centeredCoord.x * centeredCoord.y) / max(halfSize.x * halfSize.y, 1.0));
    float2 dispersedCoord = d * grad * dispersionIntensity;

    half4 color = half4(0.0);
    half4 red = content.eval(refractedCoord + dispersedCoord);
    color.r += red.r / 3.5;
    color.a += red.a / 7.0;
    half4 orange = content.eval(refractedCoord + dispersedCoord * 0.6666667);
    color.r += orange.r / 3.5;
    color.g += orange.g / 7.0;
    color.a += orange.a / 7.0;
    half4 yellow = content.eval(refractedCoord + dispersedCoord * 0.3333333);
    color.r += yellow.r / 3.5;
    color.g += yellow.g / 3.5;
    color.a += yellow.a / 7.0;
    half4 green = content.eval(refractedCoord);
    color.g += green.g / 3.5;
    color.a += green.a / 7.0;
    half4 cyan = content.eval(refractedCoord - dispersedCoord * 0.3333333);
    color.g += cyan.g / 3.5;
    color.b += cyan.b / 3.0;
    color.a += cyan.a / 7.0;
    half4 blue = content.eval(refractedCoord - dispersedCoord * 0.6666667);
    color.b += blue.b / 3.0;
    color.a += blue.a / 7.0;
    half4 purple = content.eval(refractedCoord - dispersedCoord);
    color.r += purple.r / 7.0;
    color.b += purple.b / 3.0;
    color.a += purple.a / 7.0;
    return color;
}
"""

internal const val BLOOM_STROKE_DUAL_AGSL = """
uniform float2 halfView;
uniform float highlightAlpha;
layout(color) uniform half4 strokeColor;
uniform float strokeAlphaMul;
uniform float3 lightDir1;
layout(color) uniform half4 lightColor1;
uniform float lightIntensity1;
uniform float3 lightDir2;
layout(color) uniform half4 lightColor2;
uniform float lightIntensity2;

half4 main(float2 fragCoord) {
    float2 delta = fragCoord - halfView;
    float2 n = delta / max(length(delta), 0.001);
    half3 rgb = strokeColor.rgb * half(strokeAlphaMul);
    float l1 = dot(n, normalize(lightDir1.xy));
    rgb += half(l1 * l1 * lightIntensity1) * lightColor1.rgb;
    float l2 = dot(n, normalize(lightDir2.xy));
    rgb += half(l2 * l2 * lightIntensity2) * lightColor2.rgb;
    return half4(rgb * half(highlightAlpha), half(highlightAlpha));
}
"""

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
internal class LiquidLensEffectCache(
    private val useDispersion: Boolean
) {
    private val shader = RuntimeShader(if (useDispersion) DISPERSION_LENS_AGSL else LENS_AGSL)
    private var lastW = -1f
    private var lastH = -1f
    private var lastPad = -1f
    private var lastBlur = -1f
    private var lastCorner = -1f
    private var lastRefractionH = -1f
    private var lastRefractionAmt = -1f
    private var lastDepth = -1f
    private var lastDispersion = -1f
    private var lastSat = -1f
    private var cached: androidx.compose.ui.graphics.RenderEffect? = null

    fun obtain(
        width: Float,
        height: Float,
        paddingPx: Float,
        blurPx: Float,
        cornerPx: Float,
        refractionHeightPx: Float,
        refractionAmountPx: Float,
        depthEffect: Float,
        chromaticAberration: Float,
        saturation: Float
    ): androidx.compose.ui.graphics.RenderEffect {
        val current = cached
        if (current != null &&
            lastW == width &&
            lastH == height &&
            lastPad == paddingPx &&
            lastBlur == blurPx &&
            lastCorner == cornerPx &&
            lastRefractionH == refractionHeightPx &&
            lastRefractionAmt == refractionAmountPx &&
            lastDepth == depthEffect &&
            lastDispersion == chromaticAberration &&
            lastSat == saturation
        ) {
            return current
        }

        lastW = width
        lastH = height
        lastPad = paddingPx
        lastBlur = blurPx
        lastCorner = cornerPx
        lastRefractionH = refractionHeightPx
        lastRefractionAmt = refractionAmountPx
        lastDepth = depthEffect
        lastDispersion = chromaticAberration
        lastSat = saturation

        val baseEffect = NativeBackdropBlur.effect(blurPx, saturation)
        if (refractionHeightPx <= 0.5f || kotlin.math.abs(refractionAmountPx) <= 0.5f) {
            return baseEffect.asComposeRenderEffect().also { cached = it }
        }

        val clampedRadius = min(cornerPx, min(width, height) * 0.5f)
        shader.setFloatUniform("size", width, height)
        shader.setFloatUniform("offset", -paddingPx, -paddingPx)
        shader.setFloatUniform("cornerRadii", clampedRadius, clampedRadius, clampedRadius, clampedRadius)
        shader.setFloatUniform("refractionHeight", refractionHeightPx)
        shader.setFloatUniform("refractionAmount", -kotlin.math.abs(refractionAmountPx))
        shader.setFloatUniform("depthEffect", depthEffect)
        if (useDispersion) {
            shader.setFloatUniform("chromaticAberration", chromaticAberration)
        }

        val lensEffect = RenderEffect.createRuntimeShaderEffect(shader, "content")
        val chained = RenderEffect.createChainEffect(lensEffect, baseEffect)
        return chained.asComposeRenderEffect().also { cached = it }
    }
}

@RequiresApi(Build.VERSION_CODES.S)
internal class LiquidBlurEffectCache {
    private var lastBlur = -1f
    private var lastSat = -1f
    private var cached: androidx.compose.ui.graphics.RenderEffect? = null

    fun obtain(blurPx: Float, saturation: Float): androidx.compose.ui.graphics.RenderEffect {
        val current = cached
        if (current != null && lastBlur == blurPx && lastSat == saturation) {
            return current
        }
        lastBlur = blurPx
        lastSat = saturation
        return NativeBackdropBlur.effect(blurPx, saturation)
            .asComposeRenderEffect()
            .also { cached = it }
    }
}

internal fun resolveShapeCornerPx(shape: Shape, size: Size, density: Density): Float = when (shape) {
    CircleShape -> min(size.width, size.height) * 0.5f
    RectangleShape -> 0f
    is CornerBasedShape -> shape.topStart.toPx(size, density)
    else -> with(density) { 24.dp.toPx() }
}

internal fun buildOutlinePath(outline: Outline): Path = Path().apply {
    when (outline) {
        is Outline.Rectangle -> addRect(outline.rect)
        is Outline.Rounded -> addRoundRect(outline.roundRect)
        is Outline.Generic -> addPath(outline.path)
    }
}

/**
 * Real optical Liquid Glass surface aligned with LiquidTab's Backdrop -> Vibrancy -> Blur -> Lens pipeline:
 *
 * - Padded backdrop sampling (`offset = -padding`) so GPU blur & edge refraction never clamp at bounds.
 * - API 33+: Saturation 1.5x + RenderEffect Gaussian blur + AGSL rounded-rect SDF refraction + gravity-reactive specular rim.
 * - API 31-32: Saturation 1.5x + RenderEffect blur + gravity-reactive specular rim.
 * - API 26-30: Translucent frosted glass + directional specular rim fallback.
 */
fun Modifier.liquidGlass(
    backdrop: LiquidBackdrop? = null,
    shape: Shape = RoundedCornerShape(24.dp),
    blurRadius: Dp = 6.dp,
    refractionHeight: Dp = 18.dp,
    refractionAmount: Dp = 20.dp,
    tint: Color = Color.Unspecified,
    vibrancySaturation: Float = 1.5f,
    highlightAlpha: Float = 1f,
    drawShadow: Boolean = true,
    depthEffect: Float = 0f,
    chromaticAberration: Float = 0f,
    innerGlowAlpha: Float = 1f
): Modifier = composed {
    val activeBackdrop = backdrop ?: LocalLiquidBackdrop.current
    val isDark = LocalAriaDarkTheme.current
    val density = LocalDensity.current
    val tilt by rememberDeviceTilt(enabled = true)

    val blurPx = with(density) { blurRadius.toPx() }
    val refractionHPx = with(density) { refractionHeight.toPx() }
    val refractionAmtPx = with(density) { kotlin.math.abs(refractionAmount.toPx()) }

    val glassLayer = if (activeBackdrop != null) rememberGraphicsLayer() else null
    var selfCoords by remember { mutableStateOf<LayoutCoordinates?>(null) }

    val useDispersion = chromaticAberration > 0f
    val effectCache33 = remember(useDispersion) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            LiquidLensEffectCache(useDispersion = useDispersion)
        } else null
    }
    val effectCache31 = remember {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) LiquidBlurEffectCache() else null
    }

    val surfaceTint = when {
        tint != Color.Unspecified -> tint
        isDark -> Color(0xFF1D202C).copy(alpha = if (activeBackdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) 0.44f else 0.80f)
        else -> Color.White.copy(alpha = if (activeBackdrop != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) 0.44f else 0.86f)
    }

    val lightDir = computeGravityLightDirection(tilt, extraDegrees = -45f)

    val shadowModifier = if (drawShadow) {
        val shadowTint = if (isDark) Color.Black else Color(0xFF1E293B)
        Modifier.shadow(
            elevation = 10.dp,
            shape = shape,
            clip = false,
            ambientColor = shadowTint.copy(alpha = if (isDark) 0.28f else 0.16f),
            spotColor = shadowTint.copy(alpha = if (isDark) 0.36f else 0.22f)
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

            if (activeBackdrop != null && glassLayer != null) {
                val dstCoords = selfCoords
                if (dstCoords != null && dstCoords.isAttached) {
                    val samplePadPx = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        NativeBackdropBlur.padding(
                            blurPx,
                            refractionAmtPx * (1f + chromaticAberration.coerceAtLeast(0f))
                        )
                    } else {
                        0f
                    }
                    val paddedIntSize = IntSize(
                        width = (size.width + samplePadPx * 2f).roundToInt().coerceAtLeast(1),
                        height = (size.height + samplePadPx * 2f).roundToInt().coerceAtLeast(1)
                    )
                    val cornerPx = when (outline) {
                        is Outline.Rounded -> outline.roundRect.topLeftCornerRadius.x
                        else -> resolveShapeCornerPx(shape, size, this)
                    }

                    val drawDensity = this
                    glassLayer.record(paddedIntSize) {
                        val prevDensity = drawContext.density
                        drawContext.density = drawDensity
                        try {
                            with(activeBackdrop) {
                                drawSourceAt(dstCoords, samplePadPx)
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
                                paddingPx = samplePadPx,
                                blurPx = blurPx,
                                cornerPx = cornerPx,
                                refractionHeightPx = refractionHPx,
                                refractionAmountPx = refractionAmtPx,
                                depthEffect = depthEffect,
                                chromaticAberration = chromaticAberration,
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
                        translate(-samplePadPx, -samplePadPx) {
                            drawLayer(glassLayer)
                        }
                    }
                }
            }

            // LiquidTab translucent tinted glass fill + Kyant inner bezel depth & ambient glow
            clipPath(outlinePath) {
                drawRect(surfaceTint)
                if (innerGlowAlpha > 0.005f) {
                    val glow = innerGlowAlpha.coerceIn(0f, 2f)
                    drawRect(
                        Brush.verticalGradient(
                            colors = listOf(
                                Color.White.copy(alpha = (if (isDark) 0.08f else 0.28f) * glow),
                                Color.Transparent,
                                Color.Black.copy(alpha = (if (isDark) 0.10f else 0.03f) * glow)
                            ),
                            startY = 0f,
                            endY = size.height
                        )
                    )
                    // Inner bezel highlight + bottom inner shadow rim clipped inside glass outline
                    drawOutline(
                        outline = outline,
                        brush = Brush.verticalGradient(
                            colors = listOf(
                                Color.White.copy(alpha = (if (isDark) 0.16f else 0.44f) * glow),
                                Color.Transparent,
                                Color.Black.copy(alpha = (if (isDark) 0.22f else 0.09f) * glow)
                            ),
                            startY = 0f,
                            endY = size.height
                        ),
                        style = Stroke(width = 2.dp.toPx())
                    )
                }
            }

            // Gravity-rotated 5-stop specular rim stroke matching LiquidTab ManagerGlassBottomBar
            val reach = size.maxDimension * 0.58f
            val center = Offset(size.width * 0.5f, size.height * 0.5f)
            val rimBrush = Brush.linearGradient(
                colors = listOf(
                    Color.Transparent,
                    Color.White.copy(alpha = (if (isDark) 0.04f else 0.10f) * highlightAlpha),
                    Color.White.copy(alpha = (if (isDark) 0.36f else 0.72f) * highlightAlpha),
                    Color.White.copy(alpha = (if (isDark) 0.08f else 0.18f) * highlightAlpha),
                    Color.Transparent
                ),
                start = center - Offset(lightDir.x * reach, lightDir.y * reach),
                end = center + Offset(lightDir.x * reach, lightDir.y * reach)
            )
            drawOutline(
                outline = outline,
                brush = rimBrush,
                style = Stroke(width = 1.dp.toPx())
            )

            drawContent()
        }
}

/**
 * Lightweight zero-offscreen-blur frosted glass card modifier designed specifically for high-FPS
 * scrolling items in LazyColumn / LazyRow (track rows, album cards, settings groups, playlist items).
 */
fun Modifier.liquidGlassSurface(
    shape: Shape = RoundedCornerShape(20.dp),
    tint: Color = Color.Unspecified,
    highlightAlpha: Float = 1f,
    borderWidth: Dp = 0.85.dp,
    innerGlow: Boolean = true
): Modifier = composed {
    val isDark = LocalAriaDarkTheme.current
    val fill = when {
        tint != Color.Unspecified -> tint
        isDark -> Color(0xFF171B28).copy(alpha = 0.64f)
        else -> Color(0xFFFFFFFF).copy(alpha = 0.76f)
    }
    val topSpecular = if (isDark) Color.White.copy(alpha = 0.20f * highlightAlpha) else Color.White.copy(alpha = 0.88f * highlightAlpha)
    val midSpecular = if (isDark) Color.White.copy(alpha = 0.06f * highlightAlpha) else Color.White.copy(alpha = 0.28f * highlightAlpha)
    val bottomSpecular = if (isDark) Color.White.copy(alpha = 0.09f * highlightAlpha) else Color(0xFF0F172A).copy(alpha = 0.08f * highlightAlpha)

    this.drawWithContent {
        if (size.width > 1f && size.height > 1f) {
            val outline = shape.createOutline(size, layoutDirection, this)
            val path = buildOutlinePath(outline)
            clipPath(path) {
                drawRect(fill)
                if (innerGlow) {
                    // Top sheen + subtle bottom ambient depth
                    drawRect(
                        Brush.verticalGradient(
                            0.0f to (if (isDark) Color.White.copy(alpha = 0.065f * highlightAlpha) else Color.White.copy(alpha = 0.34f * highlightAlpha)),
                            0.48f to Color.Transparent,
                            0.72f to Color.Transparent,
                            1.0f to (if (isDark) Color.Black.copy(alpha = 0.11f) else Color(0xFF0F172A).copy(alpha = 0.03f)),
                            startY = 0f,
                            endY = size.height
                        )
                    )
                    // Soft inner ambient rim
                    drawOutline(
                        outline = outline,
                        brush = Brush.verticalGradient(
                            colors = listOf(
                                Color.White.copy(alpha = (if (isDark) 0.10f else 0.36f) * highlightAlpha),
                                Color.Transparent,
                                Color.Black.copy(alpha = if (isDark) 0.14f else 0.04f)
                            ),
                            startY = 0f,
                            endY = size.height
                        ),
                        style = Stroke(width = 1.6.dp.toPx())
                    )
                }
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
 * Shared Kyant-style InteractiveHighlight & damped jelly deformation state.
 * Tracks pointer press/drag position, spring press progress, and directional jelly squash/stretch.
 */
@Stable
open class InteractiveHighlightState internal constructor(
    protected val scope: CoroutineScope
) {
    val scale = Animatable(1f)
    val scaleX = Animatable(1f)
    val scaleY = Animatable(1f)
    val pressProgress = Animatable(0f)

    var pressed by mutableStateOf(false)
        internal set
    var pressOffset by mutableStateOf(Offset.Unspecified)
        internal set
    var containerSize by mutableStateOf(IntSize.Zero)
        internal set

    private var lastPointerPos: Offset = Offset.Unspecified

    fun onPressAt(offset: Offset, size: IntSize) {
        pressed = true
        pressOffset = offset
        lastPointerPos = offset
        if (size.width > 0 && size.height > 0) {
            containerSize = size
        }
        scope.launch {
            pressProgress.animateTo(
                targetValue = 1f,
                animationSpec = spring(dampingRatio = 0.65f, stiffness = 420f)
            )
        }
        scope.launch {
            scale.animateTo(
                targetValue = 0.968f,
                animationSpec = spring(dampingRatio = 0.70f, stiffness = Spring.StiffnessMedium)
            )
        }
        val w = size.width.toFloat().coerceAtLeast(1f)
        val h = size.height.toFloat().coerceAtLeast(1f)
        val nx = ((offset.x / w) - 0.5f).coerceIn(-0.5f, 0.5f)
        val ny = ((offset.y / h) - 0.5f).coerceIn(-0.5f, 0.5f)
        val targetSX = (0.972f - abs(nx) * 0.018f + abs(ny) * 0.014f).coerceIn(0.94f, 1.03f)
        val targetSY = (0.972f - abs(ny) * 0.018f + abs(nx) * 0.014f).coerceIn(0.94f, 1.03f)
        scope.launch {
            scaleX.animateTo(
                targetValue = targetSX,
                animationSpec = spring(dampingRatio = 0.64f, stiffness = Spring.StiffnessMedium)
            )
        }
        scope.launch {
            scaleY.animateTo(
                targetValue = targetSY,
                animationSpec = spring(dampingRatio = 0.64f, stiffness = Spring.StiffnessMedium)
            )
        }
    }

    fun onMoveAt(offset: Offset, size: IntSize) {
        val prev = lastPointerPos
        pressOffset = offset
        lastPointerPos = offset
        if (size.width > 0 && size.height > 0) {
            containerSize = size
        }
        if (prev != Offset.Unspecified) {
            val delta = offset - prev
            val w = size.width.toFloat().coerceAtLeast(1f)
            val h = size.height.toFloat().coerceAtLeast(1f)
            val vx = (delta.x / w).coerceIn(-0.28f, 0.28f)
            val vy = (delta.y / h).coerceIn(-0.28f, 0.28f)
            if (abs(vx) > 0.002f || abs(vy) > 0.002f) {
                val targetSX = (0.974f + abs(vx) * 0.24f - abs(vy) * 0.10f).coerceIn(0.93f, 1.05f)
                val targetSY = (0.974f + abs(vy) * 0.24f - abs(vx) * 0.10f).coerceIn(0.93f, 1.05f)
                scope.launch {
                    scaleX.animateTo(targetSX, spring(dampingRatio = 0.62f, stiffness = 520f))
                }
                scope.launch {
                    scaleY.animateTo(targetSY, spring(dampingRatio = 0.62f, stiffness = 520f))
                }
            }
        }
    }

    fun onPress() {
        val center = if (containerSize.width > 0 && containerSize.height > 0) {
            Offset(containerSize.width * 0.5f, containerSize.height * 0.5f)
        } else {
            Offset.Unspecified
        }
        onPressAt(center, containerSize)
    }

    fun onRelease() {
        pressed = false
        lastPointerPos = Offset.Unspecified
        scope.launch {
            pressProgress.animateTo(
                targetValue = 0f,
                animationSpec = spring(dampingRatio = 0.62f, stiffness = 360f)
            )
        }
        scope.launch {
            scale.animateTo(
                targetValue = 1f,
                animationSpec = spring(dampingRatio = 0.58f, stiffness = Spring.StiffnessMediumLow)
            )
        }
        scope.launch {
            scaleX.animateTo(
                targetValue = 1f,
                animationSpec = spring(dampingRatio = 0.56f, stiffness = 360f)
            )
        }
        scope.launch {
            scaleY.animateTo(
                targetValue = 1f,
                animationSpec = spring(dampingRatio = 0.56f, stiffness = 360f)
            )
        }
    }
}

@Composable
fun rememberInteractiveHighlightState(): InteractiveHighlightState {
    val scope = rememberCoroutineScope()
    return remember(scope) { InteractiveHighlightState(scope) }
}

/**
 * Tactile spring press scale + finger-tracked specular bloom + damped jelly physics
 * inspired by Kyant0/AndroidLiquidGlass InteractiveHighlight.
 */
@Stable
class LiquidInteractiveState internal constructor(
    scope: CoroutineScope
) : InteractiveHighlightState(scope)

internal fun Modifier.applyInteractiveHighlight(
    state: InteractiveHighlightState,
    shape: Shape,
    highlightColor: Color,
    enabled: Boolean,
    enableJelly: Boolean
): Modifier = composed {
    val isDark = LocalAriaDarkTheme.current
    val resolvedGlow = when {
        highlightColor != Color.Unspecified -> highlightColor
        isDark -> Color.White
        else -> Color.White
    }

    this
        .onSizeChanged { state.containerSize = it }
        .graphicsLayer {
            if (enableJelly) {
                scaleX = state.scaleX.value
                scaleY = state.scaleY.value
            } else {
                val s = state.scale.value
                scaleX = s
                scaleY = s
            }
        }
        .drawWithContent {
            drawContent()
            val p = state.pressProgress.value
            if (p > 0.005f && size.width > 1f && size.height > 1f) {
                val outline = shape.createOutline(size, layoutDirection, this)
                val path = buildOutlinePath(outline)
                val center = if (state.pressOffset != Offset.Unspecified) {
                    state.pressOffset
                } else {
                    Offset(size.width * 0.5f, size.height * 0.5f)
                }
                val radius = max(size.width, size.height) * 0.78f
                clipPath(path) {
                    drawRect(
                        brush = Brush.radialGradient(
                            colors = listOf(
                                resolvedGlow.copy(alpha = (if (isDark) 0.30f else 0.40f) * p),
                                resolvedGlow.copy(alpha = (if (isDark) 0.11f else 0.16f) * p),
                                Color.Transparent
                            ),
                            center = center,
                            radius = radius.coerceAtLeast(1f)
                        ),
                        blendMode = BlendMode.Plus
                    )
                }
            }
        }
        .then(
            if (enabled) {
                Modifier.pointerInput(state) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        state.onPressAt(down.position, size)
                        try {
                            do {
                                val event = awaitPointerEvent(PointerEventPass.Main)
                                val scrolledByParent = event.changes.any {
                                    it.isConsumed && it.position != it.previousPosition
                                }
                                if (scrolledByParent) break
                                val active = event.changes.firstOrNull { it.pressed }
                                if (active != null) {
                                    state.onMoveAt(active.position, size)
                                }
                            } while (event.changes.any { it.pressed })
                        } finally {
                            state.onRelease()
                        }
                    }
                }
            } else {
                Modifier
            }
        )
}

fun Modifier.interactiveHighlight(
    state: InteractiveHighlightState,
    shape: Shape = CircleShape,
    highlightColor: Color = Color.Unspecified,
    enabled: Boolean = true,
    enableJelly: Boolean = true
): Modifier = applyInteractiveHighlight(
    state = state,
    shape = shape,
    highlightColor = highlightColor,
    enabled = enabled,
    enableJelly = enableJelly
)

fun Modifier.liquidPressEffect(
    state: LiquidInteractiveState,
    shape: Shape = CircleShape,
    highlightColor: Color = Color.Unspecified,
    enableJelly: Boolean = true
): Modifier = applyInteractiveHighlight(
    state = state,
    shape = shape,
    highlightColor = highlightColor,
    enabled = true,
    enableJelly = enableJelly
)
