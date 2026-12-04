package ru.sinitsada.govorun.ui.theme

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

val GovorunCyan = Color(0xFF3E82F7)
val GovorunIndigo = Color(0xFF6366F1)
val GovorunEmerald = Color(0xFF22C55E)
val GovorunCoral = Color(0xFFEF4444)
val GovorunSlateBg = Color(0xFF121214)
val GovorunSurface = Color(0xFF1D1D20)
val GovorunSurfaceHigh = Color(0xFF2A2A2F)

private val NeutralDarkColors = darkColorScheme(
    primary = Color(0xFF5A9BFF),
    onPrimary = Color(0xFF061B38),
    primaryContainer = Color(0xFF1C3254),
    onPrimaryContainer = Color(0xFFD6E6FF),
    secondary = Color(0xFF93C5FD),
    onSecondary = Color(0xFF0E233C),
    secondaryContainer = Color(0xFF28282D),
    onSecondaryContainer = Color(0xFFE4E4E7),
    tertiary = GovorunEmerald,
    error = GovorunCoral,
    background = Color(0xFF111113),
    onBackground = Color(0xFFF4F4F5),
    surface = Color(0xFF1C1C1F),
    onSurface = Color(0xFFF4F4F5),
    surfaceVariant = Color(0xFF2A2A2F),
    onSurfaceVariant = Color(0xFFA1A1AA),
    outline = Color(0xFF3F3F46)
)

private val NeutralLightColors = lightColorScheme(
    primary = Color(0xFF1A73E8),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE3EEFF),
    onPrimaryContainer = Color(0xFF0B3066),
    secondary = Color(0xFF4F46E5),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFE9ECF2),
    onSecondaryContainer = Color(0xFF1F242D),
    tertiary = Color(0xFF16A34A),
    error = Color(0xFFDC2626),
    background = Color(0xFFF5F6F8),
    onBackground = Color(0xFF141518),
    surface = Color.White,
    onSurface = Color(0xFF141518),
    surfaceVariant = Color(0xFFE5E7EC),
    onSurfaceVariant = Color(0xFF525866),
    outline = Color(0xFFCFD4DD)
)

@Composable
fun GovorunTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    dynamicColor: Boolean = true,
    content: @Composable () -> Unit
) {
    val context = LocalContext.current
    val colorScheme = when {
        dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        }
        darkTheme -> NeutralDarkColors
        else -> NeutralLightColors
    }

    MaterialTheme(
        colorScheme = colorScheme,
        content = content
    )
}
