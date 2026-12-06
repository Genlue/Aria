package com.aria.music.ui.theme

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext

val LocalAriaDarkTheme = compositionLocalOf { true }

fun normalizeAccentKey(raw: String): String = when (raw.trim().lowercase()) {
    "blue", "#0a84ff" -> "blue"
    "pink", "rose", "#ff2d55" -> "pink"
    "orange", "amber", "#ff9f0a" -> "orange"
    "green", "#30d158" -> "green"
    "teal", "cyan", "#32ade6" -> "teal"
    "purple", "#af52de" -> "purple"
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

fun resolveAccentColor(raw: String): Color = when (normalizeAccentKey(raw)) {
    "blue" -> Color(0xFF0A84FF)
    "pink" -> Color(0xFFFF2D55)
    "orange" -> Color(0xFFFF9F0A)
    "green" -> Color(0xFF30D158)
    "teal" -> Color(0xFF32ADE6)
    "purple" -> Color(0xFFAF52DE)
    else -> Color(0xFF5E5CE6) // Indigo
}

@Composable
fun AriaTheme(
    themeMode: String = "dark",
    accentColorKey: String = "indigo",
    content: @Composable () -> Unit
) {
    val darkTheme = when (themeMode.lowercase()) {
        "light" -> false
        "dark" -> true
        else -> isSystemInDarkTheme()
    }
    val accent = resolveAccentColor(accentColorKey)
    val context = LocalContext.current

    val colorScheme = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && themeMode.lowercase() == "system") {
        val dyn = if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        dyn.copy(
            primary = accent,
            primaryContainer = accent.copy(alpha = if (darkTheme) 0.24f else 0.14f)
        )
    } else if (darkTheme) {
        darkColorScheme(
            primary = accent,
            onPrimary = Color.White,
            primaryContainer = accent.copy(alpha = 0.24f),
            onPrimaryContainer = Color.White,
            secondary = Color(0xFFA8AEC6),
            background = Color(0xFF070910),
            surface = Color(0xFF0E121B),
            surfaceVariant = Color(0xFF181D2B),
            onBackground = Color(0xFFF6F8FD),
            onSurface = Color(0xFFF6F8FD),
            onSurfaceVariant = Color(0xFFA6ACC4),
            outline = Color.White.copy(alpha = 0.16f),
            outlineVariant = Color.White.copy(alpha = 0.08f)
        )
    } else {
        lightColorScheme(
            primary = accent,
            onPrimary = Color.White,
            primaryContainer = accent.copy(alpha = 0.15f),
            onPrimaryContainer = accent,
            secondary = Color(0xFF5A6178),
            background = Color(0xFFEFF3FB),
            surface = Color(0xFFFFFFFF),
            surfaceVariant = Color(0xFFE5EBF7),
            onBackground = Color(0xFF0D111D),
            onSurface = Color(0xFF0D111D),
            onSurfaceVariant = Color(0xFF586079),
            outline = Color(0xFF0F172A).copy(alpha = 0.13f),
            outlineVariant = Color(0xFF0F172A).copy(alpha = 0.06f)
        )
    }

    MaterialTheme(
        colorScheme = colorScheme
    ) {
        CompositionLocalProvider(
            LocalAriaDarkTheme provides darkTheme,
            LocalContentColor provides colorScheme.onBackground
        ) {
            content()
        }
    }
}
