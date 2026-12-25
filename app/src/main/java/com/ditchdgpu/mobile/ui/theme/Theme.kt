package com.ditchdgpu.mobile.ui.theme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
private val DitchColors = darkColorScheme(
    primary = Accent, onPrimary = Canvas,
    secondary = TextSecondary, onSecondary = Canvas,
    background = Canvas, onBackground = TextPrimary,
    surface = SurfacePrimary, onSurface = TextPrimary,
    surfaceVariant = SurfaceSecondary, onSurfaceVariant = TextSecondary,
    outline = BorderSubtle, error = Error
)
@Composable
fun DitchTheme(content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = DitchColors, typography = DitchTypography, content = content)
}
