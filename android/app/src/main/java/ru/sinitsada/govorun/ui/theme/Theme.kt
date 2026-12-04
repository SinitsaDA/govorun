package ru.sinitsada.govorun.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

val GovorunCyan = Color(0xFF38BDF8)
val GovorunIndigo = Color(0xFF818CF8)
val GovorunEmerald = Color(0xFF34D399)
val GovorunCoral = Color(0xFFFB7185)
val GovorunSlateBg = Color(0xFF0B1120)
val GovorunSurface = Color(0xFF131C31)
val GovorunSurfaceHigh = Color(0xFF1D2942)

private val DarkColors = darkColorScheme(
    primary = GovorunCyan,
    onPrimary = Color(0xFF042235),
    primaryContainer = Color(0xFF10334E),
    onPrimaryContainer = Color(0xFFBAE6FD),
    secondary = GovorunIndigo,
    onSecondary = Color(0xFF15193B),
    secondaryContainer = Color(0xFF262B5A),
    onSecondaryContainer = Color(0xFFE0E7FF),
    tertiary = GovorunEmerald,
    error = GovorunCoral,
    background = GovorunSlateBg,
    onBackground = Color(0xFFE2E8F0),
    surface = GovorunSurface,
    onSurface = Color(0xFFE2E8F0),
    surfaceVariant = GovorunSurfaceHigh,
    onSurfaceVariant = Color(0xFF94A3B8),
    outline = Color(0xFF334155)
)

private val LightColors = lightColorScheme(
    primary = Color(0xFF0284C7),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE0F2FE),
    onPrimaryContainer = Color(0xFF0C4A6E),
    secondary = Color(0xFF4F46E5),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFE0E7FF),
    onSecondaryContainer = Color(0xFF312E81),
    tertiary = Color(0xFF059669),
    error = Color(0xFFE11D48),
    background = Color(0xFFF8FAFC),
    onBackground = Color(0xFF0F172A),
    surface = Color.White,
    onSurface = Color(0xFF0F172A),
    surfaceVariant = Color(0xFFE2E8F0),
    onSurfaceVariant = Color(0xFF475569),
    outline = Color(0xFFCBD5E1)
)

@Composable
fun GovorunTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit
) {
    MaterialTheme(
        colorScheme = if (darkTheme) DarkColors else LightColors,
        content = content
    )
}
