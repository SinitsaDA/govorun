package ru.sinitsada.govorun.ime

import android.content.Context
import android.os.Build
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import ru.sinitsada.govorun.model.KeyboardStyle

data class KeyboardPalette(
    val isDark: Boolean,
    val resolvedBrandName: String,
    val background: Color,
    val toolbarDivider: Color,
    val keyBg: Color,
    val keyPressedBg: Color,
    val specialKeyBg: Color,
    val specialKeyPressedBg: Color,
    val shiftActiveBg: Color,
    val keyText: Color,
    val secondaryText: Color,
    val specialIconTint: Color,
    val toolbarIconTint: Color,
    val statusText: Color,
    val accent: Color,
    val accentPressed: Color,
    val onAccent: Color,
    val micPillBg: Color,
    val micPillText: Color,
    val glassBg: Color,
    val glassBorderStart: Color,
    val glassBorderEnd: Color,
    val glassTextCommitted: Color,
    val glassTextPartial: Color,
    val glassHintText: Color,
    val keyCornerRadius: Dp,
    val specialCornerRadius: Dp,
    val spaceCornerRadius: Dp,
    val enterCornerRadius: Dp,
    val keyGapHorizontal: Dp,
    val rowGapVertical: Dp,
    val keyElevation: Dp,
    val keyFontWeight: FontWeight
)

object KeyboardThemeResolver {
    fun detectDeviceStyle(): KeyboardStyle {
        val m = Build.MANUFACTURER.orEmpty().lowercase()
        val b = Build.BRAND.orEmpty().lowercase()
        return when {
            m.contains("samsung") || b.contains("samsung") -> KeyboardStyle.SAMSUNG
            m.contains("xiaomi") || m.contains("redmi") || m.contains("poco") ||
                b.contains("xiaomi") || b.contains("redmi") || b.contains("poco") -> KeyboardStyle.XIAOMI
            m.contains("oppo") || m.contains("oneplus") || m.contains("realme") ||
                b.contains("oppo") || b.contains("oneplus") || b.contains("realme") -> KeyboardStyle.OPPO
            else -> KeyboardStyle.MATERIAL_YOU
        }
    }

    fun resolve(context: Context, requestedStyle: KeyboardStyle, isDark: Boolean): KeyboardPalette {
        val effective = if (requestedStyle == KeyboardStyle.AUTO) detectDeviceStyle() else requestedStyle
        return when (effective) {
            KeyboardStyle.SAMSUNG -> samsungPalette(context, isDark)
            KeyboardStyle.XIAOMI -> xiaomiPalette(isDark)
            KeyboardStyle.OPPO -> oppoPalette(isDark)
            KeyboardStyle.MATERIAL_YOU, KeyboardStyle.AUTO -> materialYouPalette(context, isDark)
        }
    }

    private fun systemAccentOr(context: Context, isDark: Boolean, fallback: Color): Color {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val scheme = runCatching {
                if (isDark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
            }.getOrNull()
            if (scheme != null) {
                return scheme.primary
            }
        }
        return fallback
    }

