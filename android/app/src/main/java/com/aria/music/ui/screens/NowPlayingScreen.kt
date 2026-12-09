package com.aria.music.ui.screens

import android.graphics.Bitmap
import android.os.Build
import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Equalizer
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.FavoriteBorder
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.RepeatOne
import androidx.compose.material.icons.rounded.Shuffle
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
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
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.drawable.toBitmap
import coil.imageLoader
import coil.request.ImageRequest
import coil.request.SuccessResult
import com.aria.music.data.PlayMode
import com.aria.music.data.formatDurationMs
import com.aria.music.data.trackKey
import com.aria.music.ui.AriaUiState
import com.aria.music.ui.AriaViewModel
import com.aria.music.ui.PlaybackProgress
import com.aria.music.ui.components.CoverArtwork
import com.aria.music.ui.liquidglass.BottomBarSquircleShape
import com.aria.music.ui.liquidglass.LiquidBackdrop
import com.aria.music.ui.liquidglass.LiquidGlassBottomSheet
import com.aria.music.ui.liquidglass.LiquidGlassButton
import com.aria.music.ui.liquidglass.LiquidGlassChip
import com.aria.music.ui.liquidglass.LiquidGlassSection
import com.aria.music.ui.liquidglass.LiquidGlassSegmentedControl
import com.aria.music.ui.liquidglass.LiquidGlassSlider
import com.aria.music.ui.liquidglass.LiquidGlassSwitch
import com.aria.music.ui.liquidglass.LiquidInteractiveState
import com.aria.music.ui.liquidglass.LocalLiquidBackdrop
import com.aria.music.ui.liquidglass.interactiveHighlight
import com.aria.music.ui.liquidglass.layerBackdropSource
import com.aria.music.ui.liquidglass.liquidGlass
import com.aria.music.ui.liquidglass.liquidGlassSurface
import com.aria.music.ui.liquidglass.liquidPressEffect
import com.aria.music.ui.liquidglass.rememberInteractiveHighlightState
import com.aria.music.ui.liquidglass.rememberLayerBackdrop
import com.aria.music.ui.theme.LocalAriaDarkTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.aria_uniffi.FfiAppSettings
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/**
 * Downsamples and applies a fast 2-pass box blur on CPU once per cover change so the ambient
 * background renders smoothly at 60fps without per-frame RenderEffect blur overhead.
 */
private fun fastBlurBitmap(src: Bitmap, radius: Int = 10): Bitmap {
    val small = Bitmap.createScaledBitmap(src, 88, 88, true)
    val w = small.width
    val h = small.height
    val pixels = IntArray(w * h)
    val temp = IntArray(w * h)
    small.getPixels(pixels, 0, w, 0, 0, w, h)

    repeat(2) {
        for (y in 0 until h) {
            val rowOffset = y * w
            for (x in 0 until w) {
                var r = 0; var g = 0; var b = 0; var count = 0
                val x0 = (x - radius).coerceAtLeast(0)
                val x1 = (x + radius).coerceAtMost(w - 1)
                for (nx in x0..x1) {
                    val p = pixels[rowOffset + nx]
                    r += (p shr 16) and 0xFF
                    g += (p shr 8) and 0xFF
                    b += p and 0xFF
                    count++
                }
                temp[rowOffset + x] = (0xFF shl 24) or ((r / count) shl 16) or ((g / count) shl 8) or (b / count)
            }
        }
        for (x in 0 until w) {
            for (y in 0 until h) {
                var r = 0; var g = 0; var b = 0; var count = 0
                val y0 = (y - radius).coerceAtLeast(0)
                val y1 = (y + radius).coerceAtMost(h - 1)
                for (ny in y0..y1) {
                    val p = temp[ny * w + x]
                    r += (p shr 16) and 0xFF
                    g += (p shr 8) and 0xFF
                    b += p and 0xFF
                    count++
                }
                pixels[y * w + x] = (0xFF shl 24) or ((r / count) shl 16) or ((g / count) shl 8) or (b / count)
            }
        }
    }

    val out = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
    out.setPixels(pixels, 0, w, 0, 0, w, h)
    return out
}

@Composable
private fun AmbientCoverBackground(
    blurredCover: Bitmap?,
    effect: String,
    flowing: Boolean,
    intensity: Float,
    speed: Float,
    accent: Color
) {
    val animatedIntensity by animateFloatAsState(
        targetValue = intensity,
        animationSpec = tween(durationMillis = 250),
        label = "ambient_intensity"
    )
    val transition = if (flowing) {
        rememberInfiniteTransition(label = "ambient_flow")
    } else {
        null
    }
    val phase = transition?.animateFloat(
        initialValue = 0f,
        targetValue = (2.0 * PI).toFloat(),
        animationSpec = infiniteRepeatable(
            animation = tween(
                durationMillis = (24_000 / speed).toInt().coerceIn(4_000, 60_000),
                easing = LinearEasing
            )
        ),
        label = "ambient_phase"
    )
    val normalizedEffect = remember(effect) { effect.trim().lowercase() }

    Crossfade(
        targetState = blurredCover,
        animationSpec = tween(durationMillis = 500),
        label = "cover_blur_bg"
    ) { bmp ->
        Box(Modifier.fillMaxSize()) {
            if (bmp != null) {
                val imageBitmap = remember(bmp) { bmp.asImageBitmap() }
                Image(
                    bitmap = imageBitmap,
                    contentDescription = null,
                    contentScale = ContentScale.Crop,
                    filterQuality = FilterQuality.High,
                    alpha = (0.72f * animatedIntensity).coerceIn(0.14f, 0.85f),
                    modifier = Modifier
                        .fillMaxSize()
                        // Read the animation only inside the layer lambda so frames do not recompose the UI.
                        .graphicsLayer {
                            val motion = if (flowing && phase != null) animatedIntensity * phase.value else 0f
                            val scale = 1.14f + 0.045f * animatedIntensity + 0.025f * sin(motion)
                            scaleX = scale
                            scaleY = scale
                            translationX = 22f * animatedIntensity * sin(motion * 0.8f)
                            translationY = 16f * animatedIntensity * cos(motion * 0.65f)
                        }
                )
            }

            // All effect layers share one canvas to keep GPU work bounded during playback.
            Canvas(modifier = Modifier.fillMaxSize()) {
                val motion = if (flowing && phase != null) phase.value else 0f
                drawAmbientEffect(normalizedEffect, motion, animatedIntensity, accent)
            }
        }
    }
}

