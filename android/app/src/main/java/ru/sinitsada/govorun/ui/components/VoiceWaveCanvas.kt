package ru.sinitsada.govorun.ui.components

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import ru.sinitsada.govorun.model.AnimationStyle
import ru.sinitsada.govorun.ui.theme.GovorunCoral
import ru.sinitsada.govorun.ui.theme.GovorunCyan
import ru.sinitsada.govorun.ui.theme.GovorunEmerald
import ru.sinitsada.govorun.ui.theme.GovorunIndigo
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

@Composable
fun VoiceWaveCanvas(
    style: AnimationStyle,
    level: Float,
    isActive: Boolean,
    isProcessing: Boolean,
    modifier: Modifier = Modifier
) {
    val transition = rememberInfiniteTransition(label = "voiceWave")
    val phase by transition.animateFloat(
        initialValue = 0f,
        targetValue = (2.0 * PI).toFloat(),
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = if (isProcessing) 1100 else 1800, easing = LinearEasing),
            repeatMode = RepeatMode.Restart
        ),
        label = "wavePhase"
    )

    val amp = when {
        isProcessing -> 0.45f
        isActive -> (0.22f + level.coerceIn(0f, 1f) * 0.78f)
        else -> 0.08f
    }

    Canvas(modifier = modifier) {
        when (style) {
            AnimationStyle.FLOW -> drawFlow(phase, amp, isActive, isProcessing)
            AnimationStyle.AURORA -> drawAurora(phase, amp, isActive, isProcessing)
            AnimationStyle.SPECTRUM -> drawSpectrum(phase, amp, isActive, isProcessing)
            AnimationStyle.PULSE -> drawPulse(phase, amp, isActive, isProcessing)
            AnimationStyle.WAVE -> drawBeamWave(phase, amp, isActive, isProcessing)
        }
    }
}

private fun DrawScope.drawFlow(phase: Float, amp: Float, isActive: Boolean, isProcessing: Boolean) {
    val w = size.width
    val h = size.height
    val midY = h / 2f
    val colors = if (isProcessing) {
        listOf(GovorunIndigo, GovorunCyan, GovorunEmerald)
    } else if (isActive) {
        listOf(GovorunCyan, GovorunIndigo, GovorunCoral)
    } else {
        listOf(GovorunCyan.copy(alpha = 0.35f), GovorunIndigo.copy(alpha = 0.25f))
    }

    for (layer in 0..2) {
        val path = Path()
        val freq = 2.2f + layer * 0.7f
        val layerAmp = (h * 0.34f) * amp * (1f - layer * 0.22f)
        val speed = phase * (1f + layer * 0.35f) + layer * 1.1f
        val steps = 48
        for (i in 0..steps) {
            val t = i.toFloat() / steps
            val x = t * w
            val envelope = sin(t * PI).toFloat()
            val y = midY + sin(t * freq * 2f * PI.toFloat() + speed) * layerAmp * envelope
            if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
        }
        drawPath(
            path = path,
            brush = Brush.horizontalGradient(colors),
            alpha = 0.9f - layer * 0.24f,
            style = Stroke(width = (3.5f - layer * 0.8f).dp.toPx(), cap = StrokeCap.Round)
        )
    }
}

private fun DrawScope.drawAurora(phase: Float, amp: Float, isActive: Boolean, isProcessing: Boolean) {
    val w = size.width
    val h = size.height
    val cx1 = w * (0.28f + 0.16f * cos(phase))
    val cx2 = w * (0.72f + 0.16f * sin(phase * 1.2f))
    val radius = h * (0.65f + amp * 0.55f)
    val baseAlpha = if (isActive || isProcessing) 0.52f else 0.16f

    drawCircle(
        brush = Brush.radialGradient(
            colors = listOf(GovorunCyan.copy(alpha = baseAlpha), Color.Transparent),
            center = Offset(cx1, h * 0.5f),
            radius = radius
        ),
        radius = radius,
        center = Offset(cx1, h * 0.5f)
    )
    drawCircle(
        brush = Brush.radialGradient(
            colors = listOf(
                (if (isProcessing) GovorunEmerald else GovorunIndigo).copy(alpha = baseAlpha),
                Color.Transparent
            ),
            center = Offset(cx2, h * 0.5f),
            radius = radius
        ),
        radius = radius,
        center = Offset(cx2, h * 0.5f)
    )

    // Soft glowing horizon line
    drawLine(
        brush = Brush.horizontalGradient(
            listOf(Color.Transparent, GovorunCyan, GovorunIndigo, GovorunEmerald, Color.Transparent)
        ),
        start = Offset(w * 0.08f, h * 0.5f),
        end = Offset(w * 0.92f, h * 0.5f),
        strokeWidth = (2f + amp * 3.5f).dp.toPx(),
        cap = StrokeCap.Round,
        alpha = if (isActive || isProcessing) 0.85f else 0.3f
    )
}

