package ru.sinitsada.govorun.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import ru.sinitsada.govorun.asr.TimedWord
import ru.sinitsada.govorun.model.ProsodyConfig
import kotlin.math.PI
import kotlin.math.sin

class ProsodyAnalyzerTest {
    private val sampleRate = 16_000

    private fun synthChirp(
        durationSec: Float,
        f0Start: Float,
        f0End: Float,
        amp: Float
    ): FloatArray {
        val n = (durationSec * sampleRate).toInt()
        val out = FloatArray(n)
        var phase = 0.0
        for (i in 0 until n) {
            val t = i.toFloat() / maxOf(n - 1, 1).toFloat()
            val f = f0Start + (f0End - f0Start) * t
            phase += 2.0 * PI * f / sampleRate.toDouble()
            out[i] = (amp * sin(phase)).toFloat()
        }
        return out
    }

    @Test
    fun detectsRisingPitchQuestion() {
        val pcm = FloatArray(sampleRate)
        val body = synthChirp(0.65f, 150f, 150f, 0.12f)
        val tail = synthChirp(0.35f, 160f, 240f, 0.12f)
        body.copyInto(pcm, 0)
        tail.copyInto(pcm, body.size)

        val words = listOf(
            TimedWord("Ты", 0.0f, 0.3f, false),
            TimedWord("придёшь", 0.3f, 0.65f, false),
            TimedWord("завтра.", 0.65f, 1.0f, false)
        )
        val out = ProsodyAnalyzer.apply(words, pcm, ProsodyConfig(), SpeakerBaseline())
        assertEquals("Ты придёшь завтра?", out)
    }

    @Test
    fun keepsFlatStatementAsPeriod() {
        val pcm = synthChirp(1.0f, 150f, 145f, 0.10f)
        val words = listOf(
            TimedWord("Я", 0.0f, 0.2f, false),
            TimedWord("приду", 0.2f, 0.6f, false),
            TimedWord("завтра.", 0.6f, 1.0f, false)
        )
        val out = ProsodyAnalyzer.apply(words, pcm, ProsodyConfig(), SpeakerBaseline())
        assertEquals("Я приду завтра.", out)
    }

    @Test
    fun detectsLoudExclamationAgainstBaseline() {
        val baseline = SpeakerBaseline()
        val normalPcm = synthChirp(0.9f, 150f, 148f, 0.06f)
        val normalWords = listOf(
            TimedWord("Обычная", 0.0f, 0.45f, false),
            TimedWord("фраза.", 0.45f, 0.9f, false)
        )
        ProsodyAnalyzer.apply(normalWords, normalPcm, ProsodyConfig(), baseline)
        ProsodyAnalyzer.apply(normalWords, normalPcm, ProsodyConfig(), baseline)
        assertTrue(baseline.isCalibrated())

        val loudPcm = synthChirp(0.9f, 160f, 158f, 0.16f) // ~+8.5 dB louder
        val loudWords = listOf(
            TimedWord("Отличная", 0.0f, 0.45f, false),
            TimedWord("работа.", 0.45f, 0.9f, false)
        )
        val cfg = ProsodyConfig(enabled = true, questions = true, exclamations = true, emphasisCaps = false)
        val out = ProsodyAnalyzer.apply(loudWords, loudPcm, cfg, baseline)
        assertEquals("Отличная работа!", out)
    }

    @Test
    fun uppercasesOnlyEmphaticallyLouderWord() {
        val w1 = synthChirp(0.30f, 150f, 150f, 0.05f)
        val w2 = synthChirp(0.30f, 150f, 150f, 0.05f)
        val w3 = synthChirp(0.35f, 170f, 170f, 0.20f) // +12 dB emphasis
        val w4 = synthChirp(0.30f, 150f, 150f, 0.05f)
        val pcm = FloatArray(w1.size + w2.size + w3.size + w4.size)
        var off = 0
        w1.copyInto(pcm, off); off += w1.size
        w2.copyInto(pcm, off); off += w2.size
        w3.copyInto(pcm, off); off += w3.size
        w4.copyInto(pcm, off)

        val words = listOf(
            TimedWord("Это", 0.0f, 0.30f, false),
            TimedWord("было", 0.30f, 0.60f, false),
            TimedWord("важно,", 0.60f, 0.95f, false),
            TimedWord("понятно.", 0.95f, 1.25f, false)
        )
        val out = ProsodyAnalyzer.apply(words, pcm, ProsodyConfig(), SpeakerBaseline())
        assertTrue("Expected emphasized word to be uppercase, got: $out", out.contains("ВАЖНО,"))
        assertFalse("Unemphasized word should stay lowercase, got: $out", out.contains("БЫЛО"))
    }
}