private fun DrawScope.drawAmbientEffect(
    effect: String,
    phase: Float,
    intensity: Float,
    accent: Color
) {
    val maxDim = size.maxDimension
    val alpha = 0.34f * intensity
    val cyan = Color(0xFF43D9F5)
    val violet = Color(0xFF9C6BFF)
    val pink = Color(0xFFFF70B7)

    when (effect) {
        "aurora" -> {
            val shift = 0.16f * intensity * sin(phase)
            drawRect(
                brush = Brush.linearGradient(
                    0.0f to accent.copy(alpha = alpha * 0.95f),
                    0.38f to cyan.copy(alpha = alpha * 0.55f),
                    0.72f to violet.copy(alpha = alpha * 0.60f),
                    1.0f to Color.Transparent,
                    start = Offset(
                        size.width * (0.05f + shift),
                        0f
                    ),
                    end = Offset(
                        size.width * (0.95f - shift),
                        size.height
                    )
                )
            )
            drawCircle(
                brush = Brush.radialGradient(
                    0.0f to cyan.copy(alpha = alpha * 0.48f),
                    0.55f to accent.copy(alpha = alpha * 0.18f),
                    1.0f to Color.Transparent,
                    center = Offset(
                        size.width * (0.42f - shift),
                        size.height * (0.24f + 0.05f * cos(phase))
                    ),
                    radius = maxDim * 0.48f
                ),
                radius = maxDim * 0.48f,
                center = Offset(
                    size.width * (0.42f - shift),
                    size.height * (0.24f + 0.05f * cos(phase))
                )
            )
        }

        "vortex" -> {
            val center = Offset(size.width * 0.5f, size.height * 0.46f)
            val radius = maxDim * (0.58f + 0.025f * intensity * sin(phase))
            drawContext.canvas.save()
            drawContext.canvas.translate(center.x, center.y)
            drawContext.canvas.rotate(phase * 180f / PI.toFloat())
            drawContext.canvas.translate(-center.x, -center.y)
            drawCircle(
                brush = Brush.sweepGradient(
                    0.0f to accent.copy(alpha = alpha * 0.90f),
                    0.18f to Color.Transparent,
                    0.42f to cyan.copy(alpha = alpha * 0.65f),
                    0.60f to Color.Transparent,
                    0.82f to violet.copy(alpha = alpha * 0.70f),
                    1.0f to accent.copy(alpha = alpha * 0.90f),
                    center = center
                ),
                radius = radius,
                center = center
            )
            drawCircle(
                brush = Brush.sweepGradient(
                    0.0f to Color.Transparent,
                    0.32f to accent.copy(alpha = alpha * 0.50f),
                    0.46f to Color.Transparent,
                    0.76f to cyan.copy(alpha = alpha * 0.40f),
                    1.0f to Color.Transparent,
                    center = center
                ),
                radius = radius * 0.62f,
                center = center,
                style = Stroke(width = 42f * intensity)
            )
            drawContext.canvas.restore()
        }

        "pulse" -> {
            val beat = 0.5f + 0.5f * sin(phase * 2f)
            drawCircle(
                brush = Brush.radialGradient(
                    0.0f to accent.copy(alpha = alpha * (0.65f + 0.35f * beat)),
                    0.48f to accent.copy(alpha = alpha * 0.32f),
                    1.0f to Color.Transparent,
                    center = Offset(size.width * 0.32f, size.height * 0.42f),
                    radius = maxDim * (0.38f + 0.13f * intensity * beat)
                ),
                radius = maxDim * (0.38f + 0.13f * intensity * beat),
                center = Offset(size.width * 0.32f, size.height * 0.42f)
            )
            drawCircle(
                brush = Brush.radialGradient(
                    0.0f to violet.copy(alpha = alpha * (0.72f - 0.32f * beat)),
                    1.0f to Color.Transparent,
                    center = Offset(size.width * 0.74f, size.height * 0.58f),
                    radius = maxDim * (0.46f - 0.08f * intensity * beat)
                ),
                radius = maxDim * (0.46f - 0.08f * intensity * beat),
                center = Offset(size.width * 0.74f, size.height * 0.58f)
            )
        }

        "prism" -> {
            val drift = 0.18f * intensity * sin(phase)
            listOf(
                pink to 0.0f,
                accent to 0.09f,
                cyan to -0.09f
            ).forEach { (color, offset) ->
                drawRect(
                    brush = Brush.linearGradient(
                        0.0f to color.copy(alpha = alpha * 0.34f),
                        0.48f to color.copy(alpha = alpha * 0.62f),
                        1.0f to Color.Transparent,
                        start = Offset(
                            size.width * (drift + offset),
                            size.height * (0.16f - drift)
                        ),
                        end = Offset(
                            size.width * (0.88f + drift + offset),
                            size.height * (0.84f - drift)
                        )
                    )
                )
            }
            drawCircle(
                brush = Brush.radialGradient(
                    0.0f to Color.White.copy(alpha = alpha * (0.24f + 0.12f * sin(phase * 1.5f))),
                    1.0f to Color.Transparent,
                    center = Offset(
                        size.width * (0.55f + drift),
                        size.height * (0.40f - drift)
                    ),
                    radius = maxDim * 0.40f
                ),
                radius = maxDim * 0.40f,
                center = Offset(
                    size.width * (0.55f + drift),
                    size.height * (0.40f - drift)
                )
            )
        }

        else -> {
            val dx1 = 0.12f * intensity * sin(phase)
            val dy1 = 0.10f * intensity * cos(phase * 0.8f)
            val dx2 = 0.12f * intensity * cos(phase * 0.9f)
            val dy2 = 0.10f * intensity * sin(phase * 1.1f)
            val center1 = Offset(
                size.width * (0.24f + dx1),
                size.height * (0.28f + dy1)
            )
            val center2 = Offset(
                size.width * (0.76f + dx2),
                size.height * (0.68f + dy2)
            )
            val radius1 = maxDim * 0.52f
            val radius2 = maxDim * 0.48f
            drawCircle(
                brush = Brush.radialGradient(
                    0.0f to accent.copy(alpha = alpha),
                    0.45f to accent.copy(alpha = alpha * 0.35f),
                    1.0f to Color.Transparent,
                    center = center1,
                    radius = radius1
                ),
                radius = radius1,
                center = center1
            )
            drawCircle(
                brush = Brush.radialGradient(
                    0.0f to cyan.copy(alpha = alpha * 0.62f),
                    1.0f to Color.Transparent,
                    center = center2,
                    radius = radius2
                ),
                radius = radius2,
                center = center2
            )
        }
    }
}

