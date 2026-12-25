package com.aria.music.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.aria.music.data.sourceLabel
import com.glassdesign.glass.glassCapsuleShape
import com.glassdesign.icons.GlassIcon
import com.glassdesign.theme.GlassTheme
import com.glassdesign.tokens.GlassGeneratedTokens

private data class PlatformVectorSpec(
    val viewBoxX: Float,
    val viewBoxY: Float,
    val viewBoxW: Float,
    val viewBoxH: Float,
    val pathData: List<String>,
)

/**
 * Canonical official open-source brand SVG marks (filled monochrome silhouettes,
 * sourced verbatim from `canonical_platform_svgs.json`):
 * - `wy`: 网易云音乐 (Remix Icon / vuepress-theme-hope 163music.svg)
 * - `tx`: QQ音乐 (Rhine-Music-Database qq.svg)
 * - `kg`: 酷狗音乐 (vuepress-theme-hope kugou.svg)
 * - `kw`: 酷我音乐 (woshi32s/liziair kuwo.svg)
 */
private val PLATFORM_SPECS = mapOf(
    "wy" to PlatformVectorSpec(
        viewBoxX = 170f,
        viewBoxY = 170f,
        viewBoxW = 684f,
        viewBoxH = 684f,
        pathData = listOf(
            "M605 206c5 0 12 2 17 4 21 5 41 14 58 28 11 9 16 21 13 35-4 12-11 21-23 24-13 4-23 0-32-7-12-8-26-15-42-14-14 2-26 16-26 28l3 18 9 30c0 1 2 3 4 3 36 2 70 14 100 35 29 21 52 48 70 81 12 24 19 49 21 75 1 35-2 70-16 102-33 75-89 124-170 147a281 281 0 0 1-354-221c-14-86 7-163 65-228 31-36 70-63 115-80 16-5 34 0 42 12 9 14 7 32-5 42-3 4-7 5-12 7-70 28-116 77-133 147-18 69-2 132 43 188 47 58 121 86 195 74 70-11 129-59 154-125 11-33 11-68-1-101-18-41-52-72-95-85h-4l6 23 14 54c10 39 0 74-27 102-26 26-57 39-94 35-42-3-70-26-90-61-10-19-14-39-15-60-2-33 7-65 26-91 21-30 51-49 84-61l9-4-6-21c-1-9-5-19-7-28-3-28 6-52 25-73 16-18 35-29 60-30 1 0 5 0 7-2 5-2 8-2 12-2m-74 218c-21 7-38 15-51 31a82 82 0 0 0-15 72c3 14 10 25 21 33 15 11 35 11 51 0 15-10 22-28 19-45l-16-60c-3-10-5-21-9-31",
        ),
    ),
    "tx" to PlatformVectorSpec(
        viewBoxX = 0f,
        viewBoxY = 0f,
        viewBoxW = 24f,
        viewBoxH = 24f,
        pathData = listOf(
            "M13.77 14.09C13.52 13.72 13.27 13.38 13.03 13.05C12.09 11.75 11.15 10.45 10.21 9.16C9.61 8.33 9.02 7.51 8.41 6.69C8.23 6.45 8.21 6.19 8.29 5.91C8.46 5.33 8.87 4.93 9.35 4.60C10.22 4.00 11.21 3.69 12.25 3.50C13.15 3.35 14.04 3.16 14.83 2.66C15.05 2.52 15.23 2.34 15.42 2.18C15.47 2.14 15.52 2.09 15.62 2.00C15.69 2.32 15.75 2.58 15.80 2.85C15.93 3.63 15.88 4.40 15.53 5.12C15.05 6.10 14.26 6.71 13.23 7.02C12.61 7.22 11.96 7.27 11.30 7.27C11.25 7.27 11.20 7.28 11.12 7.29C11.28 7.57 11.43 7.84 11.58 8.09C12.21 9.13 12.85 10.16 13.47 11.20L15.54 14.62C15.72 14.92 15.91 15.21 16.08 15.52C16.49 16.21 16.78 16.94 16.72 17.78C16.67 18.60 16.37 19.31 15.86 19.94C15.03 20.96 13.95 21.56 12.66 21.79C11.44 22.00 10.28 21.87 9.21 21.25C8.00 20.56 7.22 19.31 7.40 17.82C7.52 16.84 8.01 16.03 8.73 15.36C9.49 14.66 10.41 14.23 11.42 14.03C12.17 13.88 12.92 13.89 13.66 14.09C13.68 14.09 13.71 14.09 13.77 14.09Z",
        ),
    ),
    "kg" to PlatformVectorSpec(
        viewBoxX = 335f,
        viewBoxY = 310f,
        viewBoxW = 365f,
        viewBoxH = 385f,
        pathData = listOf(
            "M554 530l101 129h-92l-77-111a77 77 0 0 1-16-45l-14 156h-69l27-291h69l-12 131c1-13 10-19 10-19l111-112h85L558 488c-21 21-4 42-4 42",
        ),
    ),
    "kw" to PlatformVectorSpec(
        viewBoxX = 10f,
        viewBoxY = 10f,
        viewBoxW = 1004f,
        viewBoxH = 1004f,
        pathData = listOf(
            "M154.01256 137.260106l68.760073 68.270001s7.391083 23.41343-6.901011 32.284729c0 0-39.925849 34.004981-28.344152 74.920975 0 0 4.680686 31.794657 50.027328 45.096606 0 0 24.393573 1.480217 30.314441-2.710397 0 0 44.856571-25.87379 50.027328-60.628881 0 0 5.420794-17.002491-6.901011-41.156029L210.450828 147.121551s34.995126-13.061913 46.576823-48.797148c0 0 9.361371-38.935703-4.930723-57.668448 0 0-4.44065-5.910866-11.33166 0 0 0-28.834224 26.613899-44.356497 29.324296 0 0-8.381228 3.700542-14.052059 2.46036 0 0-12.571842 0-25.633755 12.571842 0 0-22.923358 27.604044-2.710397 52.247653z",
            "M95.353968 331.768599s-25.133682 66.729775-30.804513 153.972554c0 0-5.060741 133.329531 11.091625 196.168736 0 0 23.993515 99.314548 50.027328 134.309674 0 0 46.826859 72.70065 94.633863 98.824477 0 0 79.111589 47.316931 135.049783 56.18823 0 0 46.576823 11.581697 89.213068 13.31195h150.582058s126.178483-20.703033 146.631479-34.995126c0 0 111.146281-45.596679 153.292455-123.958158 0 0 56.438267-92.663574 62.839205-184.096967 0 0 12.321805-122.477941 2.960434-174.975631 0 0-13.551985-119.527509-39.185741-161.913718 0 0-37.705523-98.684456-138.750324-153.092426 0 0-84.042311-47.756996-185.577184-52.687718 0 0-182.366714-17.252527-275.030288 21.443141 0 0-12.321805 6.220911-13.061913 18.732744 0 0-0.830122 12.071768 9.811437 21.193105 0 0 8.181198 5.670831 18.77275 4.190614 0 0 80.831841-22.183249 116.317038-19.712888 0 0 176.205811-5.170757 213.421263 13.802022 0 0 87.732851 23.41343 127.408664 58.898628 0 0 60.128808 46.826859 86.752707 116.817111 0 0 27.844079 57.058358 32.034693 158.653241 0 0 3.700542 120.327626-5.420794 152.85239 0 0-13.802022 82.312057-35.735235 122.477941 0 0-31.294584 77.631372-119.527509 122.978015 0 0-30.554476 24.503589-144.171118 41.706109 0 0-97.594296 13.852029-187.547473 0 0 0-102.525018-4.000586-187.297436-67.329863 0 0-69.720213-41.116023-103.995234-165.114186 0 0-26.863935-106.855653-17.252527-189.217718 0 0 1.070157-94.193798 19.962924-140.280549l9.121336-27.354007s1.720252-18.732744-18.232671-25.87379c0 0-20.943068-3.830561-28.344152 14.102066z",
            "M496.872784 407.179645l-69.750217 69.570191s-25.173688 16.902476-24.633609 74.61093c0 0-0.150022 24.993661 27.974098 56.628295l66.409728 65.799639s2.340343 60.768902-61.489007 86.472666c0 0-60.048796 27.684055-112.716511-29.664345 0 0-16.542423-14.022054-20.853055-47.636978V395.19789s14.20208-67.839937 77.721385-78.621517c0 0 50.067334-8.151194 83.522235 20.13295 0 0 40.405919 35.955267 33.814953 70.470322z",
            "M443.66499 507.814387l163.353929-162.483801s42.776266-36.435337 100.254686-12.221791c0 0 34.385037 12.461825 53.237798 49.377233 0 0 20.292973 38.355618 1.84027 80.781834 0 0-8.631264 18.212668-17.742599 27.564037l-49.587264 48.927167 53.31781 54.147932s28.144123 31.4046 20.472999 74.550921c0 0-0.960141 41.466074-47.937022 72.390604 0 0-33.074845 23.733477-87.252781 9.35137 0 0-2.880422-0.720105-23.013371-13.421967L450.726024 580.014963s-27.324003-26.673907-7.071035-72.190575z",
        ),
    ),
)

