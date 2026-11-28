package com.aria.music.ui.theme

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext

fun resolveAccentColor(raw: String): Color = when (raw.lowercase()) {
    "blue", "#0a84ff" -> Color(0xFF0A84FF)
    "pink", "rose", "#ff2d55" -> Color(0xFFFF2D55)
    "orange", "amber", "#ff9f0a" -> Color(0xFFFF9F0A)
    "green", "#30d158" -> Color(0xFF30D158)
    "teal", "cyan", "#32ade6" -> Color(0xFF32ADE6)
    "purple", "#af52de" -> Color(0xFFAF52DE)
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
        if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
    } else if (darkTheme) {
        darkColorScheme(
            primary = accent,
            onPrimary = Color.White,
            primaryContainer = accent.copy(alpha = 0.22f),
            onPrimaryContainer = Color.White,
            secondary = Color(0xFF9EA2B8),
            background = Color(0xFF0D0E12),
            surface = Color(0xFF14161D),
            surfaceVariant = Color(0xFF1E212B),
            onBackground = Color(0xFFF3F4F8),
            onSurface = Color(0xFFF3F4F8),
            onSurfaceVariant = Color(0xFFA0A5B8),
        )
    } else {
        lightColorScheme(
            primary = accent,
            onPrimary = Color.White,
            primaryContainer = accent.copy(alpha = 0.14f),
            onPrimaryContainer = accent,
            background = Color(0xFFF7F8FC),
            surface = Color(0xFFFFFFFF),
            surfaceVariant = Color(0xFFEEF0F7),
            onBackground = Color(0xFF12131A),
            onSurface = Color(0xFF12131A),
            onSurfaceVariant = Color(0xFF5D6275),
        )
    }

    MaterialTheme(
        colorScheme = colorScheme,
        content = content
    )
}