private fun Modifier.detectSwipeDown(
    thresholdPx: Float,
    onSwipeDown: () -> Unit,
    onDragStart: (() -> Unit)? = null,
    onDragDelta: ((Float) -> Unit)? = null,
    onDragEnd: ((velocityPxPerSec: Float) -> Unit)? = null
): Modifier = pointerInput(thresholdPx, onDragDelta != null) {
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
                onDragEnd?.invoke(vy)
            }
            totalDragY = 0f
            triggered = false
            dragEngaged = false
        },
        onDragCancel = {
            if (dragEngaged) {
                onDragEnd?.invoke(0f)
            }
            totalDragY = 0f
            triggered = false
            dragEngaged = false
        }
    ) { change, dragAmount ->
        totalDragY += dragAmount
        if (onDragDelta != null) {
            if (!dragEngaged && totalDragY > 6f) {
                dragEngaged = true
                onDragStart?.invoke()
            }
            if (dragEngaged) {
                change.consume()
                velocityTracker.addPosition(change.uptimeMillis, change.position)
                onDragDelta(dragAmount)
            }
        } else if (!triggered && totalDragY >= thresholdPx) {
            triggered = true
            onSwipeDown()
        }
    }
}

@Composable
fun NowPlayingScreen(
    state: AriaUiState,
    vm: AriaViewModel,
    onDragStart: (() -> Unit)? = null,
    onDragDelta: ((Float) -> Unit)? = null,
    onDragEnd: ((velocityPxPerSec: Float) -> Unit)? = null,
    contentRevealAlpha: () -> Float = { 1f },
    contentRevealProgress: () -> Float = { 1f }
) {
    val track = state.currentTrack ?: return
    val pagerState = rememberPagerState(pageCount = { 2 })
    val lyricListState = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val settings = state.settings
    val isVinyl = settings?.npCoverMode == "vinyl"
    val context = LocalContext.current

    var blurredCover by remember { mutableStateOf<Bitmap?>(null) }
    var showLyricStyleSheet by remember { mutableStateOf(false) }
    val currentOnCollapse by rememberUpdatedState { vm.setNowPlayingExpanded(false) }
    val currentOnDragStart by rememberUpdatedState(onDragStart)
    val currentOnDragDelta by rememberUpdatedState(onDragDelta)
    val currentOnDragEnd by rememberUpdatedState(onDragEnd)
    val swipeCollapseThresholdPx = with(LocalDensity.current) { 36.dp.toPx() }
    val npBackdrop = rememberLayerBackdrop()

    LaunchedEffect(track.coverUrl) {
        val url = track.coverUrl
        if (url.isNullOrBlank()) {
            blurredCover = null
            return@LaunchedEffect
        }
        val bmp = withContext(Dispatchers.IO) {
            runCatching {
                val req = ImageRequest.Builder(context)
                    .data(url)
                    .allowHardware(false)
                    .size(160)
                    .build()
                val res = context.imageLoader.execute(req)
                if (res is SuccessResult) {
                    fastBlurBitmap(res.drawable.toBitmap(), radius = 10)
                } else null
            }.getOrNull()
        }
        blurredCover = bmp
    }

    val darkStageColors = MaterialTheme.colorScheme.copy(
        onSurface = Color(0xFFF6F8FD),
        onSurfaceVariant = Color(0xFFA6ACC4),
        onBackground = Color(0xFFF6F8FD),
        surface = Color(0xFF0E121B),
        background = Color(0xFF0A0B10)
    )

    val swipeDownModifier = Modifier.detectSwipeDown(
        thresholdPx = swipeCollapseThresholdPx,
        onSwipeDown = { currentOnCollapse() },
        onDragStart = if (onDragDelta != null) ({ currentOnDragStart?.invoke() }) else null,
        onDragDelta = if (onDragDelta != null) ({ delta -> currentOnDragDelta?.invoke(delta) }) else null,
        onDragEnd = if (onDragDelta != null) ({ vy -> currentOnDragEnd?.invoke(vy) }) else null
    )

    // Force dark glass polarity & crisp white tokens on the dark ambient stage
    MaterialTheme(colorScheme = darkStageColors) {
        CompositionLocalProvider(
            LocalAriaDarkTheme provides true,
            LocalContentColor provides Color.White,
            LocalLiquidBackdrop provides npBackdrop
        ) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .clickable(
                        interactionSource = remember { MutableInteractionSource() },
                        indication = null,
                        onClick = {}
                    )
            ) {
                // Live optical backdrop source: pre-blurred cover + ambient shader + depth scrim
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .background(Color(0xFF0A0B10))
                        .layerBackdropSource(npBackdrop)
                ) {
                    AmbientCoverBackground(
                        blurredCover = blurredCover,
                        effect = settings?.npBgEffect ?: "fluid",
                        flowing = settings?.npBgFlow ?: true,
                        intensity = (settings?.npBgIntensity ?: 1.0).toFloat().coerceIn(0.2f, 1.8f),
                        speed = (settings?.npBgSpeed ?: 1.0).toFloat().coerceIn(0.4f, 2.5f),
                        accent = MaterialTheme.colorScheme.primary
                    )

                    Box(
                        modifier = Modifier
                            .fillMaxSize()
                            .background(
                                Brush.verticalGradient(
                                    listOf(
                                        Color(0xFF0A0B10).copy(alpha = 0.45f),
                                        MaterialTheme.colorScheme.primary.copy(alpha = 0.16f),
                                        Color(0xFF0A0B10).copy(alpha = 0.70f),
                                        Color(0xFF08090D).copy(alpha = 0.92f)
                                    )
                                )
                            )
                    )
                }

                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .graphicsLayer {
                            val p = contentRevealProgress()
                            val pClamped = p.coerceIn(0f, 1.08f)
                            alpha = contentRevealAlpha()
                            val scale = 0.94f + 0.06f * pClamped
                            scaleX = scale
                            scaleY = scale
                            translationY = (1f - pClamped) * 28.dp.toPx()
                        }
                        .statusBarsPadding()
                        .navigationBarsPadding()
                ) {
                    // Sleek translucent glass drag handle for swipe-to-dismiss discoverability
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .then(swipeDownModifier)
                            .padding(top = 8.dp, bottom = 2.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Box(
                            modifier = Modifier
                                .size(width = 40.dp, height = 4.dp)
                                .clip(CircleShape)
                                .liquidGlassSurface(
                                    shape = CircleShape,
                                    tint = Color.White.copy(alpha = 0.28f),
                                    highlightAlpha = 1.2f,
                                    borderWidth = 0.6.dp
                                )
                        )
                    }

                    // Top bar with refractive Cover / Lyrics segmented control, source capsule, and Aa / cover-mode pill
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .then(swipeDownModifier)
                            .padding(horizontal = 16.dp, vertical = 6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        NowPlayingGlassIconButton(
                            onClick = { vm.setNowPlayingExpanded(false) },
                            icon = Icons.Rounded.KeyboardArrowDown,
                            contentDescription = "收起",
                            backdrop = npBackdrop,
                            size = 40.dp,
                            iconSize = 26.dp,
                            tint = Color.White,
                            refractionHeight = 10.dp,
                            refractionAmount = 14.dp,
                            chromaticAberration = 0.3f
                        )

                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .padding(horizontal = 10.dp),
                            horizontalAlignment = Alignment.CenterHorizontally
                        ) {
                            LiquidGlassSegmentedControl(
                                items = remember { listOf(0 to "封面", 1 to "歌词") },
                                selected = pagerState.currentPage,
                                onSelect = { idx ->
                                    scope.launch { pagerState.animateScrollToPage(idx) }
                                },
                                backdrop = npBackdrop,
                                height = 36.dp,
                                modifier = Modifier.width(152.dp)
                            )

                            val metaParts = buildList {
                                (state.activeSourceLabel ?: track.source.takeIf { it.isNotBlank() })?.let { add(it) }
                                state.activeQuality?.let { add(it) }
                                state.activeLxSourceName?.takeIf { it.isNotBlank() }?.let { add(it) }
                                if (state.currentPlayFromFavoriteCache) add("已缓存")
                            }
                            val meta = metaParts.joinToString(" · ")
                            if (meta.isNotBlank()) {
                                Spacer(Modifier.height(6.dp))
                                val sourceHighlight = rememberInteractiveHighlightState()
                                Row(
                                    modifier = Modifier
                                        .interactiveHighlight(
                                            state = sourceHighlight,
                                            shape = CircleShape,
                                            highlightColor = Color.White
                                        )
                                        .liquidGlass(
                                            backdrop = npBackdrop,
                                            shape = CircleShape,
                                            blurRadius = 14.dp,
                                            refractionHeight = 10.dp,
                                            refractionAmount = 14.dp,
                                            tint = Color.White.copy(alpha = 0.13f),
                                            highlightAlpha = 1.2f,
                                            drawShadow = false,
                                            depthEffect = 0.25f,
                                            chromaticAberration = 0.3f
                                        )
                                        .clip(CircleShape)
                                        .clickable(
                                            interactionSource = remember { MutableInteractionSource() },
                                            indication = null,
                                            role = Role.Button
                                        ) { vm.openTrackSourceSheet() }
                                        .padding(horizontal = 11.dp, vertical = 4.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(6.dp)
                                            .clip(CircleShape)
                                            .background(MaterialTheme.colorScheme.primary)
                                    )
                                    Text(
                                        text = meta,
                                        style = MaterialTheme.typography.labelSmall,
                                        fontWeight = FontWeight.Medium,
                                        color = Color.White.copy(alpha = 0.94f),
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                        modifier = Modifier.weight(1f, fill = false)
                                    )
                                    Icon(
                                        imageVector = Icons.Rounded.SwapHoriz,
                                        contentDescription = "调整音源",
                                        tint = Color.White.copy(alpha = 0.88f),
                                        modifier = Modifier.size(13.dp)
                                    )
                                }
                            }
                        }

                        if (pagerState.currentPage == 1) {
                            val aaHighlight = rememberInteractiveHighlightState()
                            Box(
                                modifier = Modifier
                                    .height(40.dp)
                                    .interactiveHighlight(
                                        state = aaHighlight,
                                        shape = CircleShape,
                                        highlightColor = Color.White
                                    )
                                    .liquidGlass(
                                        backdrop = npBackdrop,
                                        shape = CircleShape,
                                        blurRadius = 14.dp,
                                        refractionHeight = 10.dp,
                                        refractionAmount = 14.dp,
                                        tint = Color.White.copy(alpha = 0.13f),
                                        highlightAlpha = 1.2f,
                                        drawShadow = false,
                                        depthEffect = 0.25f,
                                        chromaticAberration = 0.3f
                                    )
                                    .clip(CircleShape)
                                    .clickable(
                                        interactionSource = remember { MutableInteractionSource() },
                                        indication = null,
                                        role = Role.Button
                                    ) { showLyricStyleSheet = true }
                                    .padding(horizontal = 14.dp),
                                contentAlignment = Alignment.Center
                            ) {
                                Text(
                                    text = "Aa",
                                    color = Color.White,
                                    fontWeight = FontWeight.SemiBold,
                                    style = MaterialTheme.typography.labelLarge
                                )
                            }
                        } else {
                            NowPlayingGlassIconButton(
                                onClick = {
                                    if (settings != null) {
                                        vm.saveSettings(settings.copy(npCoverMode = if (isVinyl) "square" else "vinyl"))
                                    }
                                },
                                icon = Icons.Rounded.Album,
                                contentDescription = "切换封面模式",
                                backdrop = npBackdrop,
                                size = 40.dp,
                                iconSize = 20.dp,
                                highlighted = isVinyl,
                                tint = Color.White,
                                refractionHeight = 10.dp,
                                refractionAmount = 14.dp,
                                chromaticAberration = 0.3f
                            )
                        }
                    }

                    // Pager: Page 0 = Artwork, Page 1 = Full Lyrics
                    HorizontalPager(
                        state = pagerState,
                        modifier = Modifier
                            .weight(1f)
                            .fillMaxWidth()
                    ) { page ->
                        if (page == 0) {
                            Column(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .then(swipeDownModifier)
                                    .padding(horizontal = 28.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.Center
                            ) {
                                if (isVinyl) {
                                    VinylCoverView(
                                        coverUrl = track.coverUrl,
                                        isPlaying = state.isPlaying,
                                        trackKey = track.trackKey()
                                    )
                                } else {
                                    val coverShape = remember {
                                        BottomBarSquircleShape(CornerSize(26.dp), smoothing = 0.6f)
                                    }
                                    val coverScale by animateFloatAsState(
                                        targetValue = if (state.isPlaying) 1f else 0.94f,
                                        animationSpec = spring(
                                            dampingRatio = 0.72f,
                                            stiffness = Spring.StiffnessMediumLow
                                        ),
                                        label = "squareCoverScale"
                                    )
                                    Box(
                                        modifier = Modifier
                                            .graphicsLayer {
                                                scaleX = coverScale
                                                scaleY = coverScale
                                            }
                                            .shadow(
                                                elevation = 24.dp,
                                                shape = coverShape,
                                                clip = false,
                                                ambientColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.30f),
                                                spotColor = Color.Black.copy(alpha = 0.62f)
                                            )
                                            .clip(coverShape)
                                    ) {
                                        CoverArtwork(
                                            url = track.coverUrl,
                                            size = 286.dp,
                                            cornerRadius = 26.dp,
                                            modifier = Modifier.clip(coverShape)
                                        )
                                    }
                                }

                                Spacer(Modifier.height(24.dp))
                                val curLine = state.activeLyricIndex?.let { state.lyrics.getOrNull(it) }
                                if (curLine != null) {
                                    Column(
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .clickable { scope.launch { pagerState.animateScrollToPage(1) } }
                                    ) {
                                        Text(
                                            text = curLine.text,
                                            color = Color.White.copy(alpha = 0.94f),
                                            style = MaterialTheme.typography.bodyLarge,
                                            fontWeight = FontWeight.Medium,
                                            textAlign = TextAlign.Center,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis
                                        )
                                        if (settings?.showTranslation != false && !curLine.translation.isNullOrBlank()) {
                                            Spacer(Modifier.height(3.dp))
                                            Text(
                                                text = curLine.translation,
                                                color = Color.White.copy(alpha = 0.62f),
                                                style = MaterialTheme.typography.bodySmall,
                                                textAlign = TextAlign.Center,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis
                                            )
                                        }
                                    }
                                }
                            }
                        } else {
                            if (state.lyrics.isEmpty()) {
                                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                                    Text("暂无歌词", color = Color.White.copy(alpha = 0.6f))
                                }
                            } else {
                                val fontSize = (settings?.lyricFontSize ?: 24.0).toFloat().coerceIn(16f, 40f)
                                val lineGap = (settings?.lyricLineGap ?: 20.0).toFloat().coerceIn(8f, 44f).dp
                                val activeScaleTarget = (settings?.lyricActiveScale ?: 1.08).toFloat().coerceIn(1.0f, 1.36f)
                                val dimStrength = (settings?.lyricDimStrength ?: 0.65).toFloat().coerceIn(0f, 1.5f)
                                val blurStrength = (settings?.lyricBlurStrength ?: 0.0).toFloat().coerceIn(0f, 1.5f)
                                val isLeft = settings?.lyricAlign == "left"
                                val inactiveAlpha = (0.58f - dimStrength * 0.24f).coerceIn(0.18f, 0.58f)
                                val showTrans = settings?.showTranslation != false

                                BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
                                    val density = LocalDensity.current
                                    val anchorOffset = (settings?.lyricAnchorOffset ?: 0.0).toFloat().coerceIn(-0.20f, 0.30f)
                                    val anchorRatio = (0.34f + anchorOffset).coerceIn(0.14f, 0.68f)
                                    val centerOffsetPx = with(density) { (maxHeight * anchorRatio).roundToPx() }
                                    val topPad = (maxHeight * anchorRatio - 28.dp).coerceAtLeast(24.dp)
                                    val bottomPad = (maxHeight * (1f - anchorRatio)).coerceAtLeast(120.dp)

                                    LaunchedEffect(state.activeLyricIndex, pagerState.currentPage, centerOffsetPx) {
                                        val idx = state.activeLyricIndex ?: return@LaunchedEffect
                                        if (pagerState.currentPage == 1 && idx in state.lyrics.indices) {
                                            lyricListState.animateScrollToItem(
                                                index = idx,
                                                scrollOffset = -centerOffsetPx
                                            )
                                        }
                                    }

                                    LazyColumn(
                                        state = lyricListState,
                                        contentPadding = PaddingValues(start = 24.dp, end = 24.dp, top = topPad, bottom = bottomPad),
                                        verticalArrangement = Arrangement.spacedBy(lineGap),
                                        modifier = Modifier
                                            .fillMaxSize()
                                            .graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen)
                                            .drawWithContent {
                                                drawContent()
                                                drawRect(
                                                    brush = Brush.verticalGradient(
                                                        0.0f to Color.Transparent,
                                                        0.12f to Color.Black,
                                                        0.84f to Color.Black,
                                                        1.0f to Color.Transparent
                                                    ),
                                                    blendMode = BlendMode.DstIn
                                                )
                                            }
                                    ) {
                                        itemsIndexed(
                                            items = state.lyrics,
                                            key = { idx, line -> "${idx}_${line.timeMs}" }
                                        ) { idx, line ->
                                            val active = idx == state.activeLyricIndex
                                            val scale by animateFloatAsState(
                                                targetValue = if (active) activeScaleTarget else 1.0f,
                                                animationSpec = tween(durationMillis = 260),
                                                label = "lyric_scale"
                                            )
                                            val originX = if (isLeft) 0f else 0.5f

                                            Column(
                                                horizontalAlignment = if (isLeft) Alignment.Start else Alignment.CenterHorizontally,
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .clip(RoundedCornerShape(14.dp))
                                                    .then(
                                                        if (active) {
                                                            Modifier.liquidGlassSurface(
                                                                shape = RoundedCornerShape(14.dp),
                                                                tint = Color.White.copy(alpha = 0.10f),
                                                                highlightAlpha = 0.9f,
                                                                borderWidth = 0.65.dp
                                                            )
                                                        } else {
                                                            Modifier
                                                        }
                                                    )
                                                    .clickable { vm.seekTo(line.timeMs) }
                                                    .padding(horizontal = 14.dp, vertical = 8.dp)
                                                    .graphicsLayer {
                                                        scaleX = scale
                                                        scaleY = scale
                                                        transformOrigin = TransformOrigin(originX, 0.5f)
                                                        if (!active && blurStrength > 0f && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                                                            renderEffect = BlurEffect(blurStrength * 2f, blurStrength * 2f)
                                                        }
                                                    }
                                            ) {
                                                Text(
                                                    text = line.text,
                                                    fontSize = fontSize.sp,
                                                    lineHeight = (fontSize * 1.32f).sp,
                                                    fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                                                    textAlign = if (isLeft) TextAlign.Start else TextAlign.Center,
                                                    color = if (active) Color.White else Color.White.copy(alpha = inactiveAlpha),
                                                    modifier = Modifier.fillMaxWidth()
                                                )
                                                if (showTrans && !line.translation.isNullOrBlank()) {
                                                    Spacer(Modifier.height(4.dp))
                                                    Text(
                                                        text = line.translation,
                                                        fontSize = (fontSize * 0.62f).coerceAtLeast(13f).sp,
                                                        lineHeight = (fontSize * 0.85f).coerceAtLeast(18f).sp,
                                                        textAlign = if (isLeft) TextAlign.Start else TextAlign.Center,
                                                        color = if (active) {
                                                            Color.White.copy(alpha = 0.88f)
                                                        } else {
                                                            Color.White.copy(alpha = (inactiveAlpha * 0.78f).coerceAtLeast(0.14f))
                                                        },
                                                        modifier = Modifier.fillMaxWidth()
                                                    )
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Bottom Track Title + Progress + Optical Liquid Glass Controls
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 24.dp, vertical = 14.dp)
                    ) {
                        val isFav = track.trackKey() in state.favoriteKeys
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = track.name,
                                    style = MaterialTheme.typography.titleLarge,
                                    fontWeight = FontWeight.Bold,
                                    color = Color.White,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                                Text(
                                    text = track.artist,
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = Color.White.copy(alpha = 0.76f),
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                            NowPlayingGlassIconButton(
                                onClick = { vm.toggleFavorite(track) },
                                icon = if (isFav) Icons.Rounded.Favorite else Icons.Rounded.FavoriteBorder,
                                contentDescription = "喜欢",
                                backdrop = npBackdrop,
                                size = 42.dp,
                                iconSize = 21.dp,
                                highlighted = isFav,
                                tint = if (isFav) Color(0xFFFF375F) else Color.White,
                                highlightTint = if (isFav) Color(0xFFFF375F) else Color.White
                            )
                        }

                        Spacer(Modifier.height(10.dp))
                        NowPlayingProgressSection(
                            progressFlow = vm.progress,
                            onSeek = { vm.seekTo(it) }
                        )

                        Spacer(Modifier.height(14.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceEvenly,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            NowPlayingGlassIconButton(
                                onClick = { vm.cyclePlayMode() },
                                icon = when (state.playMode) {
                                    PlayMode.LOOP_LIST -> Icons.Rounded.Repeat
                                    PlayMode.LOOP_ONE -> Icons.Rounded.RepeatOne
                                    PlayMode.SHUFFLE -> Icons.Rounded.Shuffle
                                },
                                contentDescription = "播放模式",
                                backdrop = npBackdrop,
                                size = 44.dp,
                                iconSize = 21.dp,
                                highlighted = state.playMode != PlayMode.LOOP_LIST,
                                tint = Color.White
                            )
                            NowPlayingGlassIconButton(
                                onClick = { vm.playPrev() },
                                icon = Icons.Rounded.SkipPrevious,
                                contentDescription = "上一首",
                                backdrop = npBackdrop,
                                size = 52.dp,
                                iconSize = 28.dp,
                                tint = Color.White,
                                refractionHeight = 12.dp,
                                refractionAmount = 16.dp,
                                chromaticAberration = 0.30f
                            )
                            val playPressState = rememberInteractiveHighlightState()
                            Box(
                                modifier = Modifier
                                    .size(72.dp)
                                    .liquidPressEffect(playPressState, shape = CircleShape)
                                    .liquidGlass(
                                        backdrop = npBackdrop,
                                        shape = CircleShape,
                                        blurRadius = 14.dp,
                                        refractionHeight = 18.dp,
                                        refractionAmount = 22.dp,
                                        tint = Color.White.copy(alpha = 0.18f),
                                        highlightAlpha = 1.35f,
                                        drawShadow = true,
                                        depthEffect = 0.5f,
                                        chromaticAberration = 0.45f,
                                        innerGlowAlpha = 1.2f
                                    )
                                    .clip(CircleShape)
                                    .clickable(
                                        interactionSource = remember { MutableInteractionSource() },
                                        indication = null,
                                        role = Role.Button
                                    ) { vm.togglePlay() },
                                contentAlignment = Alignment.Center
                            ) {
                                Icon(
                                    imageVector = if (state.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                    contentDescription = "播放/暂停",
                                    tint = Color.White,
                                    modifier = Modifier.size(36.dp)
                                )
                            }
                            NowPlayingGlassIconButton(
                                onClick = { vm.playNext() },
                                icon = Icons.Rounded.SkipNext,
                                contentDescription = "下一首",
                                backdrop = npBackdrop,
                                size = 52.dp,
                                iconSize = 28.dp,
                                tint = Color.White,
                                refractionHeight = 12.dp,
                                refractionAmount = 16.dp,
                                chromaticAberration = 0.30f
                            )
                            NowPlayingGlassIconButton(
                                onClick = { vm.setShowQueueSheet(true) },
                                icon = Icons.AutoMirrored.Rounded.QueueMusic,
                                contentDescription = "播放队列",
                                backdrop = npBackdrop,
                                size = 44.dp,
                                iconSize = 21.dp,
                                tint = Color.White
                            )
                        }

                        Spacer(Modifier.height(14.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            NowPlayingGlassPill(
                                label = "音源调整",
                                icon = Icons.Rounded.SwapHoriz,
                                backdrop = npBackdrop,
                                onClick = { vm.openTrackSourceSheet() }
                            )
                            NowPlayingGlassPill(
                                label = "均衡器",
                                icon = Icons.Rounded.Equalizer,
                                backdrop = npBackdrop,
                                onClick = { vm.setShowEqSheet(true) }
                            )
                            NowPlayingGlassPill(
                                label = "歌词样式",
                                leadingText = "Aa",
                                backdrop = npBackdrop,
                                onClick = { showLyricStyleSheet = true }
                            )
                        }
                    }
                }
            }
        }
    }

    if (showLyricStyleSheet && settings != null) {
        LyricStyleBottomSheet(
            settings = settings,
            onDismiss = { showLyricStyleSheet = false },
            vm = vm
        )
    }
}

@Composable
private fun NowPlayingGlassIconButton(
    onClick: () -> Unit,
    icon: ImageVector,
    contentDescription: String?,
    backdrop: LiquidBackdrop?,
    modifier: Modifier = Modifier,
    size: Dp = 44.dp,
    iconSize: Dp = 22.dp,
    highlighted: Boolean = false,
    tint: Color = Color.White,
    highlightTint: Color = MaterialTheme.colorScheme.primary,
    refractionHeight: Dp = 10.dp,
    refractionAmount: Dp = 14.dp,
    chromaticAberration: Float = 0.25f
) {
    val highlightState = rememberInteractiveHighlightState()
    val glassTint = if (highlighted) {
        highlightTint.copy(alpha = 0.26f)
    } else {
        Color.White.copy(alpha = 0.12f)
    }
    Box(
        modifier = modifier
            .size(size)
            .interactiveHighlight(
                state = highlightState,
                shape = CircleShape,
                highlightColor = if (highlighted) highlightTint else Color.White
            )
            .liquidGlass(
                backdrop = backdrop,
                shape = CircleShape,
                blurRadius = 14.dp,
                refractionHeight = refractionHeight,
                refractionAmount = refractionAmount,
                tint = glassTint,
                highlightAlpha = if (highlighted) 1.30f else 1.08f,
                drawShadow = false,
                depthEffect = 0.28f,
                chromaticAberration = chromaticAberration
            )
            .clip(CircleShape)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Button,
                onClick = onClick
            ),
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = tint,
            modifier = Modifier.size(iconSize)
        )
    }
}