private val PARSED_PATHS: Map<String, List<Path>> by lazy {
    PLATFORM_SPECS.mapValues { (_, spec) ->
        spec.pathData.map { d -> PathParser().parsePathString(d).toPath() }
    }
}

fun platformBrandColor(source: String, isDark: Boolean = true): Color? =
    when (source.lowercase()) {
        "wy" -> if (isDark) Color(0xFFFF4D5E) else Color(0xFFE60026)
        "tx" -> if (isDark) Color(0xFF31D67C) else Color(0xFF00C160)
        "kg" -> if (isDark) Color(0xFF45A8FF) else Color(0xFF0088FF)
        "kw" -> if (isDark) Color(0xFFFFD24A) else Color(0xFFF5A623)
        else -> null
    }

@Composable
fun rememberPlatformBrandColor(source: String): Color? {
    val isDark = GlassTheme.colors.isDark
    return remember(source, isDark) { platformBrandColor(source, isDark) }
}

fun platformShortLabel(source: String): String = when (source.lowercase()) {
    "all" -> "全平台"
    "wy" -> "网易云"
    "tx" -> "QQ音乐"
    "kg" -> "酷狗"
    "kw" -> "酷我"
    "local" -> "本地"
    else -> sourceLabel(source)
}

/**
 * Renders the real official open-source monochrome brand silhouette (`wy`, `tx`, `kg`, `kw`),
 * aspect-fitted from its exact SVG `viewBox`.
 *
 * - Default (`branded = false`): monochrome `tint` (use `colors.textGlass1` inside dark glass top-bar capsules!).
 * - `branded = true`: theme-adaptive high-visibility brand color (`brandColorDark` in dark mode).
 */
