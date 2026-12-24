package com.aria.music.ui.theme

import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import com.glassdesign.theme.GlassEffectsTier
import com.glassdesign.theme.GlassLocale
import com.glassdesign.theme.GlassTheme
import com.glassdesign.theme.ThemeMode

val LocalAriaDarkTheme = compositionLocalOf { true }

@Stable
class AriaGlassPreferences(
    initialTier: GlassEffectsTier = GlassEffectsTier.Auto,
    initialTransparency: Float = 0.55f,
) {
    var effectsTier by mutableStateOf(initialTier)
    var transparency by mutableFloatStateOf(initialTransparency.coerceIn(0f, 1f))
}

val LocalAriaGlassPreferences = compositionLocalOf<AriaGlassPreferences?> { null }

fun normalizeAccentKey(raw: String): String = when (raw.trim().lowercase()) {
    "blue", "#0a84ff" -> "blue"
    "pink", "rose", "#ff2d55", "#ff375f" -> "pink"
    "orange", "amber", "#ff9f0a" -> "orange"
    "green", "#30d158" -> "green"
    "teal", "cyan", "#32ade6" -> "teal"
    "purple", "#af52de", "#bf5af2" -> "purple"
    "indigo", "#5e5ce6" -> "indigo"
    else -> "indigo"
}

fun accentColorLabel(raw: String): String = when (normalizeAccentKey(raw)) {
    "blue" -> "海蓝"
    "pink" -> "品红"
    "orange" -> "琥珀"
    "green" -> "翠绿"
    "teal" -> "青碧"
    "purple" -> "紫罗兰"
    else -> "靛紫"
}

fun resolveAccentHex(raw: String): String = when (normalizeAccentKey(raw)) {
    "blue" -> "#0a84ff"
    "pink" -> "#ff375f"
    "orange" -> "#ff9f0a"
    "green" -> "#30d158"
    "teal" -> "#32ade6"
    "purple" -> "#bf5af2"
    else -> "#5e5ce6"
}

fun resolveAccentColor(raw: String): Color = when (normalizeAccentKey(raw)) {
    "blue" -> Color(0xFF0A84FF)
    "pink" -> Color(0xFFFF375F)
    "orange" -> Color(0xFFFF9F0A)
    "green" -> Color(0xFF30D158)
    "teal" -> Color(0xFF32ADE6)
    "purple" -> Color(0xFFBF5AF2)
    else -> Color(0xFF5E5CE6)
}

@Composable
fun AriaTheme(
    themeMode: String = "dark",
    accentColorKey: String = "indigo",
    effectsTier: GlassEffectsTier = GlassEffectsTier.Auto,
    content: @Composable () -> Unit,
) {
    val resolvedMode = when (themeMode.trim().lowercase()) {
        "light" -> ThemeMode.Light
        "dark" -> ThemeMode.Dark
        else -> ThemeMode.System
    }
    val accentHex = resolveAccentHex(accentColorKey)

    GlassTheme(
        themeMode = resolvedMode,
        accentHex = accentHex,
        effectsTier = effectsTier,
        locale = GlassLocale.ZhCn,
    ) {
        CompositionLocalProvider(
            LocalAriaDarkTheme provides GlassTheme.isDark,
            LocalContentColor provides GlassTheme.colors.textPrimary,
        ) {
            content()
        }
    }
}