@Composable
private fun NowPlayingGlassPill(
    label: String,
    onClick: () -> Unit,
    backdrop: LiquidBackdrop?,
    icon: ImageVector? = null,
    leadingText: String? = null
) {
    val highlightState = rememberInteractiveHighlightState()
    Row(
        modifier = Modifier
            .interactiveHighlight(
                state = highlightState,
                shape = CircleShape,
                highlightColor = Color.White
            )
            .liquidGlass(
                backdrop = backdrop,
                shape = CircleShape,
                blurRadius = 14.dp,
                refractionHeight = 10.dp,
                refractionAmount = 14.dp,
                tint = Color.White.copy(alpha = 0.12f),
                highlightAlpha = 1.12f,
                drawShadow = false,
                depthEffect = 0.22f,
                chromaticAberration = 0.25f
            )
            .clip(CircleShape)
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Button,
                onClick = onClick
            )
            .padding(horizontal = 13.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(5.dp)
    ) {
        if (icon != null) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = Color.White.copy(alpha = 0.92f),
                modifier = Modifier.size(16.dp)
            )
        } else if (!leadingText.isNullOrBlank()) {
            Text(
                text = leadingText,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.Bold,
                color = Color.White.copy(alpha = 0.94f)
            )
        }
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = Color.White.copy(alpha = 0.92f)
        )
    }
}