    private fun samsungPalette(context: Context, isDark: Boolean): KeyboardPalette {
        val accent = Color(0xFF3E82F7) // Signature Samsung One UI neutral blue accent
        val dynamicHint = systemAccentOr(context, isDark, accent)
        return if (isDark) {
            // Authentic Samsung One UI Dark Keyboard (pure neutral graphite/charcoal, zero blue tint)
            KeyboardPalette(
                isDark = true,
                resolvedBrandName = "Samsung One UI",
                background = Color(0xFF171719),
                toolbarDivider = Color(0xFF27272A),
                keyBg = Color(0xFF3A3A3E),
                keyPressedBg = Color(0xFF54545A),
                specialKeyBg = Color(0xFF2B2B2F),
                specialKeyPressedBg = Color(0xFF434349),
                shiftActiveBg = Color(0xFF56565E),
                keyText = Color(0xFFFAFAFA),
                secondaryText = Color(0xFFA0A0A8),
                specialIconTint = Color(0xFFE6E6EB),
                toolbarIconTint = Color(0xFFB8B8C0),
                statusText = Color(0xFF8E8E96),
                accent = accent,
                accentPressed = Color(0xFF2B6CE0),
                onAccent = Color.White,
                micPillBg = accent,
                micPillText = Color.White,
                glassBg = Color(0xFF202024),
                glassBorderStart = accent,
                glassBorderEnd = dynamicHint,
                glassTextCommitted = Color(0xFFFAFAFA),
                glassTextPartial = Color(0xFF93C5FD),
                glassHintText = Color(0xFFA1A1AA),
                keyCornerRadius = 7.dp,
                specialCornerRadius = 7.dp,
                spaceCornerRadius = 7.dp,
                enterCornerRadius = 7.dp,
                keyGapHorizontal = 5.dp,
                rowGapVertical = 8.dp,
                keyElevation = 1.dp,
                keyFontWeight = FontWeight.Normal
            )
        } else {
            // Authentic Samsung One UI Light Keyboard (cool light gray surface + crisp white keys)
            KeyboardPalette(
                isDark = false,
                resolvedBrandName = "Samsung One UI",
                background = Color(0xFFE9EBEF),
                toolbarDivider = Color(0xFFD5D9E0),
                keyBg = Color(0xFFFFFFFF),
                keyPressedBg = Color(0xFFD8DCE3),
                specialKeyBg = Color(0xFFD7DBE3),
                specialKeyPressedBg = Color(0xFFC2C7D1),
                shiftActiveBg = Color(0xFFBFC6D4),
                keyText = Color(0xFF141416),
                secondaryText = Color(0xFF6B707A),
                specialIconTint = Color(0xFF232529),
                toolbarIconTint = Color(0xFF4B505A),
                statusText = Color(0xFF6B707A),
                accent = Color(0xFF1A73E8),
                accentPressed = Color(0xFF155CC0),
                onAccent = Color.White,
                micPillBg = Color(0xFF1A73E8),
                micPillText = Color.White,
                glassBg = Color(0xFFFDFEFF),
                glassBorderStart = Color(0xFF1A73E8),
                glassBorderEnd = Color(0xFF5B9DFF),
                glassTextCommitted = Color(0xFF111318),
                glassTextPartial = Color(0xFF1A73E8),
                glassHintText = Color(0xFF6B707A),
                keyCornerRadius = 7.dp,
                specialCornerRadius = 7.dp,
                spaceCornerRadius = 7.dp,
                enterCornerRadius = 7.dp,
                keyGapHorizontal = 5.dp,
                rowGapVertical = 8.dp,
                keyElevation = 1.5.dp,
                keyFontWeight = FontWeight.Normal
            )
        }
    }

    private fun xiaomiPalette(isDark: Boolean): KeyboardPalette {
        val accent = Color(0xFF0D84FF)
        return if (isDark) {
            KeyboardPalette(
                isDark = true,
                resolvedBrandName = "Xiaomi HyperOS",
                background = Color(0xFF1A1A1C),
                toolbarDivider = Color(0xFF2A2A2E),
                keyBg = Color(0xFF333337),
                keyPressedBg = Color(0xFF4B4B52),
                specialKeyBg = Color(0xFF26262A),
                specialKeyPressedBg = Color(0xFF3C3C42),
                shiftActiveBg = Color(0xFF4F4F58),
                keyText = Color(0xFFF7F7F8),
                secondaryText = Color(0xFF9C9CA4),
                specialIconTint = Color(0xFFE5E5EA),
                toolbarIconTint = Color(0xFFB4B4BC),
                statusText = Color(0xFF8C8C94),
                accent = accent,
                accentPressed = Color(0xFF006CE0),
                onAccent = Color.White,
                micPillBg = accent,
                micPillText = Color.White,
                glassBg = Color(0xFF222226),
                glassBorderStart = accent,
                glassBorderEnd = Color(0xFF5AA8FF),
                glassTextCommitted = Color.White,
                glassTextPartial = Color(0xFF93C5FD),
                glassHintText = Color(0xFF9C9CA4),
                keyCornerRadius = 8.dp,
                specialCornerRadius = 8.dp,
                spaceCornerRadius = 8.dp,
                enterCornerRadius = 10.dp,
                keyGapHorizontal = 5.dp,
                rowGapVertical = 7.dp,
                keyElevation = 1.dp,
                keyFontWeight = FontWeight.Normal
            )
        } else {
            KeyboardPalette(
                isDark = false,
                resolvedBrandName = "Xiaomi HyperOS",
                background = Color(0xFFECEEF1),
                toolbarDivider = Color(0xFFDADCE2),
                keyBg = Color(0xFFFFFFFF),
                keyPressedBg = Color(0xFFDADDE3),
                specialKeyBg = Color(0xFFDCDEE4),
                specialKeyPressedBg = Color(0xFFC8CBD3),
                shiftActiveBg = Color(0xFFC4C8D2),
                keyText = Color(0xFF18181A),
                secondaryText = Color(0xFF70747D),
                specialIconTint = Color(0xFF25272C),
                toolbarIconTint = Color(0xFF555962),
                statusText = Color(0xFF70747D),
                accent = accent,
                accentPressed = Color(0xFF006CE0),
                onAccent = Color.White,
                micPillBg = accent,
                micPillText = Color.White,
                glassBg = Color(0xFFFFFFFF),
                glassBorderStart = accent,
                glassBorderEnd = Color(0xFF60A5FA),
                glassTextCommitted = Color(0xFF141518),
                glassTextPartial = accent,
                glassHintText = Color(0xFF70747D),
                keyCornerRadius = 8.dp,
                specialCornerRadius = 8.dp,
                spaceCornerRadius = 8.dp,
                enterCornerRadius = 10.dp,
                keyGapHorizontal = 5.dp,
                rowGapVertical = 7.dp,
                keyElevation = 1.5.dp,
                keyFontWeight = FontWeight.Normal
            )
        }
    }