@Composable
fun PlatformIcon(
    source: String,
    modifier: Modifier = Modifier,
    size: Dp = 18.dp,
    tint: Color = LocalContentColor.current,
    branded: Boolean = false,
) {
    val key = source.lowercase()
    val isDark = GlassTheme.colors.isDark
    val resolvedTint = if (branded) {
        platformBrandColor(key, isDark) ?: tint
    } else {
        tint
    }

    if (key == "all") {
        GlassIcon(
            key = GlassGeneratedTokens.IconKey.GRID_2X2,
            size = size,
            tint = resolvedTint,
            modifier = modifier,
        )
        return
    }

    if (key == "local") {
        GlassIcon(
            key = GlassGeneratedTokens.IconKey.HARD_DRIVE,
            size = size,
            tint = resolvedTint,
            modifier = modifier,
        )
        return
    }

    val spec = PLATFORM_SPECS[key]
    val paths = PARSED_PATHS[key]
    if (spec == null || paths.isNullOrEmpty()) {
        GlassIcon(
            key = GlassGeneratedTokens.MediaIconKey.MUSIC,
            size = size,
            tint = resolvedTint,
            modifier = modifier,
        )
        return
    }

    Canvas(modifier = modifier.size(size)) {
        val sx = this.size.width / spec.viewBoxW
        val sy = this.size.height / spec.viewBoxH
        val fitScale = minOf(sx, sy)
        val drawW = spec.viewBoxW * fitScale
        val drawH = spec.viewBoxH * fitScale
        val offsetX = (this.size.width - drawW) * 0.5f
        val offsetY = (this.size.height - drawH) * 0.5f

        withTransform({
            translate(left = offsetX, top = offsetY)
            scale(scaleX = fitScale, scaleY = fitScale, pivot = Offset.Zero)
            translate(left = -spec.viewBoxX, top = -spec.viewBoxY)
        }) {
            paths.forEach { path ->
                drawPath(path = path, color = resolvedTint)
            }
        }
    }
}

/**
 * Compact capsule pill displaying an official [PlatformIcon] and optional short label.
 */
@Composable
fun PlatformBadge(
    source: String,
    modifier: Modifier = Modifier,
    showLabel: Boolean = true,
    branded: Boolean = true,
    labelOverride: String? = null,
) {
    val colors = GlassTheme.colors
    val shape = glassCapsuleShape()
    val brand = if (branded) platformBrandColor(source, colors.isDark) else null
    val bgColor = if (brand != null) {
        brand.copy(alpha = if (colors.isDark) 0.18f else 0.11f)
    } else {
        colors.surfaceControl
    }
    val fgColor = brand ?: colors.textSecondary
    val text = labelOverride ?: platformShortLabel(source)

    Row(
        modifier = modifier
            .clip(shape)
            .background(bgColor, shape)
            .padding(horizontal = if (showLabel) 7.dp else 5.dp, vertical = 2.5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        PlatformIcon(
            source = source,
            size = if (showLabel) 12.dp else 13.dp,
            tint = fgColor,
            branded = false,
        )
        if (showLabel) {
            Text(
                text = text,
                color = if (branded && brand != null) colors.textPrimary.copy(alpha = 0.90f) else colors.textSecondary,
                fontSize = GlassGeneratedTokens.Typography.fs11,
                fontWeight = FontWeight.Medium,
                maxLines = 1,
            )
        }
    }
}