@Composable
private fun VinylCoverView(
    coverUrl: String?,
    isPlaying: Boolean,
    trackKey: String
) {
    val rotation = remember { Animatable(0f) }
    LaunchedEffect(trackKey) {
        rotation.snapTo(0f)
    }
    LaunchedEffect(isPlaying, trackKey) {
        if (isPlaying) {
            while (isActive) {
                val start = rotation.value % 360f
                rotation.snapTo(start)
                rotation.animateTo(
                    targetValue = start + 360f,
                    animationSpec = tween(durationMillis = 18_000, easing = LinearEasing)
                )
            }
        }
    }

    Box(
        modifier = Modifier
            .size(282.dp)
            .shadow(
                elevation = 24.dp,
                shape = CircleShape,
                clip = false,
                ambientColor = Color.Black.copy(alpha = 0.55f),
                spotColor = Color.Black.copy(alpha = 0.72f)
            )
            .clip(CircleShape),
        contentAlignment = Alignment.Center
    ) {
        // Rotating vinyl disc + concentric micro-grooves + center cover label
        Box(
            modifier = Modifier
                .fillMaxSize()
                .graphicsLayer { rotationZ = rotation.value },
            contentAlignment = Alignment.Center
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val r = size.minDimension * 0.5f
                val c = Offset(size.width * 0.5f, size.height * 0.5f)
                drawCircle(
                    brush = Brush.radialGradient(
                        0.0f to Color(0xFF1C1D24),
                        0.66f to Color(0xFF131419),
                        0.93f to Color(0xFF0B0C10),
                        1.0f to Color(0xFF252834),
                        center = c,
                        radius = r
                    ),
                    radius = r,
                    center = c
                )

                val innerGroove = r * 0.65f
                val outerGroove = r * 0.96f
                val ringCount = 20
                for (i in 0 until ringCount) {
                    val t = i.toFloat() / (ringCount - 1).toFloat()
                    val ringR = innerGroove + (outerGroove - innerGroove) * t
                    val isHighlight = i % 2 == 0
                    drawCircle(
                        color = if (isHighlight) {
                            Color.White.copy(alpha = 0.044f)
                        } else {
                            Color.Black.copy(alpha = 0.36f)
                        },
                        radius = ringR,
                        center = c,
                        style = Stroke(width = if (isHighlight) 0.7.dp.toPx() else 1.0.dp.toPx())
                    )
                }

                // Lead-out satin ring around center artwork
                drawCircle(
                    color = Color.White.copy(alpha = 0.08f),
                    radius = r * 0.635f,
                    center = c,
                    style = Stroke(width = 1.2.dp.toPx())
                )
            }

            CoverArtwork(
                url = coverUrl,
                size = 176.dp,
                cornerRadius = 88.dp,
                modifier = Modifier.clip(CircleShape)
            )

            // Metallic center label rim + spindle hole
            Canvas(modifier = Modifier.size(182.dp)) {
                val r = size.minDimension * 0.5f
                val c = Offset(size.width * 0.5f, size.height * 0.5f)
                drawCircle(
                    brush = Brush.linearGradient(
                        colors = listOf(
                            Color.White.copy(alpha = 0.60f),
                            Color(0xFFB4BAC8).copy(alpha = 0.24f),
                            Color.White.copy(alpha = 0.45f),
                            Color(0xFF474C5A).copy(alpha = 0.48f)
                        ),
                        start = Offset.Zero,
                        end = Offset(size.width, size.height)
                    ),
                    radius = r - 1.dp.toPx(),
                    center = c,
                    style = Stroke(width = 2.2.dp.toPx())
                )
                drawCircle(
                    color = Color.Black.copy(alpha = 0.55f),
                    radius = r - 3.dp.toPx(),
                    center = c,
                    style = Stroke(width = 1.dp.toPx())
                )
                drawCircle(
                    color = Color(0xFF0A0B0E),
                    radius = 10.dp.toPx(),
                    center = c
                )
                drawCircle(
                    brush = Brush.linearGradient(
                        colors = listOf(
                            Color.White.copy(alpha = 0.72f),
                            Color(0xFF7B8194).copy(alpha = 0.35f)
                        ),
                        start = c - Offset(10.dp.toPx(), 10.dp.toPx()),
                        end = c + Offset(10.dp.toPx(), 10.dp.toPx())
                    ),
                    radius = 10.dp.toPx(),
                    center = c,
                    style = Stroke(width = 1.6.dp.toPx())
                )
            }
        }

        // Fixed anisotropic specular light reflection arcs across the groove annulus + beveled rim
        Canvas(modifier = Modifier.fillMaxSize()) {
            val r = size.minDimension * 0.5f
            val c = Offset(size.width * 0.5f, size.height * 0.5f)
            val innerR = r * 0.645f
            val outerR = r * 0.975f
            val ringMidR = (innerR + outerR) * 0.5f
            val ringWidth = (outerR - innerR).coerceAtLeast(1f)
            drawCircle(
                brush = Brush.sweepGradient(
                    0.00f to Color.Transparent,
                    0.09f to Color.White.copy(alpha = 0.11f),
                    0.16f to Color.White.copy(alpha = 0.03f),
                    0.25f to Color.Transparent,
                    0.50f to Color.Transparent,
                    0.59f to Color.White.copy(alpha = 0.09f),
                    0.66f to Color.White.copy(alpha = 0.025f),
                    0.75f to Color.Transparent,
                    1.00f to Color.Transparent,
                    center = c
                ),
                radius = ringMidR,
                center = c,
                style = Stroke(width = ringWidth)
            )
            drawCircle(
                brush = Brush.linearGradient(
                    colors = listOf(
                        Color.White.copy(alpha = 0.28f),
                        Color.White.copy(alpha = 0.04f),
                        Color.White.copy(alpha = 0.16f)
                    ),
                    start = Offset.Zero,
                    end = Offset(size.width, size.height)
                ),
                radius = r - 0.75.dp.toPx(),
                center = c,
                style = Stroke(width = 1.2.dp.toPx())
            )
        }
    }
}

