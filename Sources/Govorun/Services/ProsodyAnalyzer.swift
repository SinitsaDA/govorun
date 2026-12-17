import Foundation

struct TimedWord: Sendable {
    var text: String
    let start: Double
    let end: Double
    let join: Bool
}

struct SpeakerBaseline: Sendable {
    var avgRms: Float = 0
    var avgPitchHz: Float = 0
    var utterances: Int = 0

    var isCalibrated: Bool {
        utterances >= 2 && avgRms > 0.005
    }

    mutating func update(utteranceRms: Float, medianPitch: Float?) {
        guard utteranceRms >= 0.006 && utteranceRms <= 0.65 else { return }
        if utterances == 0 {
            avgRms = utteranceRms
        } else {
            let clamped = min(avgRms * 1.65, max(avgRms * 0.45, utteranceRms))
            let alpha: Float = utterances < 4 ? 0.35 : 0.18
            avgRms = avgRms * (1.0 - alpha) + clamped * alpha
        }
        if let p = medianPitch, p >= 65.0 && p <= 380.0 {
            if avgPitchHz <= 0 {
                avgPitchHz = p
            } else {
                avgPitchHz = avgPitchHz * 0.8 + p * 0.2
            }
        }
        utterances += 1
    }
}

/// Lightweight on-device acoustic prosody analyzer (0 extra MB, < 2 ms).
/// Measures vocal pitch contours and loudness relative to an adaptive speaker baseline
/// using raw 16 kHz mono PCM + per-word timestamps from `tinyasr`.
enum ProsodyAnalyzer {
    static let sampleRate: Float = 16_000.0

