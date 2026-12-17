import AppKit
import Carbon.HIToolbox
import Foundation

struct TextInserter {
    private static func replaceWholeWord(in text: String, pattern: String, with replacement: String, caseInsensitive: Bool) -> String {
        let trimmed = pattern.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return text }
        let escaped = NSRegularExpression.escapedPattern(for: trimmed)
        let regexPattern = "(?<![\\p{L}\\p{N}])\(escaped)(?![\\p{L}\\p{N}])"
        let options: NSRegularExpression.Options = caseInsensitive ? [.caseInsensitive] : []
        guard let regex = try? NSRegularExpression(pattern: regexPattern, options: options) else {
            return text
        }
        let range = NSRange(text.startIndex..<text.endIndex, in: text)
        let template = NSRegularExpression.escapedTemplate(for: replacement)
        return regex.stringByReplacingMatches(in: text, options: [], range: range, withTemplate: template)
    }

    static func applyReplacements(to text: String, rules: [ReplacementRule]) -> String {
        var result = text
        for rule in rules where rule.enabled {
            result = replaceWholeWord(in: result, pattern: rule.from, with: rule.to, caseInsensitive: rule.caseInsensitive)
        }
        return result
    }

    static func applySnippets(to text: String, snippets: [VoiceSnippet]) -> String {
        var result = text
        for sn in snippets where sn.enabled {
            result = replaceWholeWord(in: result, pattern: sn.trigger, with: sn.expansion, caseInsensitive: sn.caseInsensitive)
        }
        return result
    }

    static func removeFillers(from text: String) -> String {
        let safeFillers = ["эээ", "ээ", "ммм", "мм", "ааа", "эм", "эмм", "хм", "хмм", "uh", "um", "umm", "erm"]
        var out = text
        for filler in safeFillers {
            let escaped = NSRegularExpression.escapedPattern(for: filler)
            let pat = "(^|[^\\p{L}\\p{N}])\(escaped)(?:[,\\s]+|$)"
            if let re = try? NSRegularExpression(pattern: pat, options: [.caseInsensitive]) {
                let range = NSRange(out.startIndex..<out.endIndex, in: out)
                out = re.stringByReplacingMatches(in: out, options: [], range: range, withTemplate: "$1")
            }
        }
        for phrase in ["ну", "типа", "короче", "как бы"] {
            let escaped = NSRegularExpression.escapedPattern(for: phrase)
            let pat = "(^|[.!?]\\s+|,\\s*)\(escaped),\\s*"
            if let re = try? NSRegularExpression(pattern: pat, options: [.caseInsensitive]) {
                let range = NSRange(out.startIndex..<out.endIndex, in: out)
                out = re.stringByReplacingMatches(in: out, options: [], range: range, withTemplate: "$1")
            }
        }
        return normalizeSpacing(out)
    }

    static func applyVoiceCommands(to text: String) -> String {
        var out = text
        let commands: [(String, String)] = [
            ("новый абзац", "\n\n"),
            ("новая строка", "\n"),
            ("следующий пункт", "\n• "),
            ("новый пункт", "\n• ")
        ]
        for (cmd, repl) in commands {
            let escaped = NSRegularExpression.escapedPattern(for: cmd)
            let pat = "[ \\t,]*(?<![\\p{L}\\p{N}])\(escaped)(?![\\p{L}\\p{N}])[.,!? \\t]*"
            if let re = try? NSRegularExpression(pattern: pat, options: [.caseInsensitive]) {
                let range = NSRange(out.startIndex..<out.endIndex, in: out)
                out = re.stringByReplacingMatches(in: out, options: [], range: range, withTemplate: NSRegularExpression.escapedTemplate(for: repl))
            }
        }
        while out.contains("\n\n\n") {
            out = out.replacingOccurrences(of: "\n\n\n", with: "\n\n")
        }
        return capitalizeAfterBreaks(out)
    }

    private static func capitalizeAfterBreaks(_ text: String) -> String {
        var out = ""
        out.reserveCapacity(text.count)
        var capNext = true
        for ch in text {
            if ch == "\n" {
                out.append(ch)
                capNext = true
            } else if capNext && (ch == " " || ch == "•") {
                out.append(ch)
            } else if capNext && ch.isLetter {
                out.append(String(ch).uppercased())
                capNext = false
            } else {
                out.append(ch)
                if !ch.isWhitespace {
                    capNext = false
                }
            }
        }
        return out
    }

    private static func normalizeSpacing(_ text: String) -> String {
        var out = ""
        out.reserveCapacity(text.count)
        var prevSpace = false
        for ch in text {
            if ch == " " || ch == "\t" {
                if !prevSpace {
                    out.append(" ")
                    prevSpace = true
                }
            } else {
                if [",", ".", "!", "?", ":", ";"].contains(ch) && out.last == " " {
                    out.removeLast()
                }
                out.append(ch)
                prevSpace = (ch == "\n")
            }
        }
        let trimmed = out.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let first = trimmed.first else { return "" }
        if first.isLowercase {
            return String(first).uppercased() + trimmed.dropFirst()
        }
        return trimmed
    }

    static func stripSingleTrailingPeriod(_ text: String) -> String {
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.hasSuffix(".") && !trimmed.hasSuffix("..") {
            return String(trimmed.dropLast())
        }
        return trimmed
    }

    private static let ruOnes: [String: Int] = [
        "ноль": 0, "нуль": 0,
        "один": 1, "одна": 1, "одно": 1, "одного": 1, "одну": 1,
        "два": 2, "две": 2, "двух": 2,
        "три": 3, "трёх": 3, "трех": 3,
        "четыре": 4, "четырёх": 4, "четырех": 4,
        "пять": 5, "пяти": 5,
        "шесть": 6, "шести": 6,
        "семь": 7, "семи": 7,
        "восемь": 8, "восьми": 8,
        "девять": 9, "девяти": 9,
        "десять": 10, "десяти": 10,
        "одиннадцать": 11, "двенадцать": 12, "тринадцать": 13,
        "четырнадцать": 14, "пятнадцать": 15, "шестнадцать": 16,
        "семнадцать": 17, "восемнадцать": 18, "девятнадцать": 19
    ]

    private static let ruTens: [String: Int] = [
        "двадцать": 20, "двадцати": 20,
        "тридцать": 30, "тридцати": 30,
        "сорок": 40, "сорока": 40,
        "пятьдесят": 50, "пятидесяти": 50,
        "шестьдесят": 60, "шестидесяти": 60,
        "семьдесят": 70, "семидесяти": 70,
        "восемьдесят": 80, "восьмидесяти": 80,
        "девяносто": 90, "девяноста": 90
    ]

    private static let ruHundreds: [String: Int] = [
        "сто": 100, "ста": 100,
        "двести": 200, "двухсот": 200,
        "триста": 300, "трёхсот": 300, "трехсот": 300,
        "четыреста": 400, "четырёхсот": 400, "четырехсот": 400,
        "пятьсот": 500, "пятисот": 500,
        "шестьсот": 600, "шестисот": 600,
        "семьсот": 700, "семисот": 700,
        "восемьсот": 800, "восьмисот": 800,
        "девятьсот": 900, "девятисот": 900
    ]

    private static let ruMultipliers: [String: Int] = [
        "тысяча": 1_000, "тысячи": 1_000, "тысяч": 1_000, "тысячу": 1_000,
        "миллион": 1_000_000, "миллиона": 1_000_000, "миллионов": 1_000_000,
        "миллиард": 1_000_000_000, "миллиарда": 1_000_000_000, "миллиардов": 1_000_000_000
    ]

    private static let ruOrdinalDays: [String: Int] = [
        "первое": 1, "первого": 1, "второе": 2, "второго": 2,
        "третье": 3, "третьего": 3, "четвёртое": 4, "четвертое": 4, "четвёртого": 4, "четвертого": 4,
        "пятое": 5, "пятого": 5, "шестое": 6, "шестого": 6,
        "седьмое": 7, "седьмого": 7, "восьмое": 8, "восьмого": 8,
        "девятое": 9, "девятого": 9, "десятое": 10, "десятого": 10,
        "одиннадцатое": 11, "одиннадцатого": 11, "двенадцатое": 12, "двенадцатого": 12,
        "тринадцатое": 13, "тринадцатого": 13, "четырнадцатое": 14, "четырнадцатого": 14,
        "пятнадцатое": 15, "пятнадцатого": 15, "шестнадцатое": 16, "шестнадцатого": 16,
        "семнадцатое": 17, "семнадцатого": 17, "восемнадцатое": 18, "восемнадцатого": 18,
        "девятнадцатое": 19, "девятнадцатого": 19, "двадцатое": 20, "двадцатого": 20,
        "тридцатое": 30, "тридцатого": 30
    ]

    private static let ruMonths: [String: (num: Int, genitive: String)] = [
        "январь": (1, "января"), "января": (1, "января"), "январе": (1, "января"),
        "февраль": (2, "февраля"), "февраля": (2, "февраля"), "феврале": (2, "февраля"),
        "март": (3, "марта"), "марта": (3, "марта"), "марте": (3, "марта"),
        "апрель": (4, "апреля"), "апреля": (4, "апреля"), "апреле": (4, "апреля"),
        "май": (5, "мая"), "мая": (5, "мая"), "мае": (5, "мая"),
        "июнь": (6, "июня"), "июня": (6, "июня"), "июне": (6, "июня"),
        "июль": (7, "июля"), "июля": (7, "июля"), "июле": (7, "июля"),
        "август": (8, "августа"), "августа": (8, "августа"), "августе": (8, "августа"),
        "сентябрь": (9, "сентября"), "сентября": (9, "сентября"), "сентябре": (9, "сентября"),
        "октябрь": (10, "октября"), "октября": (10, "октября"), "октябре": (10, "октября"),
        "ноябрь": (11, "ноября"), "ноября": (11, "ноября"), "ноябре": (11, "ноября"),
        "декабрь": (12, "декабря"), "декабря": (12, "декабря"), "декабре": (12, "декабря")
    ]

    private static let ruCurrencies: [String: String] = [
        "рубль": "₽", "рубля": "₽", "рублей": "₽", "руб": "₽",
        "доллар": "$", "доллара": "$", "долларов": "$",
        "евро": "€",
        "процент": "%", "процента": "%", "процентов": "%"
    ]

    private static let ruOrdinalYearOnes: [String: Int] = [
        "первого": 1, "первый": 1, "второго": 2, "второй": 2,
        "третьего": 3, "третий": 3, "четвёртого": 4, "четвертого": 4, "четвёртый": 4, "четвертый": 4,
        "пятого": 5, "пятый": 5, "шестого": 6, "шестой": 6,
        "седьмого": 7, "седьмой": 7, "восьмого": 8, "восьмой": 8,
        "девятого": 9, "девятый": 9
    ]

    private static func formatGroupedInt(_ value: Int) -> String {
        let s = String(value)
        if value < 10_000 { return s }
        var out = ""
        let chars = Array(s)
        for (idx, ch) in chars.enumerated() {
            let rem = chars.count - idx
            if idx > 0 && rem % 3 == 0 {
                out.append(" ")
            }
            out.append(ch)
        }
        return out
    }

    private static func splitPunctuation(_ token: String) -> (prefix: String, core: String, suffix: String) {
        let chars = Array(token)
        var start = 0
        while start < chars.count && !chars[start].isLetter && !chars[start].isNumber {
            start += 1
        }
        var end = chars.count
        while end > start && !chars[end - 1].isLetter && !chars[end - 1].isNumber {
            end -= 1
        }
        return (String(chars[0..<start]), String(chars[start..<end]), String(chars[end..<chars.count]))
    }

    private static func parseRuNumber(tokens: [String], from start: Int, allowOrdinalTail: Bool) -> (value: Int, consumed: Int, trailingPunct: String)? {
        var i = start
        var total = 0
        var current = 0
        var count = 0
        var lastPunct = ""

        while i < tokens.count {
            let (pre, core, suf) = splitPunctuation(tokens[i])
            if !pre.isEmpty && count > 0 { break }
            let low = core.lowercased()
            if let h = ruHundreds[low] {
                current += h
                count += 1
                lastPunct = suf
                i += 1
                if !suf.isEmpty { break }
            } else if let t = ruTens[low] {
                current += t
                count += 1
                lastPunct = suf
                i += 1
                if !suf.isEmpty { break }
            } else if let o = ruOnes[low] {
                current += o
                count += 1
                lastPunct = suf
                i += 1
                if !suf.isEmpty { break }
            } else if allowOrdinalTail, let oy = ruOrdinalYearOnes[low] {
                current += oy
                count += 1
                lastPunct = suf
                i += 1
                break
            } else if let m = ruMultipliers[low] {
                let factor = (current == 0) ? 1 : current
                total += factor * m
                current = 0
                count += 1
                lastPunct = suf
                i += 1
                if !suf.isEmpty { break }
            } else {
                break
            }
        }

        if count == 0 { return nil }
        return (total + current, count, lastPunct)
    }

    static func formatRussianNumbersAndDates(_ text: String) -> String {
        let lines = text.split(separator: "\n", omittingEmptySubsequences: false)
        var formattedLines: [String] = []
        formattedLines.reserveCapacity(lines.count)

        for line in lines {
            let rawTokens = line.split(separator: " ", omittingEmptySubsequences: false).map(String.init)
            var out: [String] = []
            var i = 0

            while i < rawTokens.count {
                let tok = rawTokens[i]
                if tok.isEmpty {
                    out.append(tok)
                    i += 1
                    continue
                }

                let (pre, core, suf) = splitPunctuation(tok)
                let low = core.lowercased()

                // 1) Date: ordinal day (e.g. "пятнадцатое мая" or "двадцать пятого мая две тысячи двадцать седьмого года")
                var dayVal: Int? = ruOrdinalDays[low]
                var dayConsumed = 1
                if dayVal == nil && suf.isEmpty && (low == "двадцать" || low == "тридцать") && i + 1 < rawTokens.count {
                    let nextSplit = splitPunctuation(rawTokens[i + 1])
                    if let ord = ruOrdinalDays[nextSplit.core.lowercased()], ord >= 1 && ord <= 9 {
                        let base = (low == "двадцать") ? 20 : 30
                        if base + ord <= 31 {
                            dayVal = base + ord
                            dayConsumed = 2
                        }
                    }
                }

                if let day = dayVal, i + dayConsumed < rawTokens.count {
                    let mSplit = splitPunctuation(rawTokens[i + dayConsumed])
                    if let monthInfo = ruMonths[mSplit.core.lowercased()], mSplit.prefix.isEmpty {
                        var nextIdx = i + dayConsumed + 1
                        var endPunct = mSplit.suffix
                        if endPunct.isEmpty && nextIdx < rawTokens.count,
                           let yr = parseRuNumber(tokens: rawTokens, from: nextIdx, allowOrdinalTail: true),
                           yr.value >= 1900 && yr.value <= 2100 {
                            nextIdx += yr.consumed
                            endPunct = yr.trailingPunct
                            if endPunct.isEmpty && nextIdx < rawTokens.count {
                                let gSplit = splitPunctuation(rawTokens[nextIdx])
                                let gLow = gSplit.core.lowercased()
                                if gLow == "год" || gLow == "года" || gLow == "году" {
                                    nextIdx += 1
                                    endPunct = gSplit.suffix
                                }
                            }
                            let dateStr = String(format: "%02d.%02d.%04d", day, monthInfo.num, yr.value)
                            out.append("\(pre)\(dateStr)\(endPunct)")
                            i = nextIdx
                            continue
                        } else {
                            out.append("\(pre)\(day) \(monthInfo.genitive)\(endPunct)")
                            i = nextIdx
                            continue
                        }
                    }
                }

                // 2) Spoken cardinal numbers (multi-word or single-word followed by currency/unit)
                if let num = parseRuNumber(tokens: rawTokens, from: i, allowOrdinalTail: false) {
                    var currencySym: String? = nil
                    var endPunct = num.trailingPunct
                    var consumed = num.consumed

                    if endPunct.isEmpty && i + consumed < rawTokens.count {
                        let cSplit = splitPunctuation(rawTokens[i + consumed])
                        if cSplit.prefix.isEmpty, let sym = ruCurrencies[cSplit.core.lowercased()] {
                            currencySym = sym
                            endPunct = cSplit.suffix
                            consumed += 1
                        }
                    }

                    // Convert if multi-word, >= 1000, or paired with currency/percent (keeps natural prose "один раз" intact)
                    if currencySym != nil || num.consumed >= 2 || num.value >= 1000 {
                        let formatted = formatGroupedInt(num.value)
                        if let sym = currencySym {
                            let glue = (sym == "%") ? "\(formatted)%" : "\(formatted) \(sym)"
                            out.append("\(pre)\(glue)\(endPunct)")
                        } else {
                            out.append("\(pre)\(formatted)\(endPunct)")
                        }
                        i += consumed
                        continue
                    }
                }

                out.append(tok)
                i += 1
            }

            formattedLines.append(out.joined(separator: " "))
        }

        return formattedLines.joined(separator: "\n")
    }

    static func applySmartSelfCorrection(_ text: String) -> String {
        var out = text
        // Spoken self-correction markers: drop the preceding short phrase before "нет, лучше" / "точнее" / "вернее" / "ой, нет"
        let selfCorrPatterns = [
            "(?:[\\p{L}\\p{N}]+\\s+){1,3},?\\s*(?:ой,?\\s+)?(?:нет|точнее|вернее),\\s*(?:лучше\\s+|давай\\s+)?",
            "(?:[\\p{L}\\p{N}]+\\s+){1,2},\\s*нет,\\s*"
        ]
        for pat in selfCorrPatterns {
            if let re = try? NSRegularExpression(pattern: pat, options: [.caseInsensitive]) {
                let range = NSRange(out.startIndex..<out.endIndex, in: out)
                out = re.stringByReplacingMatches(in: out, options: [], range: range, withTemplate: "")
            }
        }
        // Structured enumeration: "во-первых ... во-вторых ... в-третьих ..." -> bullet list
        let lower = out.lowercased()
        if lower.contains("во-первых") && lower.contains("во-вторых") {
            let markers = ["во-первых", "во-вторых", "в-третьих", "в-четвёртых", "в-четвертых", "в-пятых"]
            for marker in markers {
                let esc = NSRegularExpression.escapedPattern(for: marker)
                let pat = "[ \\t,;.]*(?<![\\p{L}\\p{N}])\(esc)(?![\\p{L}\\p{N}])[ \\t,:-]*"
                if let re = try? NSRegularExpression(pattern: pat, options: [.caseInsensitive]) {
                    let range = NSRange(out.startIndex..<out.endIndex, in: out)
                    out = re.stringByReplacingMatches(in: out, options: [], range: range, withTemplate: "\n• ")
                }
            }
            out = capitalizeAfterBreaks(out)
        }
        return normalizeSpacing(out)
    }

    static func isStandaloneUndoCommand(_ raw: String) -> Bool {
        let cleaned = raw
            .lowercased()
            .trimmingCharacters(in: CharacterSet.whitespacesAndNewlines.union(.punctuationCharacters))
        return cleaned == "отменить последнее"
            || cleaned == "отмени последнее"
            || cleaned == "удали последнее"
            || cleaned == "удалить последнее"
            || cleaned == "отмена последнего"
    }

    static func applyInlineUndo(_ text: String) -> String {
        let pat = "(?<![\\p{L}\\p{N}])(?:отменить последнее|отмени последнее|удали последнее|удалить последнее)(?![\\p{L}\\p{N}])[.,!? \\t]*"
        guard let re = try? NSRegularExpression(pattern: pat, options: [.caseInsensitive]) else {
            return text
        }
        var current = text
        while true {
            let nsRange = NSRange(current.startIndex..<current.endIndex, in: current)
            guard let match = re.firstMatch(in: current, options: [], range: nsRange),
                  let swiftRange = Range(match.range, in: current) else {
                break
            }
            let before = String(current[..<swiftRange.lowerBound]).trimmingCharacters(in: .whitespacesAndNewlines)
            let after = String(current[swiftRange.upperBound...]).trimmingCharacters(in: .whitespacesAndNewlines)
            // Drop last sentence or last clause before the undo command
            let trimmedBefore: String
            if let lastBoundary = before.lastIndex(where: { $0 == "." || $0 == "!" || $0 == "?" || $0 == "\n" }) {
                trimmedBefore = String(before[...lastBoundary]).trimmingCharacters(in: .whitespacesAndNewlines)
            } else {
                trimmedBefore = ""
            }
            if trimmedBefore.isEmpty {
                current = after
            } else if after.isEmpty {
                current = trimmedBefore
            } else {
                current = "\(trimmedBefore) \(after)"
            }
        }
        return current
    }

    /// Finds a single changed word between old and edited text to offer adding it to the dictionary.
    static func suggestReplacementFromEdit(old: String, new: String) -> (from: String, to: String)? {
        let oldWords = old.split(whereSeparator: { $0.isWhitespace }).map {
            String($0).trimmingCharacters(in: CharacterSet.alphanumerics.inverted)
        }.filter { !$0.isEmpty }
        let newWords = new.split(whereSeparator: { $0.isWhitespace }).map {
            String($0).trimmingCharacters(in: CharacterSet.alphanumerics.inverted)
        }.filter { !$0.isEmpty }

        guard oldWords.count == newWords.count, !oldWords.isEmpty else { return nil }
        var diff: (String, String)? = nil
        for (a, b) in zip(oldWords, newWords) {
            if a != b {
                if diff != nil { return nil } // more than one word changed
                diff = (a, b)
            }
        }
        guard let d = diff, d.0.count >= 2, d.1.count >= 2 else { return nil }
        return d
    }

    static func processDictatedText(_ raw: String, settings: StoredSettings, profile: DictationProfile? = nil) -> String {
        var text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return "" }

        let effProfile = profile ?? settings.activeProfile
        if effProfile == .verbatim {
            text = applySnippets(to: text, snippets: settings.voiceSnippets)
            text = applyReplacements(to: text, rules: settings.replacements)
            let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !trimmed.isEmpty else { return "" }
            return (settings.appendTrailingSpace && !trimmed.hasSuffix("\n")) ? (trimmed + " ") : trimmed
        }

        if settings.voiceCommandsEnabled {
            text = applyInlineUndo(text)
        }
        if settings.removeFillerWords && effProfile != .code {
            text = removeFillers(from: text)
        }
        if settings.smartSelfCorrection && effProfile != .code {
            text = applySmartSelfCorrection(text)
        }
        if settings.voiceCommandsEnabled {
            text = applyVoiceCommands(to: text)
        }
        if settings.formatNumbersAndDates && effProfile != .code {
            text = formatRussianNumbersAndDates(text)
        }
        text = applySnippets(to: text, snippets: settings.voiceSnippets)
        text = applyReplacements(to: text, rules: settings.replacements)

        let shouldStripPeriod = settings.stripTrailingPeriod || effProfile == .messenger || effProfile == .code
        if shouldStripPeriod {
            text = stripSingleTrailingPeriod(text)
        }
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return "" }
        if settings.appendTrailingSpace && !trimmed.hasSuffix("\n") {
            return trimmed + " "
        }
        return trimmed
    }

    static func isLocalhostURL(_ urlString: String) -> Bool {
        guard let url = URL(string: urlString.trimmingCharacters(in: .whitespacesAndNewlines)),
              let scheme = url.scheme?.lowercased(),
              (scheme == "http" || scheme == "https"),
              let host = url.host?.lowercased() else {
            return false
        }
        return host == "127.0.0.1" || host == "localhost" || host == "::1"
    }

    private struct LocalAIChatRequest: Encodable {
        struct Msg: Encodable {
            let role: String
            let content: String
        }
        let model: String
        let messages: [Msg]
        let temperature: Double
    }

    private struct LocalAIChatResponse: Decodable {
        struct Choice: Decodable {
            struct Msg: Decodable {
                let content: String?
            }
            let message: Msg?
        }
        let choices: [Choice]?
    }

    static func refineWithLocalAI(_ text: String, config: LocalAIConfig) async -> String {
        guard config.enabled, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
            return text
        }
        guard isLocalhostURL(config.endpointURL), let url = URL(string: config.endpointURL) else {
            return text
        }

        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = TimeInterval(max(3, min(60, config.timeoutSec)))
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")

        let payload = LocalAIChatRequest(
            model: config.model,
            messages: [
                .init(role: "system", content: config.systemPrompt),
                .init(role: "user", content: text)
            ],
            temperature: 0.1
        )
        guard let body = try? JSONEncoder().encode(payload) else { return text }
        req.httpBody = body

        do {
            let (data, response) = try await URLSession.shared.data(for: req)
            guard let http = response as? HTTPURLResponse, (200...299).contains(http.statusCode) else {
                return text
            }
            let decoded = try JSONDecoder().decode(LocalAIChatResponse.self, from: data)
            if let refined = decoded.choices?.first?.message?.content?.trimmingCharacters(in: .whitespacesAndNewlines),
               !refined.isEmpty {
                return refined
            }
        } catch {
            return text
        }
        return text
    }

    static func testLocalAIConnection(config: LocalAIConfig) async -> (ok: Bool, message: String) {
        guard isLocalhostURL(config.endpointURL), let url = URL(string: config.endpointURL) else {
            return (false, "Разрешены только локальные адреса (127.0.0.1 / localhost / ::1) для сохранения приватности.")
        }
        var req = URLRequest(url: url)
        req.httpMethod = "POST"
        req.timeoutInterval = TimeInterval(max(3, min(30, config.timeoutSec)))
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        let payload = LocalAIChatRequest(
            model: config.model,
            messages: [
                .init(role: "system", content: config.systemPrompt),
                .init(role: "user", content: "Привет давай встретимся в пятницу нет лучше в субботу")
            ],
            temperature: 0.1
        )
        guard let body = try? JSONEncoder().encode(payload) else {
            return (false, "Не удалось сформировать запрос")
        }
        req.httpBody = body
        do {
            let (data, response) = try await URLSession.shared.data(for: req)
            guard let http = response as? HTTPURLResponse else {
                return (false, "Нет ответа от локального сервера")
            }
            guard (200...299).contains(http.statusCode) else {
                return (false, "Сервер вернул HTTP \(http.statusCode). Проверьте имя модели (\(config.model)).")
            }
            let decoded = try JSONDecoder().decode(LocalAIChatResponse.self, from: data)
            if let refined = decoded.choices?.first?.message?.content?.trimmingCharacters(in: .whitespacesAndNewlines),
               !refined.isEmpty {
                return (true, "Работает! Пример: «\(refined)»")
            }
            return (false, "Пустой ответ от локального ИИ-сервера")
        } catch {
            return (false, "Не удалось подключиться к \(config.endpointURL): \(error.localizedDescription)")
        }
    }

    static func postCommandZ() {
        guard let source = CGEventSource(stateID: .combinedSessionState) ?? CGEventSource(stateID: .hidSystemState) else {
            return
        }
        let zKey = CGKeyCode(kVK_ANSI_Z)
        guard let keyDown = CGEvent(keyboardEventSource: source, virtualKey: zKey, keyDown: true),
              let keyUp = CGEvent(keyboardEventSource: source, virtualKey: zKey, keyDown: false) else {
            return
        }
        keyDown.flags = .maskCommand
        keyUp.flags = .maskCommand
        keyDown.post(tap: .cghidEventTap)
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.015) {
            keyUp.post(tap: .cghidEventTap)
        }
    }

    static func copyToClipboard(_ text: String) {
        let pb = NSPasteboard.general
        pb.clearContents()
        pb.setString(text, forType: .string)
    }

    static func readClipboardText() -> String? {
        NSPasteboard.general.string(forType: .string)
    }

    /// Inserts text into the active app via Cmd+V, optionally restoring the prior clipboard contents.
    /// Returns true if paste event was scheduled, false if only copied (e.g. copyOnly or no Accessibility).
    @MainActor
    static func insert(_ text: String, copyOnly: Bool, restoreClipboard: Bool, hasAccessibility: Bool) -> Bool {
        let pb = NSPasteboard.general

        if copyOnly || !hasAccessibility {
            pb.clearContents()
            pb.setString(text, forType: .string)
            return false
        }

        let snapshot: [[NSPasteboard.PasteboardType: Data]] = restoreClipboard ? capturePasteboard(pb) : []

        pb.clearContents()
        pb.setString(text, forType: .string)
        if restoreClipboard {
            // Signal clipboard history managers not to archive this transient swap
            pb.setData(Data(), forType: NSPasteboard.PasteboardType("org.nspasteboard.TransientType"))
        }
        let ourChangeCount = pb.changeCount

        // Short settle delay so the pasteboard server & target app observe the new clipboard before Cmd+V
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.03) {
            postCommandV()
        }

        if restoreClipboard {
            // Generous 500ms delay so Electron/Chromium apps finish reading the clipboard before restoration
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.50) {
                guard pb.changeCount == ourChangeCount else { return }
                restorePasteboard(pb, from: snapshot)
            }
        }
        return true
    }

    private static func capturePasteboard(_ pb: NSPasteboard) -> [[NSPasteboard.PasteboardType: Data]] {
        guard let items = pb.pasteboardItems, !items.isEmpty else { return [] }
        return items.compactMap { item in
            var dict: [NSPasteboard.PasteboardType: Data] = [:]
            for type in item.types {
                if let data = item.data(forType: type) {
                    dict[type] = data
                }
            }
            return dict.isEmpty ? nil : dict
        }
    }

    private static func restorePasteboard(_ pb: NSPasteboard, from snapshot: [[NSPasteboard.PasteboardType: Data]]) {
        pb.clearContents()
        guard !snapshot.isEmpty else { return }
        let items: [NSPasteboardItem] = snapshot.map { dict in
            let item = NSPasteboardItem()
            for (type, data) in dict {
                item.setData(data, forType: type)
            }
            return item
        }
        pb.writeObjects(items)
    }

    private static func postCommandV() {
        guard let source = CGEventSource(stateID: .combinedSessionState) ?? CGEventSource(stateID: .hidSystemState) else {
            return
        }
        let vKey = CGKeyCode(kVK_ANSI_V)
        guard let keyDown = CGEvent(keyboardEventSource: source, virtualKey: vKey, keyDown: true),
              let keyUp = CGEvent(keyboardEventSource: source, virtualKey: vKey, keyDown: false) else {
            return
        }
        keyDown.flags = .maskCommand
        keyUp.flags = .maskCommand
        keyDown.post(tap: .cghidEventTap)

        DispatchQueue.main.asyncAfter(deadline: .now() + 0.015) {
            keyUp.post(tap: .cghidEventTap)
        }
    }
}