@Composable
private fun NowPlayingProgressSection(
    progressFlow: StateFlow<PlaybackProgress>,
    onSeek: (Long) -> Unit
) {
    val prog by progressFlow.collectAsState()
    var isScrubbing by remember { mutableStateOf(false) }
    var scrubMs by remember { mutableFloatStateOf(0f) }
    val maxDur = prog.durationMs.coerceAtLeast(1L).toFloat()
    val shownMs = if (isScrubbing) scrubMs.coerceIn(0f, maxDur) else prog.currentMs.toFloat().coerceIn(0f, maxDur)
    val shownFraction = (shownMs / maxDur).coerceIn(0f, 1f)

    LiquidGlassSlider(
        value = shownFraction,
        onValueChange = { frac ->
            isScrubbing = true
            scrubMs = frac * maxDur
        },
        onValueChangeFinished = {
            if (isScrubbing) {
                onSeek(scrubMs.toLong().coerceIn(0L, prog.durationMs.coerceAtLeast(0L)))
                isScrubbing = false
            }
        },
        valueRange = 0f..1f,
        activeColor = Color.White
    )
    Spacer(Modifier.height(4.dp))
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Text(
            formatDurationMs(shownMs.toLong()),
            style = MaterialTheme.typography.labelSmall,
            color = Color.White.copy(alpha = if (isScrubbing) 0.96f else 0.72f)
        )
        Text(
            formatDurationMs(prog.durationMs),
            style = MaterialTheme.typography.labelSmall,
            color = Color.White.copy(alpha = 0.72f)
        )
    }
}

