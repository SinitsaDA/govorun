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

    static func processDictatedText(_ raw: String, settings: StoredSettings) -> String {
        var text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return "" }
        if settings.removeFillerWords {
            text = removeFillers(from: text)
        }
        if settings.voiceCommandsEnabled {
            text = applyVoiceCommands(to: text)
        }
        text = applySnippets(to: text, snippets: settings.voiceSnippets)
        text = applyReplacements(to: text, rules: settings.replacements)
        if settings.stripTrailingPeriod {
            text = stripSingleTrailingPeriod(text)
        }
        let trimmed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return "" }
        if settings.appendTrailingSpace && !trimmed.hasSuffix("\n") {
            return trimmed + " "
        }
        return trimmed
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