    private fun oppoPalette(isDark: Boolean): KeyboardPalette {
        val accent = Color(0xFF2F6BFF)
        return if (isDark) {
            KeyboardPalette(
                isDark = true,
                resolvedBrandName = "Oppo / OnePlus",
                background = Color(0xFF141416),
                toolbarDivider = Color(0xFF252529),
                keyBg = Color(0xFF2D2D31),
                keyPressedBg = Color(0xFF45454C),
                specialKeyBg = Color(0xFF212125),
                specialKeyPressedBg = Color(0xFF36363C),
                shiftActiveBg = Color(0xFF4B4B54),
                keyText = Color(0xFFF5F5F7),
                secondaryText = Color(0xFF9898A0),
                specialIconTint = Color(0xFFE0E0E6),
                toolbarIconTint = Color(0xFFACACB4),
                statusText = Color(0xFF86868F),
                accent = accent,
                accentPressed = Color(0xFF2056D8),
                onAccent = Color.White,
                micPillBg = accent,
                micPillText = Color.White,
                glassBg = Color(0xFF1D1D21),
                glassBorderStart = accent,
                glassBorderEnd = Color(0xFF6495FF),
                glassTextCommitted = Color.White,
                glassTextPartial = Color(0xFF93C5FD),
                glassHintText = Color(0xFF9898A0),
                keyCornerRadius = 9.dp,
                specialCornerRadius = 9.dp,
                spaceCornerRadius = 9.dp,
                enterCornerRadius = 12.dp,
                keyGapHorizontal = 5.dp,
                rowGapVertical = 8.dp,
                keyElevation = 1.dp,
                keyFontWeight = FontWeight.Normal
            )
        } else {
            KeyboardPalette(
                isDark = false,
                resolvedBrandName = "Oppo / OnePlus",
                background = Color(0xFFEEF0F4),
                toolbarDivider = Color(0xFFDCDEE4),
                keyBg = Color(0xFFFFFFFF),
                keyPressedBg = Color(0xFFDCE0E8),
                specialKeyBg = Color(0xFFDFE3EA),
                specialKeyPressedBg = Color(0xFFCBD1DC),
                shiftActiveBg = Color(0xFFC5CCDA),
                keyText = Color(0xFF141517),
                secondaryText = Color(0xFF6C717A),
                specialIconTint = Color(0xFF24262B),
                toolbarIconTint = Color(0xFF50555F),
                statusText = Color(0xFF6C717A),
                accent = accent,
                accentPressed = Color(0xFF2056D8),
                onAccent = Color.White,
                micPillBg = accent,
                micPillText = Color.White,
                glassBg = Color(0xFFFFFFFF),
                glassBorderStart = accent,
                glassBorderEnd = Color(0xFF6495FF),
                glassTextCommitted = Color(0xFF121316),
                glassTextPartial = accent,
                glassHintText = Color(0xFF6C717A),
                keyCornerRadius = 9.dp,
                specialCornerRadius = 9.dp,
                spaceCornerRadius = 9.dp,
                enterCornerRadius = 12.dp,
                keyGapHorizontal = 5.dp,
                rowGapVertical = 8.dp,
                keyElevation = 1.5.dp,
                keyFontWeight = FontWeight.Normal
            )
        }
    }