private fun DrawScope.drawSpectrum(phase: Float, amp: Float, isActive: Boolean, isProcessing: Boolean) {
    val bars = 19
    val w = size.width
    val h = size.height
    val spacing = w / (bars + 1)
    val barWidth = (spacing * 0.44f).coerceAtLeast(3.dp.toPx())
    val midY = h / 2f

    for (i in 0 until bars) {
        val norm = (i.toFloat() / (bars - 1)) * 2f - 1f
        val centerWeight = 1f - abs(norm) * 0.65f
        val wave = 0.5f + 0.5f * sin(phase * 1.6f + i * 0.55f)
        val barH = (h * 0.14f + h * 0.72f * amp * centerWeight * wave).coerceAtLeast(6.dp.toPx())
        val x = spacing * (i + 1) - barWidth / 2f
        val color = when {
            isProcessing -> if (i % 2 == 0) GovorunIndigo else GovorunEmerald
            isActive -> if (abs(norm) < 0.35f) GovorunCyan else GovorunIndigo
            else -> GovorunCyan.copy(alpha = 0.35f)
        }
        drawRoundRect(
            color = color,
            topLeft = Offset(x, midY - barH / 2f),
            size = Size(barWidth, barH),
            cornerRadius = CornerRadius(barWidth / 2f, barWidth / 2f)
        )
    }
}

private fun DrawScope.drawPulse(phase: Float, amp: Float, isActive: Boolean, isProcessing: Boolean) {
    val cx = size.width / 2f
    val cy = size.height / 2f
    val maxR = minOf(size.width, size.height) * 0.48f
    val pulseColor = when {
        isProcessing -> GovorunIndigo
        isActive -> GovorunCyan
        else -> GovorunCyan.copy(alpha = 0.35f)
    }

    for (ring in 0..2) {
        val progress = ((phase / (2f * PI.toFloat())) + ring / 3f) % 1f
        val r = maxR * (0.25f + progress * (0.55f + amp * 0.45f))
        val alpha = (1f - progress) * (if (isActive || isProcessing) 0.75f else 0.25f)
        drawCircle(
            color = pulseColor.copy(alpha = alpha),
            radius = r,
            center = Offset(cx, cy),
            style = Stroke(width = (2.5f + amp * 2f).dp.toPx())
        )
    }
}

private fun DrawScope.drawBeamWave(phase: Float, amp: Float, isActive: Boolean, isProcessing: Boolean) {
    val w = size.width
    val h = size.height
    val midY = h / 2f
    val beamCenter = w * (0.5f + 0.38f * sin(phase))
    val beamHalfWidth = w * (0.18f + amp * 0.16f)

    drawLine(
        color = GovorunIndigo.copy(alpha = 0.2f),
        start = Offset(w * 0.06f, midY),
        end = Offset(w * 0.94f, midY),
        strokeWidth = 3.dp.toPx(),
        cap = StrokeCap.Round
    )

    drawLine(
        brush = Brush.horizontalGradient(
            colors = listOf(
                Color.Transparent,
                if (isProcessing) GovorunEmerald else GovorunCyan,
                GovorunIndigo,
                Color.Transparent
            ),
            startX = (beamCenter - beamHalfWidth).coerceAtLeast(0f),
            endX = (beamCenter + beamHalfWidth).coerceAtMost(w)
        ),
        start = Offset((beamCenter - beamHalfWidth).coerceAtLeast(w * 0.06f), midY),
        end = Offset((beamCenter + beamHalfWidth).coerceAtMost(w * 0.94f), midY),
        strokeWidth = (4f + amp * 7f).dp.toPx(),
        cap = StrokeCap.Round,
        alpha = if (isActive || isProcessing) 0.95f else 0.4f
    )
}