@Composable
private fun LyricStyleBottomSheet(
    settings: FfiAppSettings,
    onDismiss: () -> Unit,
    vm: AriaViewModel
) {
    LiquidGlassBottomSheet(onDismissRequest = onDismiss) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("歌词排版与样式", style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                LiquidGlassButton(
                    onClick = { vm.resetLyricStyle() },
                    contentPadding = PaddingValues(horizontal = 14.dp, vertical = 7.dp)
                ) {
                    Text("恢复默认", style = MaterialTheme.typography.labelMedium)
                }
            }

            LiquidGlassSection(title = "版式与显示") {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("对齐方式", style = MaterialTheme.typography.bodyMedium)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        LiquidGlassChip(
                            selected = settings.lyricAlign != "left",
                            onClick = { vm.saveSettings(settings.copy(lyricAlign = "center")) },
                            label = "居中对齐"
                        )
                        LiquidGlassChip(
                            selected = settings.lyricAlign == "left",
                            onClick = { vm.saveSettings(settings.copy(lyricAlign = "left")) },
                            label = "左对齐"
                        )
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("显示双语翻译歌词", style = MaterialTheme.typography.bodyMedium)
                    LiquidGlassSwitch(
                        checked = settings.showTranslation,
                        onCheckedChange = { vm.saveSettings(settings.copy(showTranslation = it)) }
                    )
                }
            }

            LiquidGlassSection(title = "排版与视觉参数") {
                val anchorOffset = settings.lyricAnchorOffset.toFloat().coerceIn(-0.20f, 0.30f)
                val anchorLabel = when {
                    kotlin.math.abs(anchorOffset) < 0.01f -> "默认位置"
                    anchorOffset < 0f -> "偏高 -${(kotlin.math.abs(anchorOffset) * 100).toInt()}%"
                    else -> "偏低 +${(anchorOffset * 100).toInt()}%"
                }
                Text("高亮行高度位置：$anchorLabel", style = MaterialTheme.typography.bodySmall)
                LiquidGlassSlider(
                    value = anchorOffset,
                    onValueChange = { v ->
                        val stepped = kotlin.math.round(v * 50f) / 50f
                        vm.previewSettings { it.copy(lyricAnchorOffset = stepped.toDouble()) }
                    },
                    onValueChangeFinished = { vm.persistCurrentSettings() },
                    valueRange = -0.20f..0.30f
                )

                Text("字体大小：${settings.lyricFontSize.toInt()}sp", style = MaterialTheme.typography.bodySmall)
                LiquidGlassSlider(
                    value = settings.lyricFontSize.toFloat().coerceIn(16f, 40f),
                    onValueChange = { v -> vm.previewSettings { it.copy(lyricFontSize = v.toDouble()) } },
                    onValueChangeFinished = { vm.persistCurrentSettings() },
                    valueRange = 16f..40f
                )

                Text("行间距：${settings.lyricLineGap.toInt()}dp", style = MaterialTheme.typography.bodySmall)
                LiquidGlassSlider(
                    value = settings.lyricLineGap.toFloat().coerceIn(8f, 44f),
                    onValueChange = { v -> vm.previewSettings { it.copy(lyricLineGap = v.toDouble()) } },
                    onValueChangeFinished = { vm.persistCurrentSettings() },
                    valueRange = 8f..44f
                )

                Text("高亮行放大：${"%.2f".format(settings.lyricActiveScale)}x", style = MaterialTheme.typography.bodySmall)
                LiquidGlassSlider(
                    value = settings.lyricActiveScale.toFloat().coerceIn(1.0f, 1.36f),
                    onValueChange = { v -> vm.previewSettings { it.copy(lyricActiveScale = v.toDouble()) } },
                    onValueChangeFinished = { vm.persistCurrentSettings() },
                    valueRange = 1.0f..1.36f
                )

                Text("非当前行压暗：${"%.2f".format(settings.lyricDimStrength)}", style = MaterialTheme.typography.bodySmall)
                LiquidGlassSlider(
                    value = settings.lyricDimStrength.toFloat().coerceIn(0f, 1.5f),
                    onValueChange = { v -> vm.previewSettings { it.copy(lyricDimStrength = v.toDouble()) } },
                    onValueChangeFinished = { vm.persistCurrentSettings() },
                    valueRange = 0f..1.5f
                )

                Text("远景柔焦：${"%.2f".format(settings.lyricBlurStrength)}", style = MaterialTheme.typography.bodySmall)
                LiquidGlassSlider(
                    value = settings.lyricBlurStrength.toFloat().coerceIn(0f, 1.5f),
                    onValueChange = { v -> vm.previewSettings { it.copy(lyricBlurStrength = v.toDouble()) } },
                    onValueChangeFinished = { vm.persistCurrentSettings() },
                    valueRange = 0f..1.5f
                )
            }

            Spacer(Modifier.height(12.dp))
        }
    }
}