    static func apply(
        words: [TimedWord],
        samples: [Float],
        config: ProsodyConfig,
        baseline: inout SpeakerBaseline
    ) -> (text: String, hint: String?) {
        guard !words.isEmpty else { return ("", nil) }
        guard config.enabled, samples.count >= 1600 else {
            return (joinTimedWords(words), nil)
        }

        var outWords = words
        let sentences = splitIntoSentences(outWords)
        var hints: [String] = []
        var overallRms: [Float] = []
        var overallPitches: [Float] = []

        for (sStart, sEnd) in sentences {
            guard sStart <= sEnd && sEnd < outWords.count else { continue }
            var segStart = Double.greatestFiniteMagnitude
            var segEnd = 0.0
            for idx in sStart...sEnd {
                segStart = min(segStart, max(0.0, outWords[idx].start))
                segEnd = max(segEnd, outWords[idx].end)
            }
            guard segEnd > segStart + 0.08 else { continue }

            let i0 = min(samples.count, max(0, Int(segStart * Double(sampleRate))))
            let i1 = min(samples.count, max(i0, Int(segEnd * Double(sampleRate))))
            guard i1 > i0 + 480 else { continue }
            let segSlice = Array(samples[i0..<i1])

            let (frameRms, rawPitches) = analyzeFrames(segSlice)
            let activeRms = frameRms.filter { $0 >= 0.008 }
            guard !activeRms.isEmpty else { continue }
            let sentActiveRms = percentile(activeRms, q: 0.75)
            overallRms.append(sentActiveRms)

            let smoothPitches = medianFilter3(rawPitches)
            var voiced: [(Int, Float)] = []
            for (idx, p) in smoothPitches.enumerated() {
                if let hz = p {
                    voiced.append((idx, hz))
                    overallPitches.append(hz)
                }
            }

            // Per-word RMS for emphasis detection
            var wordStats: [(idx: Int, rms: Float, letters: Int)] = []
            for idx in sStart...sEnd {
                let w = outWords[idx]
                let letters = w.text.filter { $0.isLetter }.count
                let wi0 = min(samples.count, max(0, Int(max(0.0, w.start) * Double(sampleRate))))
                let wi1 = min(samples.count, max(wi0, Int(max(w.start, w.end) * Double(sampleRate))))
                let wRms: Float = (wi1 > wi0 + 80) ? computeActiveWordRms(samples, from: wi0, to: wi1) : 0
                wordStats.append((idx, wRms, letters))
            }

            let refWordRms = wordStats.filter { $0.letters >= 2 && $0.rms >= 0.006 }.map { $0.rms }
            let medianWordRms = refWordRms.isEmpty ? sentActiveRms : percentile(refWordRms, q: 0.50)

            let dbAboveBaseline: Float = baseline.isCalibrated
                ? toDb(sentActiveRms / max(baseline.avgRms, 1e-5))
                : 0.0
            let wholeSentenceShouted = baseline.isCalibrated && dbAboveBaseline >= 8.5

            // 1. Per-word vocal emphasis -> CAPS
            var maxWordSpikeDb: Float = 0.0
            if config.emphasisCaps {
                var candidates: [(idx: Int, spike: Float)] = []
                let multiWord = refWordRms.count >= 3
                for st in wordStats {
                    guard st.letters >= 3, st.rms >= 0.015 else { continue }
                    let spikeDb: Float
                    if multiWord && medianWordRms > 0.005 {
                        spikeDb = toDb(st.rms / medianWordRms)
                    } else if baseline.isCalibrated {
                        spikeDb = toDb(st.rms / max(baseline.avgRms, 1e-5)) - 1.5
                    } else {
                        spikeDb = 0.0
                    }
                    if spikeDb > maxWordSpikeDb { maxWordSpikeDb = spikeDb }
                    if spikeDb >= 7.2 || wholeSentenceShouted {
                        candidates.append((st.idx, spikeDb))
                    }
                }
                if !wholeSentenceShouted && candidates.count > 2 {
                    candidates.sort { $0.spike > $1.spike }
                    candidates = Array(candidates.prefix(2))
                }
                for cand in candidates {
                    let orig = outWords[cand.idx].text
                    let upper = uppercaseWordPreservingPunct(orig)
                    if upper != orig {
                        outWords[cand.idx].text = upper
                        let clean = upper.trimmingCharacters(in: CharacterSet.letters.inverted)
                        hints.append("акцент «\(clean)»")
                    }
                }
            }

            // 2. Rising pitch contour -> `?`
            let lastTrimmed = outWords[sEnd].text.trimmingCharacters(in: .whitespacesAndNewlines)
            let alreadyQorE = lastTrimmed.hasSuffix("?") || lastTrimmed.hasSuffix("!")
            var turnedQuestion = false

            if config.questions && !alreadyQorE && (sEnd - sStart + 1) >= 2 && voiced.count >= 6 {
                let splitAt = min(voiced.count - 2, max(2, voiced.count * 65 / 100))
                let bodyHz = voiced[0..<splitAt].map { $0.1 }
                let tailHz = voiced[splitAt..<voiced.count].map { $0.1 }

                let bodyMed = percentile(bodyHz, q: 0.50)
                let tailHigh = percentile(tailHz, q: 0.80)
                let tailFirst = tailHz.first ?? bodyMed
                let nLast = min(3, tailHz.count)
                let tailLastAvg = tailHz.suffix(nLast).reduce(0, +) / Float(max(1, nLast))

                let riseSt = semitones(tailHigh, base: bodyMed)
                let endRiseSt = semitones(tailLastAvg, base: bodyMed)
                let positiveTail = tailLastAvg > tailFirst * 1.05 || endRiseSt >= 2.5

                if riseSt >= 2.7 && endRiseSt >= 2.0 && positiveTail {
                    outWords[sEnd].text = replaceOrAppendTerminalPunct(outWords[sEnd].text, with: "?")
                    turnedQuestion = true
                    hints.append("вопросительная интонация")
                }
            }

            // 3. Elevated loudness / dynamic energy -> `!`
            if config.exclamations && !alreadyQorE && !turnedQuestion {
                let pitchSpanSt: Float
                if voiced.count >= 5 {
                    let allHz = voiced.map { $0.1 }
                    pitchSpanSt = semitones(percentile(allHz, q: 0.90), base: percentile(allHz, q: 0.20))
                } else {
                    pitchSpanSt = 0.0
                }

                let loudVsBase = baseline.isCalibrated && dbAboveBaseline >= 5.2
                let emphaticUncal = !baseline.isCalibrated && sentActiveRms >= 0.16 && pitchSpanSt >= 4.5
                let sharpEmphasis = maxWordSpikeDb >= 7.5 && sentActiveRms >= 0.04

                if loudVsBase || emphaticUncal || sharpEmphasis {
                    outWords[sEnd].text = replaceOrAppendTerminalPunct(outWords[sEnd].text, with: "!")
                    hints.append("эмоциональный тон")
                }
            }
        }

        let totalDur = Float(samples.count) / sampleRate
        if totalDur >= 0.35 && !overallRms.isEmpty {
            let uttRms = percentile(overallRms, q: 0.50)
            let uttPitch: Float? = overallPitches.count >= 4 ? percentile(overallPitches, q: 0.50) : nil
            baseline.update(utteranceRms: uttRms, medianPitch: uttPitch)
        }

        let uniqueHints = Array(NSOrderedSet(array: hints)) as? [String] ?? hints
        let hintText = uniqueHints.isEmpty ? nil : uniqueHints.joined(separator: ", ")
        return (joinTimedWords(outWords), hintText)
    }

