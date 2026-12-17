package ru.sinitsada.govorun.data

import ru.sinitsada.govorun.asr.TimedWord
import ru.sinitsada.govorun.model.ProsodyConfig
import java.util.Locale
import kotlin.math.abs
import kotlin.math.ln
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * Adaptive per-speaker vocal loudness baseline (EMA in dBFS).
 * Thread-safe so IME, Accessibility floating button, and MainActivity can share one instance.
 */
class SpeakerBaseline {
    private var rmsDb: Float = -26.0f
    private var utterances: Int = 0

    @Synchronized
    fun isCalibrated(): Boolean = utterances >= 2

    @Synchronized
    fun baselineDb(): Float = rmsDb

    @Synchronized
    fun observe(sentenceRmsDb: Float) {
        if (!sentenceRmsDb.isFinite() || sentenceRmsDb < -52.0f) return
        if (utterances == 0) {
            rmsDb = sentenceRmsDb.coerceIn(-40.0f, -14.0f)
            utterances = 1
        } else {
            // Clamp loud shouts so they don't skew the speaker's normal baseline.
            val clamped = sentenceRmsDb.coerceIn(rmsDb - 8.0f, rmsDb + 4.0f)
            val alpha = if (utterances < 6) 0.25f else 0.12f
            rmsDb = rmsDb * (1.0f - alpha) + clamped * alpha
            utterances = (utterances + 1).coerceAtMost(1000)
        }
    }
}

/**
 * Pure local DSP prosody analyzer ("Живая интонация", 0 extra MB, ~1-2 ms).
 * Uses raw 16 kHz PCM + per-word timestamps from tinyasr to infer:
 *  1. Rising pitch contour at sentence tail -> '?'
 *  2. Emotional loudness / pitch excursion vs speaker baseline -> '!'
 *  3. Emphatic vocal stress on individual words -> UPPERCASE
 */
object ProsodyAnalyzer {
    private const val MIN_VOICE_RMS = 0.008f
    private const val MIN_F0_HZ = 60.0f
    private const val MAX_F0_HZ = 420.0f

    fun apply(
        words: List<TimedWord>,
        samples: FloatArray,
        config: ProsodyConfig,
        baseline: SpeakerBaseline,
        sampleRate: Int = 16_000
    ): String {
        if (words.isEmpty()) return ""
        if (!config.enabled || samples.size < sampleRate / 10) {
            return joinWords(words)
        }

        val sr = max(sampleRate, 8_000).toFloat()
        val out = ArrayList<TimedWord>(words.size)
        for (w in words) out.add(w)

        // Split into sentence spans ending at '.', '!', '?', or '…'.
        val spans = ArrayList<IntRange>()
        var startIdx = 0
        for (i in out.indices) {
            val t = out[i].text.trimEnd()
            val endsSentence = t.endsWith(".") || t.endsWith("!") || t.endsWith("?") || t.endsWith("…")
            if (endsSentence) {
                spans.add(startIdx..i)
                startIdx = i + 1
            }
        }
        if (startIdx < out.size) {
            spans.add(startIdx until out.size)
        }

        for (span in spans) {
            analyzeSentence(out, span, samples, sr, config, baseline)
        }

        return joinWords(out)
    }

