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
import kotlin.math.exp
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.tanh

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
            AnimationStyle.DOT_SCOPE -> drawDotScope(phase, amp, isActive, isProcessing)
            AnimationStyle.FLOW -> drawFlow(phase, amp, isActive, isProcessing)
            AnimationStyle.AURORA -> drawAurora(phase, amp, isActive, isProcessing)
            AnimationStyle.SPECTRUM -> drawSpectrum(phase, amp, isActive, isProcessing)
            AnimationStyle.PULSE -> drawPulse(phase, amp, isActive, isProcessing)
            AnimationStyle.WAVE -> drawBeamWave(phase, amp, isActive, isProcessing)
        }
    }
}

private fun DrawScope.drawDotScope(phase: Float, amp: Float, isActive: Boolean, isProcessing: Boolean) {
    val w = size.width
    val h = size.height
    if (w <= 0f || h <= 0f) return

    // Deep obsidian rounded plate (Dictator style)
    drawRoundRect(
        color = Color(0xF0111114),
        topLeft = Offset.Zero,
        size = Size(w, h),
        cornerRadius = CornerRadius(h * 0.5f, h * 0.5f)
    )
    drawRoundRect(
        color = Color.White.copy(alpha = 0.12f),
        topLeft = Offset(0.5f, 0.5f),
        size = Size(w - 1f, h - 1f),
        cornerRadius = CornerRadius(h * 0.5f, h * 0.5f),
        style = Stroke(width = 1f)
    )

    val cols = if (w < 260f) 29 else 43
    val rows = 9
    val padX = h * 0.34f
    val padY = h * 0.14f
    val pitch = minOf((w - padX * 2f) / (cols - 1).coerceAtLeast(1), (h - padY * 2f) / (rows - 1))
    val totalW = (cols - 1) * pitch
    val totalH = (rows - 1) * pitch
    val startX = (w - totalW) * 0.5f
    val startY = (h - totalH) * 0.5f
    val midRow = (rows - 1) * 0.5f
    val halfRow = midRow - 0.35f
    val tau = (2.0 * PI).toFloat()

    // Warm ivory while recording, cool silver-blue while processing
    val baseR = if (isProcessing) 0.70f else 0.86f
    val baseG = if (isProcessing) 0.78f else 0.83f
    val baseB = if (isProcessing) 0.90f else 0.77f
    val coreR = if (isProcessing) 0.92f else 0.98f
    val coreG = if (isProcessing) 0.95f else 0.96f
    val coreB = if (isProcessing) 1.00f else 0.92f

    val t = phase / tau * 1.8f
    val sweepX = ((t * 1.15f) % 1.4f) - 0.2f
    val trailSteps = 4
    val trailDt = 0.055f

    for (i in 0 until cols) {
        val xn = i.toFloat() / (cols - 1).coerceAtLeast(1)
        val own = abs(xn - 0.5f) * 2f
        val edgeL = (xn / 0.14f).coerceIn(0f, 1f)
        val edgeR = ((1f - xn) / 0.14f).coerceIn(0f, 1f)
        val eRaw = edgeL * edgeR
        val ends = eRaw * eRaw * (3f - 2f * eRaw)
        val reach = 1f - 0.62f * own * own

        for (j in 0 until rows) {
            val rowNorm = abs(j - midRow) / midRow.coerceAtLeast(1f)
            var bestLight = 0f
            var instantLight = 0f

            for (step in 0 until trailSteps) {
                val dt = step * trailDt
                val ts = t - dt
                val decay = exp((-dt / 0.20f).toDouble()).toFloat()
                val delay = own * 0.22f
                val localAmp = (amp * (0.78f + 0.22f * sin((ts - delay) * 6.4f))).coerceAtLeast(0.10f)
                val carrier = ts * tau * 0.78f
                val rest = (0.52f + 0.25f * sin(ts * 1.2f)) * (if (isProcessing) 0.45f else 1f)

                for (k in 0..1) {
                    val sign = if (k == 0) 1f else -1f
                    val pOff = if (k == 0) 0.2f else 2.5f
                    val spread = localAmp * (
                        0.52f * sin(tau * 1.4f * xn - ts * 4.5f + pOff) +
                            0.36f * sin(tau * 2.5f * xn - ts * 6.8f + pOff * 1.7f) +
                            0.22f * sin(tau * 3.9f * xn - ts * 9.2f + pOff * 2.3f)
                        )
                    val helix = (rest + halfRow * 0.58f * localAmp * reach) * sin(tau * 1.65f * xn - carrier)
                    val yOff = halfRow * tanh(((helix + halfRow * 0.68f * spread * reach) / halfRow).toDouble()).toFloat() * ends
                    val yStrand = midRow - sign * yOff
                    val dy = j - yStrand
                    val onBeam = exp((-(dy * dy) / 0.34f).toDouble()).toFloat()
                    var br = (0.35f + 0.65f * (localAmp * 1.7f).coerceAtMost(1f)) * (0.45f + 0.55f * ends)
                    if (isProcessing) {
                        val sh = exp((-(xn - sweepX) * (xn - sweepX) * 20f).toDouble()).toFloat()
                        br = (br * 0.65f + sh * 0.95f).coerceAtMost(1.25f)
                    } else if (!isActive) {
                        br *= 0.45f
                    }
                    val lit = onBeam * br * decay
                    if (step == 0 && lit > instantLight) instantLight = lit
                    if (lit > bestLight) bestLight = lit
                }
            }

            val power = bestLight.coerceIn(0f, 1f)
            val fresh = (instantLight / bestLight.coerceAtLeast(0.001f)).coerceIn(0f, 1f)
            val floorAlpha = 0.08f * (1f - 0.65f * rowNorm * rowNorm)
            val alpha = (floorAlpha + (0.96f - floorAlpha) * power.pow(0.85f * (1.35f - 0.35f * fresh))).coerceIn(0f, 1f)
            val dotR = (0.24f + 0.17f * power.pow(0.6f)) * pitch
            val coreMix = (power * power * 1.1f).coerceAtMost(0.92f) * (0.3f + 0.7f * fresh)

            val dotColor = Color(
                red = baseR + (coreR - baseR) * coreMix,
                green = baseG + (coreG - baseG) * coreMix,
                blue = baseB + (coreB - baseB) * coreMix,
                alpha = 1f
            )
            val center = Offset(startX + i * pitch, startY + j * pitch)

            if (power > 0.12f) {
                drawCircle(
                    color = dotColor.copy(alpha = (0.16f * power * power).coerceIn(0f, 1f)),
                    radius = dotR * 2.0f,
                    center = center
                )
            }
            drawCircle(
                color = dotColor.copy(alpha = alpha),
                radius = dotR,
                center = center
            )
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