    private fun materialYouPalette(context: Context, isDark: Boolean): KeyboardPalette {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            val scheme = runCatching {
                if (isDark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
            }.getOrNull()
            if (scheme != null) {
                return KeyboardPalette(
                    isDark = isDark,
                    resolvedBrandName = "Material You (Gboard)",
                    background = if (isDark) scheme.surfaceContainerLowest else scheme.surfaceContainerLow,
                    toolbarDivider = scheme.outlineVariant.copy(alpha = 0.5f),
                    keyBg = if (isDark) scheme.surfaceContainerHigh else Color.White,
                    keyPressedBg = scheme.surfaceVariant,
                    specialKeyBg = scheme.secondaryContainer.copy(alpha = if (isDark) 0.55f else 0.72f),
                    specialKeyPressedBg = scheme.secondaryContainer,
                    shiftActiveBg = scheme.primaryContainer,
                    keyText = scheme.onSurface,
                    secondaryText = scheme.onSurfaceVariant,
                    specialIconTint = scheme.onSecondaryContainer,
                    toolbarIconTint = scheme.onSurfaceVariant,
                    statusText = scheme.onSurfaceVariant,
                    accent = scheme.primary,
                    accentPressed = scheme.primary.copy(alpha = 0.8f),
                    onAccent = scheme.onPrimary,
                    micPillBg = scheme.primary,
                    micPillText = scheme.onPrimary,
                    glassBg = if (isDark) scheme.surfaceContainerHigh else Color.White,
                    glassBorderStart = scheme.primary,
                    glassBorderEnd = scheme.tertiary,
                    glassTextCommitted = scheme.onSurface,
                    glassTextPartial = scheme.primary,
                    glassHintText = scheme.onSurfaceVariant,
                    keyCornerRadius = 7.dp,
                    specialCornerRadius = 18.dp,
                    spaceCornerRadius = 22.dp,
                    enterCornerRadius = 22.dp,
                    keyGapHorizontal = 5.dp,
                    rowGapVertical = 8.dp,
                    keyElevation = if (isDark) 0.dp else 1.dp,
                    keyFontWeight = FontWeight.Normal
                )
            }
        }

        // Fallback for Android 8-11 (classic Gboard neutral Light/Dark)
        return if (isDark) {
            KeyboardPalette(
                isDark = true,
                resolvedBrandName = "Android (Gboard)",
                background = Color(0xFF1F1F21),
                toolbarDivider = Color(0xFF2F2F33),
                keyBg = Color(0xFF38383C),
                keyPressedBg = Color(0xFF525258),
                specialKeyBg = Color(0xFF2C2C30),
                specialKeyPressedBg = Color(0xFF424248),
                shiftActiveBg = Color(0xFF505058),
                keyText = Color(0xFFF4F4F6),
                secondaryText = Color(0xFF9E9EA6),
                specialIconTint = Color(0xFFE2E2E8),
                toolbarIconTint = Color(0xFFB0B0B8),
                statusText = Color(0xFF8E8E96),
                accent = Color(0xFF8AB4F8),
                accentPressed = Color(0xFF669DF6),
                onAccent = Color(0xFF0A192F),
                micPillBg = Color(0xFF8AB4F8),
                micPillText = Color(0xFF0A192F),
                glassBg = Color(0xFF27272B),
                glassBorderStart = Color(0xFF8AB4F8),
                glassBorderEnd = Color(0xFF669DF6),
                glassTextCommitted = Color.White,
                glassTextPartial = Color(0xFF8AB4F8),
                glassHintText = Color(0xFF9E9EA6),
                keyCornerRadius = 7.dp,
                specialCornerRadius = 18.dp,
                spaceCornerRadius = 22.dp,
                enterCornerRadius = 22.dp,
                keyGapHorizontal = 5.dp,
                rowGapVertical = 8.dp,
                keyElevation = 0.dp,
                keyFontWeight = FontWeight.Normal
            )
        } else {
            KeyboardPalette(
                isDark = false,
                resolvedBrandName = "Android (Gboard)",
                background = Color(0xFFECEFF1),
                toolbarDivider = Color(0xFFD5DADF),
                keyBg = Color.White,
                keyPressedBg = Color(0xFFD8DEE4),
                specialKeyBg = Color(0xFFD7DEE6),
                specialKeyPressedBg = Color(0xFFC2CCD6),
                shiftActiveBg = Color(0xFFBBC7D4),
                keyText = Color(0xFF1F2328),
                secondaryText = Color(0xFF656D76),
                specialIconTint = Color(0xFF24292F),
                toolbarIconTint = Color(0xFF57606A),
                statusText = Color(0xFF656D76),
                accent = Color(0xFF1A73E8),
                accentPressed = Color(0xFF155CC0),
                onAccent = Color.White,
                micPillBg = Color(0xFF1A73E8),
                micPillText = Color.White,
                glassBg = Color.White,
                glassBorderStart = Color(0xFF1A73E8),
                glassBorderEnd = Color(0xFF4F8FF7),
                glassTextCommitted = Color(0xFF1F2328),
                glassTextPartial = Color(0xFF1A73E8),
                glassHintText = Color(0xFF656D76),
                keyCornerRadius = 7.dp,
                specialCornerRadius = 18.dp,
                spaceCornerRadius = 22.dp,
                enterCornerRadius = 22.dp,
                keyGapHorizontal = 5.dp,
                rowGapVertical = 8.dp,
                keyElevation = 1.dp,
                keyFontWeight = FontWeight.Normal
            )
        }
    }
}
