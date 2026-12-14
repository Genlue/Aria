package com.aria.music.ui.liquidglass

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.glassdesign.glass.CrystalBackdrop
import com.glassdesign.glass.CrystalLayerBackdrop
import com.glassdesign.glass.LiquidPressState
import com.glassdesign.glass.crystalBackdropSource
import com.glassdesign.glass.interactiveHighlight as gdInteractiveHighlight
import com.glassdesign.glass.liquidGlass as gdLiquidGlass
import com.glassdesign.glass.liquidGlassSurface as gdLiquidGlassSurface
import com.glassdesign.glass.rememberCrystalLayerBackdrop
import com.glassdesign.glass.rememberLiquidPressState

/**
 * GlassDesign v0.15.7 Android Liquid Glass optical bridge.
 *
 * Delegates all backdrop sampling, G2 continuous squircles, AGSL crystal lens refraction,
 * 7-band chromatic dispersion, dual-peak gravity bloom rim, and clean press highlights
 * directly to `com.glassdesign.glass.*`.
 */

typealias BottomBarSquircleShape = com.glassdesign.glass.BottomBarSquircleShape
typealias LiquidBackdrop = CrystalBackdrop
typealias LayerBackdrop = CrystalLayerBackdrop
typealias LiquidInteractiveState = LiquidPressState
typealias InteractiveHighlightState = LiquidPressState

val LocalLiquidBackdrop = compositionLocalOf<LayerBackdrop?> { null }
val LocalLiquidContentPadding = compositionLocalOf { PaddingValues(bottom = 104.dp) }

@Composable
fun rememberLayerBackdrop(): LayerBackdrop = rememberCrystalLayerBackdrop()

fun Modifier.layerBackdropSource(backdrop: LayerBackdrop): Modifier =
    this.crystalBackdropSource(backdrop)

@Composable
fun rememberInteractiveHighlightState(): InteractiveHighlightState =
    rememberLiquidPressState()

fun Modifier.liquidGlass(
    backdrop: LiquidBackdrop? = null,
    shape: Shape = RoundedCornerShape(22.dp),
    blurRadius: Dp = 6.dp,
    refractionHeight: Dp = 12.dp,
    refractionAmount: Dp = 16.dp,
    tint: Color = Color.Unspecified,
    vibrancySaturation: Float = 1.25f,
    highlightAlpha: Float = 0.72f,
    drawShadow: Boolean = true,
    depthEffect: Float = 0.12f,
    chromaticAberration: Float = 0f,
    innerGlowAlpha: Float = 0.45f,
    livePositionTracking: Boolean = true,
): Modifier = this.gdLiquidGlass(
    backdrop = backdrop,
    shape = shape,
    blurRadius = blurRadius,
    refractionHeight = refractionHeight,
    refractionAmount = refractionAmount,
    tint = tint,
    vibrancySaturation = vibrancySaturation,
    highlightAlpha = highlightAlpha,
    drawShadow = drawShadow,
    depthEffect = depthEffect,
    chromaticAberration = chromaticAberration,
    innerGlowAlpha = innerGlowAlpha,
    livePositionTracking = livePositionTracking,
)

fun Modifier.liquidGlassSurface(
    shape: Shape = RoundedCornerShape(17.dp),
    tint: Color = Color.Unspecified,
    highlightAlpha: Float = 1f,
    borderWidth: Dp = 0.85.dp,
    innerGlow: Boolean = true,
): Modifier = this.gdLiquidGlassSurface(
    shape = shape,
    tint = tint,
    highlightAlpha = highlightAlpha,
    borderWidth = borderWidth,
    innerGlow = innerGlow,
)

fun Modifier.interactiveHighlight(
    state: InteractiveHighlightState,
    shape: Shape = CircleShape,
    highlightColor: Color = Color.Unspecified,
    enabled: Boolean = true,
    enableJelly: Boolean = true,
): Modifier = this.gdInteractiveHighlight(
    state = state,
    shape = shape,
    highlightColor = highlightColor,
    enabled = enabled,
    enableJelly = enableJelly,
)

fun Modifier.liquidPressEffect(
    state: LiquidInteractiveState,
    shape: Shape = CircleShape,
    highlightColor: Color = Color.Unspecified,
    enableJelly: Boolean = true,
): Modifier = this.gdInteractiveHighlight(
    state = state,
    shape = shape,
    highlightColor = highlightColor,
    enabled = true,
    enableJelly = enableJelly,
)
