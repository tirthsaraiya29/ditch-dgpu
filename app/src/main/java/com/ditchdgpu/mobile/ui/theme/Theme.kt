package com.ditchdgpu.mobile.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

enum class ThemeMode(val label: String) {
    System("System"),
    Light("Light"),
    Dark("Dark"),
}

@Immutable
data class DitchColors(
    val canvas: Color,
    val surface: Color,
    val panel: Color,
    val elevated: Color,
    val border: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val textMuted: Color,
    val accent: Color,
    val accentInk: Color,
    val warning: Color,
    val error: Color,
    val success: Color,
)

private val DarkPalette = DitchColors(
    canvas = DarkCanvas,
    surface = DarkSurfacePrimary,
    panel = DarkSurfaceSecondary,
    elevated = DarkSurfaceElevated,
    border = DarkBorderSubtle,
    textPrimary = DarkTextPrimary,
    textSecondary = DarkTextSecondary,
    textMuted = DarkTextMuted,
    accent = DarkAccent,
    accentInk = DarkAccentInk,
    warning = DarkWarning,
    error = DarkOffline,
    success = DarkOnline,
)

private val LightPalette = DitchColors(
    canvas = LightCanvas,
    surface = LightSurfacePrimary,
    panel = LightSurfaceSecondary,
    elevated = LightSurfaceElevated,
    border = LightBorderSubtle,
    textPrimary = LightTextPrimary,
    textSecondary = LightTextSecondary,
    textMuted = LightTextMuted,
    accent = LightAccent,
    accentInk = LightAccentInk,
    warning = LightWarning,
    error = LightOffline,
    success = LightOnline,
)

val LocalDitchColors = staticCompositionLocalOf { DarkPalette }

@Composable
fun DitchTheme(themeMode: ThemeMode = ThemeMode.Dark, content: @Composable () -> Unit) {
    val isDark = when (themeMode) {
        ThemeMode.System -> isSystemInDarkTheme()
        ThemeMode.Light -> false
        ThemeMode.Dark -> true
    }
    val palette = if (isDark) DarkPalette else LightPalette
    val scheme = if (isDark) {
        darkColorScheme(
            background = palette.canvas,
            surface = palette.surface,
            surfaceVariant = palette.panel,
            primary = palette.accent,
            onPrimary = palette.accentInk,
            onBackground = palette.textPrimary,
            onSurface = palette.textPrimary,
            onSurfaceVariant = palette.textSecondary,
            outline = palette.border,
            error = palette.error,
        )
    } else {
        lightColorScheme(
            background = palette.canvas,
            surface = palette.surface,
            surfaceVariant = palette.panel,
            primary = palette.accent,
            onPrimary = palette.accentInk,
            onBackground = palette.textPrimary,
            onSurface = palette.textPrimary,
            onSurfaceVariant = palette.textSecondary,
            outline = palette.border,
            error = palette.error,
        )
    }
    CompositionLocalProvider(LocalDitchColors provides palette) {
        MaterialTheme(colorScheme = scheme, typography = DitchTypography, content = content)
    }
}