    static func joinTimedWords(_ words: [TimedWord]) -> String {
        var out = ""
        for w in words {
            if !out.isEmpty && !w.join {
                out.append(" ")
            }
            out.append(w.text)
        }
        return out.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private static func splitIntoSentences(_ words: [TimedWord]) -> [(Int, Int)] {
        var result: [(Int, Int)] = []
        var start = 0
        for (idx, w) in words.enumerated() {
            let t = w.text.trimmingCharacters(in: .whitespaces)
            if t.hasSuffix(".") || t.hasSuffix("!") || t.hasSuffix("?") || t.contains("\n") {
                result.append((start, idx))
                start = idx + 1
            }
        }
        if start < words.count {
            result.append((start, words.count - 1))
        }
        return result
    }

    private static func replaceOrAppendTerminalPunct(_ word: String, with punct: Character) -> String {
        var core = word.trimmingCharacters(in: .whitespaces)
        if core.hasSuffix(".") && !core.hasSuffix("..") {
            core.removeLast()
        } else if let last = core.last, last == "," || last == ";" || last == ":" {
            core.removeLast()
        }
        if core.last != punct {
            core.append(punct)
        }
        return core
    }

    private static func uppercaseWordPreservingPunct(_ word: String) -> String {
        var out = ""
        out.reserveCapacity(word.count)
        for ch in word {
            if ch.isLetter {
                out.append(String(ch).uppercased())
            } else {
                out.append(ch)
            }
        }
        return out
    }

    private static func analyzeFrames(_ pcm: [Float]) -> ([Float], [Float?]) {
        let win = 480 // 30 ms @ 16 kHz
        let hop = 160 // 10 ms @ 16 kHz
        if pcm.count < win {
            return ([rmsSlice(pcm, from: 0, to: pcm.count)], [nil])
        }
        let count = (pcm.count - win) / hop + 1
        var rmsList: [Float] = []
        var pitchList: [Float?] = []
        rmsList.reserveCapacity(count)
        pitchList.reserveCapacity(count)

        for f in 0..<count {
            let s = f * hop
            let r = rmsSlice(pcm, from: s, to: s + win)
            rmsList.append(r)
            if r >= 0.008 {
                pitchList.append(estimatePitchHz(pcm, offset: s, length: win))
            } else {
                pitchList.append(nil)
            }
        }
        return (rmsList, pitchList)
    }

    private static func computeActiveWordRms(_ pcm: [Float], from start: Int, to end: Int) -> Float {
        let win = 320
        let hop = 160
        if end - start <= win {
            return rmsSlice(pcm, from: start, to: end)
        }
        var vals: [Float] = []
        var pos = start
        while pos + win <= end {
            vals.append(rmsSlice(pcm, from: pos, to: pos + win))
            pos += hop
        }
        return vals.isEmpty ? rmsSlice(pcm, from: start, to: end) : percentile(vals, q: 0.75)
    }

    private static func rmsSlice(_ pcm: [Float], from start: Int, to end: Int) -> Float {
        let len = end - start
        guard len > 0 else { return 0 }
        var sumSq: Float = 0
        for i in start..<end {
            let x = pcm[i]
            sumSq += x * x
        }
        return sqrt(sumSq / Float(len))
    }

    private static func estimatePitchHz(_ pcm: [Float], offset: Int, length: Int) -> Float? {
        let minLag = Int(sampleRate / 420.0) // ~38
        let maxLag = min(Int(sampleRate / 60.0), length / 2) // ~240
        guard maxLag > minLag + 2 else { return nil }

        var sum: Float = 0
        for i in 0..<length { sum += pcm[offset + i] }
        let mean = sum / Float(length)

        var centered = [Float](repeating: 0, count: length)
        for i in 0..<length { centered[i] = pcm[offset + i] - mean }

        var corrs = [Float](repeating: 0, count: maxLag + 1)
        var bestLag = 0
        var bestCorr: Float = 0

        for lag in minLag..<maxLag {
            var num: Float = 0
            var e1: Float = 0
            var e2: Float = 0
            let span = length - lag
            for i in 0..<span {
                let a = centered[i]
                let b = centered[i + lag]
                num += a * b
                e1 += a * a
                e2 += b * b
            }
            let denom = sqrt(e1 * e2)
            let c: Float = denom > 1e-8 ? (num / denom) : 0
            corrs[lag] = c
            if c > bestCorr {
                bestCorr = c
                bestLag = lag
            }
        }

        guard bestCorr >= 0.52, bestLag > minLag, bestLag + 1 < maxLag else { return nil }

        let threshold = bestCorr * 0.90
        var chosenLag = bestLag
        if bestLag > minLag + 1 {
            for lag in (minLag + 1)..<bestLag {
                let c = corrs[lag]
                if c >= threshold && c >= corrs[lag - 1] && c >= corrs[lag + 1] {
                    chosenLag = lag
                    break
                }
            }
        }

        let y0 = corrs[chosenLag - 1]
        let y1 = corrs[chosenLag]
        let y2 = corrs[chosenLag + 1]
        let denom = y0 - 2.0 * y1 + y2
        let delta: Float = abs(denom) > 1e-6 ? min(0.5, max(-0.5, 0.5 * (y0 - y2) / denom)) : 0
        let refined = Float(chosenLag) + delta
        return refined > 0 ? (sampleRate / refined) : nil
    }

    private static func medianFilter3(_ values: [Float?]) -> [Float?] {
        var out: [Float?] = []
        out.reserveCapacity(values.count)
        for i in 0..<values.count {
            guard values[i] != nil else {
                out.append(nil)
                continue
            }
            var buf: [Float] = []
            let lo = max(0, i - 1)
            let hi = min(values.count - 1, i + 1)
            for k in lo...hi {
                if let hz = values[k] { buf.append(hz) }
            }
            buf.sort()
            out.append(buf[buf.count / 2])
        }
        return out
    }

    private static func percentile(_ vals: [Float], q: Float) -> Float {
        guard !vals.isEmpty else { return 0 }
        let sorted = vals.sorted()
        let idx = Int(round(Float(sorted.count - 1) * min(1.0, max(0.0, q))))
        return sorted[min(sorted.count - 1, max(0, idx))]
    }

    private static func toDb(_ ratio: Float) -> Float {
        20.0 * log10(max(ratio, 1e-5))
    }

    private static func semitones(_ freq: Float, base: Float) -> Float {
        guard freq > 0, base > 0 else { return 0 }
        return 12.0 * log2(freq / base)
    }
}
