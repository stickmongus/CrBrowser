package com.crbrowser.mobile.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

data class CrColors(
    val bg: Color,
    val surface: Color,
    val surfaceElevated: Color,
    val border: Color,
    val text: Color,
    val muted: Color,
    val accent: Color,
    val danger: Color,
    val success: Color,
    val isDark: Boolean
)

val LocalCrColors = staticCompositionLocalOf {
    CrColors(
        bg = Color(0xFF13151B),
        surface = Color(0xFF1C1F28),
        surfaceElevated = Color(0xFF242834),
        border = Color(0x18FFFFFF),
        text = Color(0xFFEEF1F7),
        muted = Color(0xFF94A0B4),
        accent = Color(0xFF4F8CFF),
        danger = Color(0xFFE5484D),
        success = Color(0xFF30A46C),
        isDark = true
    )
}

fun parseHexColor(hex: String, fallback: Color = Color(0xFF4F8CFF)): Color {
    val clean = hex.trim().removePrefix("#")
    return runCatching {
        when (clean.length) {
            6 -> Color(0xFF000000L or clean.toLong(16))
            8 -> Color(clean.toLong(16))
            else -> fallback
        }
    }.getOrDefault(fallback)
}

val CrAccentPresets = listOf(
    "#4f8cff",
    "#7c5cff",
    "#10b981",
    "#f59e0b",
    "#ef4444",
    "#ec4899"
)

@Composable
fun CrBrowserTheme(
    themeMode: String,
    accentHex: String,
    content: @Composable () -> Unit
) {
    val accent = parseHexColor(accentHex)
    val cr = when (themeMode.lowercase()) {
        "midnight" -> CrColors(
            bg = Color(0xFF0A0C12),
            surface = Color(0xFF12151F),
            surfaceElevated = Color(0xFF1A1E2C),
            border = Color(0x1AFFFFFF),
            text = Color(0xFFEEF1F7),
            muted = Color(0xFF8B97AB),
            accent = accent,
            danger = Color(0xFFE5484D),
            success = Color(0xFF30A46C),
            isDark = true
        )
        "light" -> CrColors(
            bg = Color(0xFFF1F4F9),
            surface = Color(0xFFFFFFFF),
            surfaceElevated = Color(0xFFE8ECF4),
            border = Color(0x1A0F172A),
            text = Color(0xFF151922),
            muted = Color(0xFF556070),
            accent = accent,
            danger = Color(0xFFC92A2A),
            success = Color(0xFF1F8A56),
            isDark = false
        )
        else -> CrColors(
            bg = Color(0xFF13151B),
            surface = Color(0xFF1C1F28),
            surfaceElevated = Color(0xFF242834),
            border = Color(0x18FFFFFF),
            text = Color(0xFFEEF1F7),
            muted = Color(0xFF94A0B4),
            accent = accent,
            danger = Color(0xFFE5484D),
            success = Color(0xFF30A46C),
            isDark = true
        )
    }

    val colorScheme = if (cr.isDark) {
        darkColorScheme(
            primary = cr.accent,
            background = cr.bg,
            surface = cr.surface,
            surfaceVariant = cr.surfaceElevated,
            onPrimary = Color.White,
            onBackground = cr.text,
            onSurface = cr.text,
            onSurfaceVariant = cr.muted,
            error = cr.danger
        )
    } else {
        lightColorScheme(
            primary = cr.accent,
            background = cr.bg,
            surface = cr.surface,
            surfaceVariant = cr.surfaceElevated,
            onPrimary = Color.White,
            onBackground = cr.text,
            onSurface = cr.text,
            onSurfaceVariant = cr.muted,
            error = cr.danger
        )
    }

    CompositionLocalProvider(LocalCrColors provides cr) {
        MaterialTheme(
            colorScheme = colorScheme,
            content = content
        )
    }
}