    private fun analyzeSentence(
        words: MutableList<TimedWord>,
        span: IntRange,
        samples: FloatArray,
        sr: Float,
        config: ProsodyConfig,
        baseline: SpeakerBaseline
    ) {
        if (span.isEmpty()) return
        val firstStart = words[span.first].start.coerceAtLeast(0f)
        val lastEnd = words[span.last].end.coerceAtLeast(firstStart)
        if (lastEnd - firstStart < 0.16f) return

        val s0 = (firstStart * sr).toInt().coerceIn(0, samples.size)
        val s1 = (lastEnd * sr).toInt().coerceIn(s0, samples.size)
        if (s1 - s0 < (0.12f * sr).toInt()) return

        val sentRms = activeRms(samples, s0, s1)
        if (sentRms < MIN_VOICE_RMS) return
        val sentDb = rmsToDb(sentRms)
        val prevBaselineDb = baseline.baselineDb()
        val wasCalibrated = baseline.isCalibrated()

        // 1. Per-word RMS for emphatic stress detection
        val wordDbs = FloatArray(span.last - span.first + 1) { Float.NEGATIVE_INFINITY }
        val validDbs = ArrayList<Float>()
        for (offset in wordDbs.indices) {
            val w = words[span.first + offset]
            val ws0 = (w.start.coerceAtLeast(0f) * sr).toInt().coerceIn(0, samples.size)
            val ws1 = (w.end.coerceAtLeast(w.start) * sr).toInt().coerceIn(ws0, samples.size)
            val dur = (ws1 - ws0) / sr
            if (dur >= 0.08f && letterCount(w.text) >= 3) {
                val wRms = activeRms(samples, ws0, ws1)
                if (wRms >= MIN_VOICE_RMS) {
                    val db = rmsToDb(wRms)
                    wordDbs[offset] = db
                    validDbs.add(db)
                }
            }
        }
        val medianWordDb = medianFloat(validDbs)

        // 2. Pitch contour (semitones relative to 100 Hz)
        val pitchFrames = extractPitchTrack(samples, s0, s1, sr)
        val pitchRangeSt = if (pitchFrames.size >= 4) {
            val sorted = pitchFrames.sorted()
            val p10 = sorted[(sorted.size - 1) / 10]
            val p90 = sorted[((sorted.size - 1) * 9) / 10]
            p90 - p10
        } else {
            0f
        }

        // Question detection: rising pitch contour at sentence tail (>= +2.7 semitones)
        var isQuestion = false
        if (config.questions && pitchFrames.size >= 5) {
            val n = pitchFrames.size
            val tailLen = max(2, min(n / 3, 18))
            val bodyEnd = (n - tailLen).coerceAtLeast(1)
            val bodyMed = medianFloat(pitchFrames.subList(0, bodyEnd))
            val tailSlice = pitchFrames.subList(n - tailLen, n)
            val tailPeak = max(
                tailSlice.maxOrNull() ?: bodyMed,
                medianFloat(tailSlice)
            )
            val lastVal = tailSlice.lastOrNull() ?: bodyMed
            val rise = tailPeak - bodyMed
            val staysHigh = (lastVal - bodyMed) >= 1.8f
            val tailSlopesUp = tailSlice.size >= 2 && (tailSlice.last() - tailSlice.first()) >= 0.8f
            if (rise >= 2.7f && (staysHigh || tailSlopesUp)) {
                isQuestion = true
            }
        }

        // Exclamation detection: loud / energetic speech against speaker's baseline
        var isExclamation = false
        if (config.exclamations && !isQuestion && wasCalibrated) {
            val dbAbove = sentDb - prevBaselineDb
            if (dbAbove >= 5.8f || (dbAbove >= 4.2f && pitchRangeSt >= 5.5f)) {
                isExclamation = true
            }
        }

        // Apply terminal punctuation on last word of sentence
        val lastWord = words[span.last]
        if (isQuestion) {
            words[span.last] = lastWord.copy(text = setTerminalPunctuation(lastWord.text, '?'))
        } else if (isExclamation) {
            words[span.last] = lastWord.copy(text = setTerminalPunctuation(lastWord.text, '!'))
        }

        // 3. Emphatic word stress -> UPPERCASE
        if (config.emphasisCaps) {
            val entireShouted = wasCalibrated && (sentDb - prevBaselineDb) >= 8.5f
            if (entireShouted) {
                for (i in span) {
                    if (letterCount(words[i].text) >= 2) {
                        words[i] = words[i].copy(text = uppercaseWordPreservingPunct(words[i].text))
                    }
                }
            } else if (validDbs.size >= 3 && medianWordDb.isFinite()) {
                val stressed = ArrayList<Pair<Int, Float>>()
                for (offset in wordDbs.indices) {
                    val db = wordDbs[offset]
                    if (db.isFinite()) {
                        val delta = db - medianWordDb
                        if (delta >= 7.2f) {
                            stressed.add((span.first + offset) to delta)
                        }
                    }
                }
                stressed.sortByDescending { it.second }
                for ((idx, _) in stressed.take(2)) {
                    words[idx] = words[idx].copy(text = uppercaseWordPreservingPunct(words[idx].text))
                }
            }
        }

        // Update speaker baseline after analyzing this sentence
        baseline.observe(sentDb)
    }

    private fun extractPitchTrack(
        samples: FloatArray,
        start: Int,
        end: Int,
        sr: Float
    ): List<Float> {
        val win = (sr * 0.030f).toInt().coerceAtLeast(256)
        val hop = (sr * 0.010f).toInt().coerceAtLeast(80)
        val minLag = (sr / MAX_F0_HZ).toInt().coerceAtLeast(20)
        val maxLag = min((sr / MIN_F0_HZ).toInt(), win / 2)
        val len = end - start
        if (len < win || maxLag <= minLag + 2) return emptyList()

        val rawSt = ArrayList<Float>()
        var pos = start
        while (pos + win <= end) {
            val f0 = estimateFrameF0(samples, pos, win, minLag, maxLag, sr)
            if (f0 != null) {
                val st = (12.0 * ln((f0 / 100.0).toDouble()) / ln(2.0)).toFloat()
                rawSt.add(st)
            }
            pos += hop
        }

        if (rawSt.size < 3) return rawSt

        // 3-point median filter to kill single-frame octave jumps
        val smoothed = ArrayList<Float>(rawSt.size)
        for (i in rawSt.indices) {
            val a = rawSt[max(0, i - 1)]
            val b = rawSt[i]
            val c = rawSt[min(rawSt.size - 1, i + 1)]
            val trio = floatArrayOf(a, b, c)
            trio.sort()
            smoothed.add(trio[1])
        }
        return smoothed
    }

    private fun estimateFrameF0(
        samples: FloatArray,
        offset: Int,
        win: Int,
        minLag: Int,
        maxLag: Int,
        sr: Float
    ): Float? {
        var mean = 0.0
        for (i in 0 until win) {
            mean += samples[offset + i].toDouble()
        }
        mean /= win.toDouble()

        var energy = 0.0
        for (i in 0 until win) {
            val x = samples[offset + i].toDouble() - mean
            energy += x * x
        }
        val rms = sqrt(energy / win.toDouble()).toFloat()
        if (rms < MIN_VOICE_RMS) return null

        val count = maxLag - minLag + 1
        val corr = FloatArray(count)
        var bestLag = 0
        var bestVal = 0.0f

        for (lag in minLag..maxLag) {
            val n = win - lag
            var num = 0.0
            var e1 = 0.0
            var e2 = 0.0
            for (i in 0 until n) {
                val a = samples[offset + i].toDouble() - mean
                val b = samples[offset + i + lag].toDouble() - mean
                num += a * b
                e1 += a * a
                e2 += b * b
            }
            val denom = sqrt(e1 * e2)
            val norm = if (denom > 1e-12) (num / denom).toFloat() else 0.0f
            corr[lag - minLag] = norm
            if (norm > bestVal) {
                bestVal = norm
                bestLag = lag
            }
        }

        if (bestVal < 0.52f || bestLag <= minLag || bestLag >= maxLag) return null

        // First-peak selection to avoid octave-halving (picking 2*T instead of T)
        val threshold = bestVal * 0.90f
        var chosenLag = bestLag
        if (bestLag > minLag + 1) {
            for (lag in (minLag + 1) until bestLag) {
                val c = corr[lag - minLag]
                if (c >= threshold && c >= corr[lag - 1 - minLag] && c >= corr[lag + 1 - minLag]) {
                    chosenLag = lag
                    break
                }
            }
        }

        // Parabolic interpolation around peak lag
        var refinedLag = chosenLag.toFloat()
        val idx = chosenLag - minLag
        if (idx > 0 && idx + 1 < count) {
            val y0 = corr[idx - 1]
            val y1 = corr[idx]
            val y2 = corr[idx + 1]
            val denom = y0 - 2.0f * y1 + y2
            if (abs(denom) > 1e-6f) {
                val shift = (0.5f * (y0 - y2) / denom).coerceIn(-0.5f, 0.5f)
                refinedLag += shift
            }
        }

        val f0 = sr / refinedLag
        return if (f0 in MIN_F0_HZ..MAX_F0_HZ) f0 else null
    }

    private fun activeRms(samples: FloatArray, start: Int, end: Int): Float {
        val len = end - start
        if (len <= 0) return 0f
        val frame = 160 // 10 ms at 16 kHz
        if (len < frame * 2) {
            var sumSq = 0.0
            for (i in start until end) {
                val v = samples[i].toDouble()
                sumSq += v * v
            }
            return sqrt(sumSq / len.toDouble()).toFloat()
        }

        val energies = ArrayList<Float>(len / frame)
        var pos = start
        while (pos + frame <= end) {
            var sumSq = 0.0
            for (i in pos until pos + frame) {
                val v = samples[i].toDouble()
                sumSq += v * v
            }
            energies.add(sqrt(sumSq / frame.toDouble()).toFloat())
            pos += frame
        }
        if (energies.isEmpty()) return 0f
        energies.sort()
        val takeFrom = (energies.size * 4) / 10
        var sumSq = 0.0
        var count = 0
        for (i in takeFrom until energies.size) {
            val r = energies[i].toDouble()
            sumSq += r * r
            count++
        }
        return if (count > 0) sqrt(sumSq / count.toDouble()).toFloat() else 0f
    }

    private fun rmsToDb(rms: Float): Float =
        (20.0 * log10(max(rms.toDouble(), 1e-6))).toFloat()

    private fun medianFloat(values: List<Float>): Float {
        if (values.isEmpty()) return 0f
        val sorted = values.sorted()
        val mid = sorted.size / 2
        return if (sorted.size % 2 == 1) sorted[mid] else 0.5f * (sorted[mid - 1] + sorted[mid])
    }

    private fun letterCount(text: String): Int = text.count { it.isLetter() }

    private fun uppercaseWordPreservingPunct(word: String): String {
        val sb = StringBuilder(word.length)
        for (ch in word) {
            if (ch.isLetter()) {
                sb.append(ch.toString().uppercase(Locale.ROOT))
            } else {
                sb.append(ch)
            }
        }
        return sb.toString()
    }

    private fun setTerminalPunctuation(word: String, punct: Char): String {
        val trimmed = word.trimEnd()
        if (trimmed.isEmpty()) return word
        if (trimmed.endsWith("?") || trimmed.endsWith("!") || trimmed.endsWith("…")) {
            return trimmed
        }
        if (trimmed.endsWith(".")) {
            return trimmed.dropLast(1) + punct
        }
        return trimmed + punct
    }

    private fun joinWords(words: List<TimedWord>): String {
        val sb = StringBuilder()
        for (w in words) {
            if (sb.isNotEmpty() && !w.join) {
                sb.append(' ')
            }
            sb.append(w.text)
        }
        return sb.toString().trim()
    }
}
